# C09 Sub-Spec — Kernel WAL Wire Format, SPSC Memory Proofs & Deterministic Replay

[Home](../../README.md) | [Parent Spec: C09](../components/C09_unified_deterministic_kernel.md) | [Architecture](../../ARCHITECTURE.md) | [Glossary](../../GLOSSARY.md)

| Metadata | Value |
|---|---|
| **Sub-Spec ID** | `SUB-C09` |
| **Parent Specification** | [C09 — Unified Deterministic Event Loop & State Machine Kernel](../components/C09_unified_deterministic_kernel.md) \| Coupled: [C03/C16 Pre-Market Risk, MIS Short Margins & Top-20 Allocator](C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) |
| **Implementation Plan & Beads** | [P2 — C09 Kernel / C18 Certs / C19 Kill](../../implementation_plan/phase2/P2_f4_c09_deterministic_kernel.md) (`tf-p2-f4`) \| [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Target Crates** | `crates/tf-kernel`, `crates/tf-compute`, `crates/tf-sys-apple` (quarantined), `crates/arch-tests` (`syn 2.0`), `bins/tf-cli` (`truefill`) |
| **Scaffold Baseline** | `rust-app-scaffold v1.2.3` (`[workspace.lints.rust] unsafe_code = "forbid"`, safe `rtrb` SPSC rings, `syn 2.0` fitness tests) |
| **North Star** | Solo-maintained autonomous system whose sole mission is consistent net profitability in Indian markets |
| **Verification Gates** | `10x` 5M-event bit-exact Blake3 replay, `< 10 µs` `step()` p99.9, `< 3.0 s` crash recovery, `0` AST violations |

---

## 1. Purpose, Safety Boundary & `rust-app-scaffold v1.2.3` Alignment

### 1.1 Scope of This Sub-Specification
This recursive specification eliminates every byte-level, memory-ordering, PRNG, static-analysis, and replay-debugging ambiguity beneath [C09](../components/C09_unified_deterministic_kernel.md). Every struct field, byte offset, bit flag, ring capacity, NATS subject, and CLI workflow defined below matches `C09` (`FR-C09-01` through `FR-C09-08`, `RFC-C09-02`) verbatim.

### 1.2 Global `unsafe_code = "forbid"` Quarantine Contract
Under `rust-app-scaffold v1.2.3`, the workspace root enforces `[workspace.lints.rust] unsafe_code = "forbid"` across **every** domain crate (`tf-core`, `tf-kernel`, `tf-oms`, `tf-rms`, `tf-strategy`, `tf-ml`, `tf-position`, `tf-regime`, `tf-constraints`, `tf-governance`, `tf-ledger`, `tf-tax`) and every service shell (`trading-engine`, `api-gateway`, `event-worker`, `research-worker`).

- **Only Two Quarantined FFI/OS Crates** may override `unsafe_code = "allow"` (enforced by `crates/arch-tests`):
  1. `crates/tf-sys-apple`: macOS `pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE)` P-core pinning, `Accelerate.framework` AMX BLAS bindings, and `16_384`-byte page-aligned `MTLResourceStorageModeShared` Metal buffers ([C15](../components/C15_apple_silicon_compute_engine.md)).
  2. `crates/tf-shm`: POSIX `shm_open` / `ftruncate` / `mmap` / `mlock` mapping of `/tf_kill_watchdog_v1` backing `WatchdogShmRegion` ([C18/C19 Sub-Spec](C18_C19_governance_crypto_and_flatten_protocol.md)).
- **Zero Custom `unsafe` Ring Buffers in `tf-kernel`:** All four SPSC ring buffers (`inbound_events`, `outbound_exec`, `outbound_persist`, `outbound_metrics`) are implemented in `100%` safe Rust by wrapping `rtrb 0.3.1` (`rtrb::RingBuffer<T>`) endpoints inside `#[repr(C, align(128))]` cache-line-isolated handles (`CacheLinePadded<rtrb::Producer<T>>` and `CacheLinePadded<rtrb::Consumer<T>>`).

---

## 2. Byte-for-Byte `TFWL` Binary WAL Wire Format & Recovery Proof

### 2.1 Exact Little-Endian `TFWL` Frame Layout
Every live and paper `KernelEvent` is appended to a local NVMe `TFWL` segment file *before* `step(&mut KernelState, KernelEvent)` runs (`FR-C09-05`). Multi-byte integers are little-endian (`to_le_bytes`) for zero-swap decode on both Apple Silicon (`aarch64`) and Linux (`x86_64`).

| Byte Offset | Size (Bytes) | Field Name | Rust Type | Exact Encoding, Constraints & Invariants |
|---|---|---|---|---|
| `0..4` | `4` | `magic` | `[u8; 4]` | Literal ASCII `b"TFWL"` (`0x54, 0x46, 0x57, 0x4C`). Any mismatch terminates frame scan. |
| `4..8` | `4` | `frame_len` | `u32` (LE) | Exact byte length `L` of `payload`. Hard ceiling: `1 <= L <= 16_777_216` (`16 MiB`, `kernel.wal.max_frame_bytes`). |
| `8..16` | `8` | `seq_id` | `u64` (LE) | Strictly monotonic shard event sequence (`seq_id == prev_seq_id + 1`). Gap triggers `HaltedMismatch`. |
| `16..24` | `8` | `ts_ns` | `i64` (LE) | Effective UTC nanoseconds (`ts_ns >= prev_ts_ns` after `CLAMP_TS_AND_TAG`). |
| `24..28` | `4` | `crc32c` | `u32` (LE) | Hardware Castagnoli CRC32C (`crc32c::crc32c_append`) over exact byte concatenation: `frame[4..24] \|\| frame[28..30] \|\| payload[0..L] \|\| opt_state_hash[0..32]`. |
| `28..30` | `2` | `flags` | `u16` (LE) | Bit-packed header carrying `version = 1`, `priority (0..7)`, checkpoint bit, compression bit, and late-tick bit (Section 2.2). |
| `30..(30 + L)` | `L` | `payload` | `[u8; L]` | Canonical `postcard` binary serialization of `KernelEvent` (raw, or Zstd level 1 if `ZSTD_PAYLOAD` bit `9` is set). |
| `(30 + L)..(62 + L)` | `0` or `32` | `state_hash_checkpoint` | `Option<[u8; 32]>` | Present **if and only if** `flags & 0x0100 != 0`. Mandatory on every `seq_id % 10_000 == 0` (`kernel.wal.hash_checkpoint_every_n`) **AND** on every `Fill` (`priority = 1`) and `KillLatch` (`priority = 0`) event. |

| **Fixed Header Size:** `30` bytes (`0..30`).
- **Total On-Disk Frame Size:** `30 + L + (if HAS_STATE_HASH { 32 } else { 0 })` bytes.
- **Total Ordering Tie-Break Tuple:** Every frame encodes the exact C09 comparator key `(ts_ns, priority, seq_id)` inside the 30-byte fixed header so `tf-cli replay bisect` can index timestamps and priorities without decompressing or decoding `payload`.

#### 2.1a Pure Intraday `m0024` WAL Record Payloads (`RACE-25`, `RACE-26`, `ARCH-14`)
To guarantee 100% bit-exact replay of pre-market capital budgets, Top-20 conviction rankings, and unified rate-limit throttles, three deterministic `KernelEvent` variants persist inside `TFWL` frames:
1. **`PremarketRiskPlan` (`priority = 4`, `RACE-25`):** Serializes the immutable `08:45:00 IST` snapshot per broker (`Zerodha`, `Dhan`, `Fyers`: `usable_5050_margin_paise`, `mtm_shock_buffer_paise`, `allocatable_margin_paise`, `daily_max_loss_paise`, `per_trade_risk_budget_paise`, `short_margin_haircut_bps`, `fetch_status`, `snapshot_blake3`). Replay verifies the barrier fail-closed state (`0` entries if any broker failed).
2. **`ConvictionRankSnapshot` (`priority = 3`, `RACE-26`):** Serializes the sorted Top-20 cycle payload (`MAX_CANDIDATE_IDEAS_PER_BROKER = 20`, `conviction_bps`, `min_conviction_bps = 7_500`, `post_budget2026_ev_paise`, `max_pairwise_corr_bps <= 6_500`, `allocation_status`). Guarantees replay executes identical sequential decreasing-conviction reservations.
3. **`RateLimitAudit` (`priority = 5`):** Records window-level token-bucket consumption, throttle counters, Fyers `80%` per-min guard trips (`ban_strike_count`), and SEBI `OTR` (`<= 35:1` hard / `<= 20:1` target) so offline Backtest, `C05` ML training, Paper, and Live emit identical throttle trajectories.
- **Contiguous-Session Guard (`ARCH-14`):** Every `TickL5` / `OrderCommand` frame enforces `IntradayMisOrder` (`product_type = 'MIS'`) and verifies non-CAS contiguous windows (`Zerodha 09:20–14:45` flat `15:05–15:10`; `Dhan 09:20–14:45` flat `15:05–15:10` / expiry `15:00–15:05`; `Fyers 09:10–22:30` flat `22:55–23:00`). Any CAS/auction/post-close/MCX-pre-open or `PCA`/`T2T`/`ASM`/`GSM` entry is rejected deterministically during both Live and Replay.

### 2.2 Bit-Exact `flags: u16` Layout (`version = 1` & `priority 0..7`)

| Bit Range | Mask (Hex) | Field Name | Valid Values & Exact Semantics |
|---|---|---|---|
| Bits `0..=7` | `0x00FF` | `version` | Must equal `1` (`0x01`) for v1. Any reader seeing `version != 1` aborts with `UnsupportedWalVersion`. |
| Bit `8` | `0x0100` | `HAS_STATE_HASH` | `1` indicates the 32-byte Blake3 `state_hash_checkpoint` footer immediately follows `payload`. |
| Bit `9` | `0x0200` | `ZSTD_PAYLOAD` | `1` indicates `payload` is Zstd-compressed (used for large `RulesSpanUpdate` snapshots `> 4_096` bytes; bounded decompressed size `<= 16_777_216`). |
| Bits `10..=12` | `0x1C00` | `priority` | Exact 3-bit integer `0..=7` (`(flags >> 10) & 0x7`) matching `KernelEvent::priority()`: `0=KillLatch`, `1=Fill`, `2=OrderAckReject`, `3=CertPolicyUpdate`, `4=RulesSpanUpdate`, `5=Timer`, `6=TickL5`, `7=BarClose`. Decoder asserts `header_priority == decoded_event.priority()`. |
| Bit `13` | `0x2000` | `LATE_TICK_CLAMPED` | `1` when `event.exchange_ts_ns < state.clock_ns` and `CLAMP_TS_AND_TAG` clamped `ts_ns` to `state.clock_ns` (`EC-C09-11`). |
| Bits `14..=15` | `0xC000` | `reserved` | Strictly `0b00` in `version = 1`. Non-zero reserved bits fail validation with `CorruptHeaderFlags`. |

### 2.3 Rolling Hash vs Full Canonical `state_hash_checkpoint`
1. **Per-Event Rolling Hash (Updated Every `step()`):**
   ```text
   rolling_hash_k = blake3(
       b"TF_ROLL_V1" || rolling_hash_{k-1}[32] || seq_id.to_le_bytes()[8]
       || ts_ns.to_le_bytes()[8] || blake3(event_postcard)[32] || blake3(commands_postcard)[32]
   )
   ```
   Written into `state_hash_checkpoint` on every `Fill` and `KillLatch` frame (`seq_id % 10_000 != 0`).
2. **Full Canonical State Hash (Every `10_000` Events & Every `PersistWalCheckpoint`):**
   ```text
   full_hash = blake3(
       b"TF_STATE_V1" || kernel_version[32] || clock_ns.to_le_bytes()[8]
       || seq_processed.to_le_bytes()[8] || rolling_hash[32] || kill_state_bytes
       || rng_word_pos_0..3[64] || btree_canonical(oms) || btree_canonical(rms)
       || btree_canonical(strategies) || btree_canonical(regimes)
       || btree_canonical(pending_ml) || btree_canonical(certs) || btree_canonical(constraints)
   )
   ```
   Because every map inside `KernelState` is strictly `BTreeMap` / `BTreeSet` (never `HashMap`), serialization order is bit-for-bit identical across `aarch64-apple-darwin` and `x86_64-unknown-linux-gnu`.

### 2.4 Crash-Truncation & Recovery Proof + JetStream Mirror Reconciliation

```mermaid
flowchart TB
  BOOT["Boot Recovery: Open Active TFWL Segment\n(offset = 0, last_valid_offset = 0)"] --> READ["Read 30B Header\nCheck magic == TFWL, version == 1, frame_len <= 16MiB"]
  READ -->|"EOF cleanly at boundary"| VERIFY["All Frames Valid\nProceed to JetStream Tail Diff"]
  READ -->|"Short Read (< 30B or < 30 + L + footer)"| TAILCHK{"Are remaining bytes strictly\nat physical EOF?"}
  READ -->|"CRC32C Mismatch or Bad Magic"| MIDCHK{"Does another valid TFWL magic\nexist after current offset?"}
  TAILCHK -->|"Yes: Torn Power-Loss Tail"| TRUNC["ftruncate(last_valid_offset)\nLog wal_truncated_bytes > 0\nForce Full C01 REST Recon"]
  MIDCHK -->|"Yes: Mid-File Disk Bit-Rot"| HALT["HALT IMMEDIATELY (HaltedMismatch)\nEmit C12 P0 Alert\nFetch Authoritative Frame from JetStream Mirror"]
  MIDCHK -->|"No: Torn Final Write at EOF"| TRUNC
  TRUNC --> VERIFY
  VERIFY --> JS{"Compare Local seq_end vs\nNATS tf.kernel.wal.mode.shard_id"}
  JS -->|"local == js"| RECON["Enter BrokerReconciling (C01 REST)"]
  JS -->|"local > js (NATS lagged)"| PUSH["Replay local [js+1..local] to JetStream\n(Nats-Msg-Id = shard:seq_id dedup)"]
  JS -->|"js > local (NVMe lost last frames)"| PULL["Pull [local+1..js], verify CRC32C,\nappend to local WAL + fsync"]
  PUSH --> RECON
  PULL --> RECON

  classDef init fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef proc fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class BOOT,READ init
  class TAILCHK,MIDCHK,JS gate
  class VERIFY,RECON ok
  class HALT err
  class TRUNC,PUSH,PULL proc
```

- **Crash-Truncation Safety Proof (`SYNC_CRITICAL` Mode):**
  1. Let $F_k$ be the last critical frame (`KillLatch`, `Fill`, `OrderAckReject`, or command-emitting event) followed by `fdatasync()` before power loss. By POSIX `fdatasync` durability, all bytes of $F_1 \dots F_k$ are durable on NVMe.
  2. Subsequent non-critical `TickL5` frames $F_{k+1} \dots F_m$ are buffered up to `1 ms` (`GROUP_COMMIT_1MS` for ticks). Power loss can tear *only* the final un-flushed write at physical EOF (`offset >= end(F_k)`).
  3. Because `crc32c` covers `frame_len`, `seq_id`, `ts_ns`, `flags`, `payload`, and `state_hash_checkpoint`, any partial tail write either reads fewer than `30 + L + footer` bytes or fails CRC32C with probability $1 - 2^{-32}$.
  4. Truncating at `last_valid_offset` never drops a committed fill or kill latch (every committed fill/kill forced synchronous `fdatasync`), and mandatory C01 REST reconciliation (`BrokerReconciling`) recovers any broker-side fill that occurred during the power outage before `Ready` is granted.
  5. Conversely, a mid-file CRC32C failure (valid bytes exist beyond the corrupt frame) indicates storage bit-rot (`EC-C09-05`), never silent truncation: the kernel halts in `HaltedMismatch`, fires C12 P0, and pulls the verified segment from NATS JetStream mirror `tf.kernel.wal.{mode}.{shard_id}` (published with `Nats-Msg-Id: "{mode}:{shard_id}:{seq_id}"` for exact idempotent deduplication).

---

## 3. Exact 4-Stream `ChaCha8Rng` Derivation & `word_pos` Checkpointing Proof

### 3.1 Domain-Separated 4-Stream Derivation (`FR-C09-03`)
Every source of simulated or tie-breaking randomness inside `tf-kernel` reads exclusively from `KernelState::rng_streams: [ChaCha8Rng; 4]`. At run initialization, the kernel derives a 256-bit base seed from `(run_id, user_seed)` and isolates each subsystem on its own orthogonal ChaCha8 stream:

```rust
use blake3::Hasher;
use rand_chacha::ChaCha8Rng;
use rand_core::SeedableRng;
use uuid::Uuid;

pub const RNG_STREAM_SIM_RTT: u64 = 0;    // C02 L5 simulator empirical RTT sampling
pub const RNG_STREAM_SIM_QUEUE: u64 = 1;  // C02 optional stochastic passive queue binomial draw
pub const RNG_STREAM_RMS_PEAK: u64 = 2;   // C03 SEBI 4-snapshot intraday peak-margin timestamps
pub const RNG_STREAM_STRATEGY: u64 = 3;   // C04 randomized strategy tie-breaker

pub fn init_kernel_rng_streams(run_id: Uuid, user_seed: u64) -> [ChaCha8Rng; 4] {
    // Matches FR-C09-03 verbatim: blake3(run_id || user_seed_le)
    let mut hasher = Hasher::new();
    hasher.update(run_id.as_bytes());
    hasher.update(&user_seed.to_le_bytes());
    let seed_bytes: [u8; 32] = *hasher.finalize().as_bytes();

    std::array::from_fn(|stream_id| {
        let mut rng = ChaCha8Rng::from_seed(seed_bytes);
        rng.set_stream(stream_id as u64); // Orthogonal 64-bit ChaCha8 nonce stream
        rng
    })
}
```

| Stream Index | Exact C09 Name | Consuming Module | Exact Usage & Stream-Isolation Invariant |
|---|---|---|---|
| `0` | `rng_sim_rtt` | [C02 OMS L5 Sim](../components/C02_oms_l5_simulator.md) | Empirical RTT CDF draw (`[5 ms..2_000 ms]`) on every simulated `Submit`/`Modify`/`Cancel`. |
| `1` | `rng_sim_queue` | [C02 OMS L5 Sim](../components/C02_oms_l5_simulator.md) | Optional stochastic passive queue fill draw when `oms.sim.stochastic_queue = true`. |
| `2` | `rng_rms_peak` | [C03 Indian RMS](../components/C03_indian_rms_span_charges.md) | Uniform draw of 4 daily SEBI peak-margin snapshot timestamps inside official exchange windows. |
| `3` | `rng_strategy` | [C04 Strategy IR](../components/C04_automated_strategy_discovery.md) | Deterministic tie-breaking when two strategy signals hold identical rank score and `instrument_key`. |

- **Out-of-Kernel Synthetic Backfill Separation:** [C01](../components/C01_broker_gateway_market_data.md) Brownian-bridge tick backfill runs outside `tf-kernel` in `market-ingestor` using its own dedicated domain-separated seed `blake3(b"TF_BRIDGE_V1\0" || instrument_key || gap_start_ns || gap_end_ns)`, preventing data backfill cadence from shifting any live trading PRNG stream.
- **Why Separate Streams Prevent Cross-Module Perturbation:** In ChaCha8, `set_stream(id)` sets bytes `8..16` of the 128-bit counter/nonce block. Turning `oms.sim.stochastic_queue` on or off advances *only* Stream `1`, leaving Streams `0`, `2`, and `3` mathematically identical across runs.

### 3.2 `word_pos` Checkpointing & Crash-Recovery Equivalence Proof
Every `kernel_checkpoints` snapshot stores `rng_word_pos: [u128; 4]` captured via `rng_streams[i].get_word_pos()`.

- **Theorem (Exact Post-Crash Continuation):** Let $R_i$ be stream $i$ initialized from `(run_id, user_seed)` with `set_stream(i)`. Let $w_i = R_i.\text{get\_word\_pos}()$ after $k$ events. Reconstructing $R'_i$ from the identical `(run_id, user_seed)`, calling `R'_i.set_stream(i)` and `R'_i.set_word_pos(w_i)` yields an internal ChaCha8 state bit-for-bit identical to $R_i$.
- **Proof:** ChaCha8 is a stateless counter-mode block cipher generating 32-bit output words $W(K, S, p)$ solely as a pure function of the 256-bit key $K = \text{seed\_bytes}$, 64-bit stream ID $S = i$, and 64-bit block counter $\lfloor p / 16 \rfloor$ with intra-block offset $p \bmod 16$, where $p = w_i \in [0, 2^{68})$. `set_word_pos(w_i)` restores both the block counter and exact intra-block word index without re-running prior steps. Therefore, for all future draws $m \ge 0$, $R'_i.\text{next\_u32}() = W(K, i, w_i + m) = R_i.\text{next\_u32}()$. Q.E.D.

---

## 4. 4× 128-Byte-Aligned SPSC Ring Buffers & Memory-Ordering Proofs

### 4.1 Zero-False-Sharing Apple Silicon Layout (`rtrb` + `#[repr(C, align(128))]`)
Apple Silicon M-series P-cores use **`128`-byte L1/L2 cache lines** (`64` bytes on x86_64). If producer `tail` and consumer `head` share a 128-byte cache line, every push invalidates the consumer's cache line via MESI/MOESI coherence traffic, adding `40–120 ns` of jitter per tick.

TrueFill eliminates both custom `unsafe` code (preserving `unsafe_code = "forbid"`) and false sharing by wrapping `rtrb::RingBuffer<T>` endpoints in 128-byte-aligned structs (`crates/tf-compute/src/spsc.rs`):

```rust
#[repr(C, align(128))]
pub struct AlignedProducer<T> {
    pub inner: rtrb::Producer<T>, // Owns dedicated 128B cache line on producer thread
}

#[repr(C, align(128))]
pub struct AlignedConsumer<T> {
    pub inner: rtrb::Consumer<T>, // Owns dedicated 128B cache line on consumer thread
}

const _: () = {
    assert!(core::mem::align_of::<AlignedProducer<u64>>() == 128);
    assert!(core::mem::align_of::<AlignedConsumer<u64>>() == 128);
};
```

| Ring Name | Capacity (Slots, Power of 2) | Producer Thread | Consumer Thread | Element Type | Backpressure Policy & SLA |
|---|---|---|---|---|---|
| `inbound_events` | `65_536` (`kernel.ring.inbound_capacity`) | Tokio I/O Shell (E/P-Core) | C09 Kernel (Pinned P-Core) | `WalStampedEvent` (`seq_id`, `ts_ns`, `KernelEvent`) | Never drops; `>= 80%` fires C12 P1 alert; `100%` applies bounded spin-yield on ingress. |
| `outbound_exec` | `4_096` (`kernel.ring.outbound_exec_capacity`) | C09 Kernel (Pinned P-Core) | C01 Execution & ML Client | `ExecLaneCmd` (`Submit`, `Modify`, `Cancel`, `Flatten`, `RequestMlInference`) | **Isolated critical lane** — never blocked by DB/UI/Prometheus; `>= 80%` fires C12 P1 alert. |
| `outbound_persist` | `32_768` (`kernel.ring.outbound_persist_capacity`) | C09 Kernel (Pinned P-Core) | Postgres / C08 / C12 Worker | `PersistLaneCmd` (`PersistWalCheckpoint`, `PersistLedger`, `EmitAlert`) | `>= 85%` fires C12 P1 alert; `>= 98%` spills cleanly to local NVMe queue without stalling `outbound_exec`. |
| `outbound_metrics` | `16_384` (`kernel.ring.outbound_metrics_capacity`) | C09 Kernel (Pinned P-Core) | Prometheus Exporter | `MetricSample` | **Lossy drop-oldest** when full; increments `tf_kernel_metrics_dropped_total`; zero kernel stall. |

### 4.2 Formal `Acquire` / `Release` Happens-Before Proof (ARM64 Weak Memory Model)
Apple Silicon (`aarch64`) implements a weakly ordered memory model where plain stores can reorder past subsequent stores without barrier instructions (`STLR` / `LDAR`). For any slot index $i = \text{tail} \bmod N$:

1. **Producer Push (`try_push(val)`):**
   - Step P1: Load `head = ring.head.load(Ordering::Acquire)` (`LDAR`). If `tail.wrapping_sub(head) == N`, return `Err(Full)`.
   - Step P2: Write payload bytes into `buf[i] = val` (non-atomic store to slot $i$, exclusively owned by producer because $i \notin [\text{head}, \text{tail})$).
   - Step P3: Publish `ring.tail.store(tail.wrapping_add(1), Ordering::Release)` (`STLR`).
2. **Consumer Pop (`try_pop()`):**
   - Step C1: Load `tail = ring.tail.load(Ordering::Acquire)` (`LDAR`). If `head == tail`, return `None`.
   - Step C2: Read payload bytes from `buf[i]` (exclusively owned by consumer because $i \in [\text{head}, \text{tail})$).
   - Step C3: Reclaim slot `ring.head.store(head.wrapping_add(1), Ordering::Release)` (`STLR`).
3. **Happens-Before Chain:**
   - **Data Visibility:** $\text{P2 (write } buf[i]) \xrightarrow{\text{sb}} \text{P3 (Release store tail)} \xrightarrow{\text{sw}} \text{C1 (Acquire load tail)} \xrightarrow{\text{sb}} \text{C2 (read } buf[i])$. Hence the consumer is guaranteed by C++20/Rust memory model transitivity to observe every written byte of `val` with zero data races.
   - **Slot Reuse Safety:** $\text{C2 (read } buf[i]) \xrightarrow{\text{sb}} \text{C3 (Release store head)} \xrightarrow{\text{sw}} \text{P1 (Acquire load head)} \xrightarrow{\text{sb}} \text{P2 (overwrite } buf[i])$. Hence the producer never overwrites slot $i$ before the consumer finishes reading it.
   - **Hardware Cost:** Only `STLR` and `LDAR` on ARM64 — **zero** full `DMB ISH` fences or `SeqCst` barriers on the hot path, achieving `< 120 ns` median (`< 1.0 µs` p99.9) handoff latency.

---

## 5. `crates/arch-tests` (`syn 2.0`) Compile-Time Determinism AST Visitor Blueprint

### 5.1 Audited Crate List & Hard-Forbidden Symbol Table
`cargo test -p arch-tests` walks every `.rs` source file (excluding `#[cfg(test)]` modules where unit-test harnesses construct fixtures) in the pure deterministic crate graph:
- **Pure Kernel Graph (`PURE_CRATES`):** `crates/tf-kernel`, `crates/tf-oms`, `crates/tf-rms`, `crates/tf-strategy`, `crates/tf-position`, `crates/tf-regime`, `crates/tf-constraints`, and pure verification modules `crates/tf-governance/src/{cert,cert_cache,decay,lifecycle,migration,dossier}.rs`.
- **Unsafe Quarantine Check (`UNSAFE_ALLOWLIST`):** Only `crates/tf-sys-apple` and `crates/tf-shm` may omit `#![forbid(unsafe_code)]` or contain `syn::ExprUnsafe` / `syn::ItemFn` with `unsafety.is_some()`.

| Violation Category | Forbidden Paths & Identifiers | Required Deterministic Replacement |
|---|---|---|
| **Ambient Clocks** | `std::time::SystemTime`, `std::time::Instant`, `chrono::Utc::now`, `chrono::Local::now`, `tokio::time::Instant` | `state.clock_ns` (fed solely from `KernelEvent::ts_ns`) |
| **OS Entropy / RNG** | `rand::thread_rng`, `rand::rng`, `rand::random`, `getrandom`, `fastrand`, `uuid::Uuid::new_v4`, `uuid::Uuid::now_v7` | `state.rng_streams[0..=3]` (`ChaCha8Rng` seeded from `run_id \|\| seed`) |
| **Randomized Hashing** | `std::collections::HashMap`, `std::collections::HashSet`, `hashbrown::HashMap`, `ahash::RandomState` | `alloc::collections::BTreeMap` / `BTreeSet` (canonical order) |
| **Filesystem & Network I/O** | `std::fs`, `std::net`, `std::process`, `std::env`, `tokio`, `reqwest`, `sqlx`, `async_nats`, `redis`, `fred` | Emit typed `KernelCommand` to outer Tokio shell |

### 5.2 Complete `syn 2.0` AST Visitor Implementation Blueprint
```rust
use std::path::Path;
use syn::visit::{self, Visit};
use syn::{Attribute, ExprCall, ExprPath, ItemMod, Path as SynPath, UseTree};

const BANNED_SEGMENTS: &[&str] = &[
    "SystemTime", "Instant", "thread_rng", "getrandom", "fastrand",
    "HashMap", "HashSet", "tokio", "reqwest", "sqlx", "async_nats", "redis",
];

const BANNED_PREFIXES: &[&[&str]] = &[
    &["std", "fs"],
    &["std", "net"],
    &["std", "env"],
    &["std", "process"],
    &["Utc", "now"],
    &["Local", "now"],
    &["rand", "random"],
    &["Uuid", "new_v4"],
    &["Uuid", "now_v7"],
];

pub struct DeterminismVisitor<'a> {
    pub file_path: &'a Path,
    pub violations: Vec<String>,
}

impl<'ast> Visit<'ast> for DeterminismVisitor<'_> {
    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        if has_cfg_test(&node.attrs) {
            return; // Test fixtures may read golden files; production paths cannot
        }
        visit::visit_item_mod(self, node);
    }

    fn visit_use_tree(&mut self, tree: &'ast UseTree) {
        let mut stack = Vec::new();
        self.check_use_tree(tree, &mut stack);
    }

    fn visit_path(&mut self, path: &'ast SynPath) {
        let segs: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
        self.check_segments(&segs);
        visit::visit_path(self, path);
    }

    fn visit_expr_path(&mut self, expr: &'ast ExprPath) {
        let segs: Vec<String> = expr.path.segments.iter().map(|s| s.ident.to_string()).collect();
        self.check_segments(&segs);
        visit::visit_expr_path(self, expr);
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        visit::visit_expr_call(self, call);
    }
}

impl DeterminismVisitor<'_> {
    fn check_use_tree(&mut self, tree: &UseTree, prefix: &mut Vec<String>) {
        match tree {
            UseTree::Path(p) => {
                prefix.push(p.ident.to_string());
                self.check_segments(prefix);
                self.check_use_tree(&p.tree, prefix);
                prefix.pop();
            }
            UseTree::Name(n) => {
                prefix.push(n.ident.to_string());
                self.check_segments(prefix);
                prefix.pop();
            }
            UseTree::Rename(r) => {
                prefix.push(r.ident.to_string());
                self.check_segments(prefix);
                prefix.pop();
            }
            UseTree::Group(g) => {
                for item in &g.items {
                    self.check_use_tree(item, prefix);
                }
            }
            UseTree::Glob(_) => self.check_segments(prefix),
        }
    }

    fn check_segments(&mut self, segs: &[String]) {
        for seg in segs {
            if BANNED_SEGMENTS.contains(&seg.as_str()) {
                self.violations.push(format!(
                    "{}: forbidden nondeterministic/IO symbol `{}` in `{}`",
                    self.file_path.display(), seg, segs.join("::")
                ));
            }
        }
        for banned in BANNED_PREFIXES {
            if segs.windows(banned.len()).any(|w| {
                w.iter().map(String::as_str).eq(banned.iter().copied())
            }) {
                self.violations.push(format!(
                    "{}: forbidden path `{}`",
                    self.file_path.display(), banned.join("::")
                ));
            }
        }
    }
}

fn has_cfg_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("cfg")
            && a.parse_args::<syn::Ident>().map(|i| i == "test").unwrap_or(false)
    })
}
```

- **Complement with `Cargo.toml` Dependency Graph Check:** `arch-tests` also parses `cargo metadata --format-version 1` to prove zero transitive dependencies on `tokio`, `reqwest`, `sqlx`, `async-nats`, `redis`, or `getrandom` inside `tf-kernel`'s resolved dependency closure (catching hidden I/O inside third-party dependencies that never appear directly in `.rs` source files).

---

## 6. `tf-cli replay` & `tf-cli replay bisect` (`RFC-C09-02`) + `5_000 µs` ML Timeout Walkthrough

### 6.1 CLI Commands & Exit Codes (`bins/tf-cli`, alias `truefill`)
| Command | Exact Arguments & Behavior | Exit Codes |
|---|---|---|
| `tf-cli replay verify` | `--wal <path.tfwl> [--checkpoint <path.cp>] [--verify-every-fill]` — Replays full `TFWL` WAL from genesis or checkpoint, validating CRC32C, monotonic `seq_id`, every `10_000`-event full Blake3 `state_hash_checkpoint`, and every `Fill`/`KillLatch` rolling hash. | `0` = `100%` bit-exact match; `2` = hash divergence; `3` = WAL corruption. |
| `tf-cli replay counterfactual` | `--wal <path.tfwl> --override-ml <model.onnx> --strategy <id>` — Stamps run `COUNTERFACTUAL_REPLAY` (`EC-C09-15`), swaps candidate model, outputs exact `Paise` PnL delta vs live baseline without firing false parity alerts. | `0` = complete; `3` = invalid WAL/model. |
| `tf-cli replay bisect` | `--wal <path.tfwl> --baseline-bin <old_engine> --candidate-bin <new_engine>` — Automated binary-search divergence debugger (`RFC-C09-02`) pinpointing the exact `seq_id`, `KernelEvent`, and mutated `KernelState` field in `< 10 s`. | `0` = zero divergence; `2` = exact divergent `seq_id` printed as JSON diff. |

### 6.2 `tf-cli replay bisect` Two-Phase Binary-Search Algorithm (`RFC-C09-02`)

```mermaid
flowchart LR
  S1["Phase 1: Header-Only Index Scan\nScan TFWL headers into Vec of\n(seq_id, file_offset, state_hash)\nfor every HAS_STATE_HASH frame"] --> S2["Phase 2: Coarse Binary Search\nRun candidate binary on [lo..hi]\nCompare checkpoint hashes at mid"]
  S2 --> S3{"hash_candidate(mid)\n== hash_wal(mid)?"}
  S3 -->|"Match"| RIGHT["Divergence is in (mid..hi]\nSet lo = mid"]
  S3 -->|"Mismatch"| LEFT["Divergence is in (lo..mid]\nSet hi = mid"]
  RIGHT --> CONV{"hi - lo <= 10_000\n(Single Checkpoint Window)?"}
  LEFT --> CONV
  CONV -->|"No"| S2
  CONV -->|"Yes"| S4["Phase 3: Fine Step-by-Step Window\nLoad checkpoint at lo;\ncompare rolling_hash per seq_id\nfor both baseline & candidate"]
  S4 --> S5["First seq_id where rolling_hash differs:\nDiff BTreeMap fields of\n(oms, rms, strategies, regimes, pending_ml, certs)\nEmit JSON Root-Cause Report (< 10s)"]

  classDef init fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef proc fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class S1 init
  class S2,RIGHT,LEFT,S4 proc
  class S3,CONV gate
  class S5 ok
```

- **Complexity Bound on a 5,000,000-Event Trading Day:**
  - `5_000_000 / 10_000 = 500` full-state checkpoint anchors.
  - Coarse binary search inspects $\lceil \log_2(500) \rceil = 9$ anchors.
  - Fine scan steps at most `10_000` events (`<= 10 ms` at `>= 1,000,000` events/sec single-core throughput).
  - Total wall-clock localization time from a full 5M-event live day to the single offending `seq_id` and mutated struct field: **`< 10 seconds`**.

### 6.3 Worked Walkthrough: Live `5_000 µs` ML Timeout Deterministic Replay (`FR-C09-07`)
Consider NIFTY `24500 CE` live trading at `10:15:00.000_000 IST` (`ts_ns = 1_782_017_100_000_000_000`) when remote `services/ml-service` (Metal GPU) experiences a `14_200 µs` (`14.2 ms`) thermal stall — exceeding `kernel.ml.live_timeout_us = 5_000` (`5 ms`):

| `seq_id` | `ts_ns` Offset (`µs`) | WAL `flags` (`priority`) | Event Written to `TFWL` WAL | Kernel `step()` Action & `pending_ml` State | Offline Replay Behavior |
|---|---|---|---|---|---|
| `410_201` | `+0 µs` | `0x1801` (`prio=6`, `TickL5`) | `TickL5(NIFTY 24500 CE)` | C04 produces raw `SignalIntent`; C05 parks `req_id = 88` in `state.pending_ml` with deadline `+5_000 µs`; emits `KernelCommand::RequestMlInference(req_id=88)` on `outbound_exec`. | Identical `req_id = 88` inserted into `pending_ml`; replay shell drops outbound `RequestMlInference` (never dials `ml-service`). |
| `410_202..209` | `+120..4_800 µs` | `0x1801` (`prio=6`, `TickL5`) | `8` intervening market ticks | Processed normally (`< 10 µs` each); `req_id = 88` remains parked in `pending_ml`. | Identical `8` ticks processed in identical order. |
| `410_210` | `+5_000 µs` | `0x1401` (`prio=5`, `Timer`) | `Timer::MlTimeout { req_id: 88, waited_us: 5_000 }` | Tokio shell hit its `5_000 µs` deadline and wrote `MlTimeout` into `TFWL` WAL *before* pushing to `inbound_events`. `step()` removes `req_id = 88` from `pending_ml`, invokes C05 deterministic fallback (base C04 rule size `1.0x`), passes C07/C16/C03/C18, dispatches `SubmitOrder` to C02. | Replay reads exact `Timer::MlTimeout(req_id=88)` at `seq_id = 410_210` -> executes exact same base C04 fallback -> emits bit-identical `SubmitOrder` & Blake3 `rolling_hash`! |
| *(dropped)* | `+14_200 µs` | *(not written)* | Late HTTP reply from `ml-service` (`prob=0.81`) | Outer shell checks active `in_flight_ml` set, sees `req_id = 88` already timed out, drops reply silently without writing to WAL (if a raced reply ever reached `step()`, `state.pending_ml.remove(&88)` returns `None` and is a deterministic no-op). | Zero late-reply race possible; `100%` replay parity preserved (`EC-C09-10`). |

---

## 7. Verification Checklist & Acceptance Gates

- [ ] **Frame Codec Round-Trip & Fuzz Test:** Verify exact `30`-byte fixed header offsets, `version = 1` (`0x00FF`), `priority` bits `10..=12`, `HAS_STATE_HASH` bit `8`, `ZSTD_PAYLOAD` bit `9`, `LATE_TICK_CLAMPED` bit `13`, reserved bits `14..=15 == 0`, hardware Castagnoli `crc32c`, clean EOF tail truncation, and mid-file bit-flip `HaltedMismatch`.
- [ ] **`ChaCha8Rng` Continuity Property Test:** Save `[u128; 4]` `word_pos` at random checkpoints across `1_000_000` mixed draws on Streams `0..=3`, restore, and verify `0` bit differences.
- [ ] **128B Alignment & `unsafe_code = "forbid"` Gate:** `const` size/align assertions pass (`128B`) and `cargo test -p arch-tests` verifies zero `unsafe` blocks outside `crates/tf-sys-apple` and `crates/tf-shm` and zero banned clock/RNG/HashMap/I/O paths in `PURE_CRATES`.
- [ ] **Bisect & `5_000 µs` ML Timeout End-to-End Test:** Inject a `14.2 ms` `ml-service` stall, verify `MlTimeout` WAL frame + bit-exact replay, and mutate 1 basis point in a candidate binary to confirm `tf-cli replay bisect` identifies the exact divergent `seq_id` in `< 10 s`.

---

## 8. Traversal

- **Parent Spec:** [C09 — Unified Deterministic Event Loop & State Machine Kernel](../components/C09_unified_deterministic_kernel.md)
- **Implementation Plan & Beads:** [P2 — C09 Kernel / C18 Certs / C19 Kill](../../implementation_plan/phase2/P2_f4_c09_deterministic_kernel.md) (`tf-p2-f4`) | [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Sub-Specs:** [C18/C19 — Governance Crypto & Flatten Protocol](C18_C19_governance_crypto_and_flatten_protocol.md) | [C21 — Indian ITR FIFO, 112A & CA Pack Spec](C21_indian_itr_fifo_112a_and_ca_pack_spec.md)
- **Cross-Cutting Pillars:** [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Home:** [README.md](../../README.md) | **Architecture:** [ARCHITECTURE.md](../../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../../adr/ADR_RFC_INDEX.md)
- **Connected Components:** [C01 Broker Gateway](../components/C01_broker_gateway_market_data.md) | [C02 OMS](../components/C02_oms_l5_simulator.md) | [C03 RMS](../components/C03_indian_rms_span_charges.md) | [C05 ML Runtime](../components/C05_strategy_ml_runtime_management.md) | [C15 Apple Silicon Compute](../components/C15_apple_silicon_compute_engine.md) | [C19 Kill Switch](../components/C19_failsafe_kill_switch.md) | [C20 Chaos Harness](../components/C20_chaos_verification_harness.md)
