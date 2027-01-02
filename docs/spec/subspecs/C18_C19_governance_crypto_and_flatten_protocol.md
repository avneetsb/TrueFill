# C18 / C19 Sub-Spec — Governance Cryptography, Shared-Memory Latch & Flatten Protocol

[Home](../../README.md) | [Parent Specs: C18](../components/C18_lifecycle_broker_approval_gates.md) & [C19](../components/C19_failsafe_kill_switch.md) | [Architecture](../../ARCHITECTURE.md) | [Glossary](../../GLOSSARY.md)

| Metadata | Value |
|---|---|
| **Sub-Spec ID** | `SUB-C18-C19` |
| **Parent Specifications** | [C18 — Strategy Lifecycle & Approval Gates](../components/C18_lifecycle_broker_approval_gates.md) & [C19 — Fail-Safe Kill Switch & Watchdog](../components/C19_failsafe_kill_switch.md) |
| **Implementation Plan** | [P2 — C09 Kernel, C18 Certs & C19 Kill (`tf-p2-f5..f6`)](../../implementation_plan/phase2/P2_f5_f6_c19_kill_and_c18_certs.md) \| [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Target Crates** | `crates/tf-governance` (pure safe Rust), `crates/tf-shm` (quarantined POSIX SHM), `bins/tf-watchdog`, `bins/tf-cli` |
| **Scaffold Baseline** | `rust-app-scaffold v1.2.3` (`unsafe_code = "forbid"` globally except `tf-sys-apple` and `tf-shm`, OpenBao Transit Ed25519, `app-auth` TOTP, `app-audit`) |
| **North Star** | Solo-maintained autonomous system whose sole mission is consistent net profitability in Indian markets |
| **Verification Gates** | `< 200 ns` `CertCache::authorize()`, `< 10 ns` `KillLatchBlock::effective_mode()`, `9/9` fail-closed boot matrix, C20 Drills 02, 06, 07 |

---

## 1. Purpose & `rust-app-scaffold v1.2.3` Security Boundary

### 1.1 Scope of This Sub-Specification
This recursive specification provides the exact wire layouts, cryptographic signing protocol, CUSUM/Page-Hinkley worked math, zero-overlap migration proof, 384-byte (`3 × 128 B` cache-line-aligned, `#[repr(C, align(128))]`) POSIX shared-memory `WatchdogShmRegion` ABI, cross-process CAS memory ordering, 7-phase hedge-safe `FLATTEN_ALL` state machine, 9-cell fail-closed quorum matrix, and 2-step TOTP re-arm challenge flow backing [C18](../components/C18_lifecycle_broker_approval_gates.md) and [C19](../components/C19_failsafe_kill_switch.md). Every byte offset, field name, enum discriminant, OpenBao path, and threshold matches the parent documents verbatim.

### 1.2 Safe Governance vs Quarantined `crates/tf-shm`
- `crates/tf-governance` compiles strictly under workspace-wide `[workspace.lints.rust] unsafe_code = "forbid"` (`ed25519_dalek::VerifyingKey::verify_strict`, `blake3`, CUSUM math, migration headroom tracking, 7-phase flatten planner, and pure atomic bitmask reads over `&WatchdogShmRegion`).
- Raw POSIX OS calls (`shm_open`, `fchmod(0600)`, `ftruncate(384)`, `mmap`, `mlock`, `kill(pid, 0)`) are strictly quarantined inside `crates/tf-shm`, which exposes a safe lifetime-bound `&'a WatchdogShmRegion` reference only after validating `magic == 0x5446_4B49_4C4C_5631`, `abi_version == 1`, file mode `0600`, and exact mapped length `384` bytes.

---

## 2. Exact 283-Byte Canonical `TRUEFILL-CERT-V1` Wire Format & OpenBao Protocol

### 2.1 Byte-Offset Table (`offset 0..=282`, Big-Endian Network Order)
Every field in `PromotionCert::canonical_signing_bytes()` (`crates/tf-governance/src/cert.rs`) is packed contiguously in big-endian byte order with zero ambiguous JSON whitespace or float formatting. Mutating any single bit in bytes `0..=282` invalidates the 64-byte Ed25519 signature.

| Field # | Byte Offset | Size (B) | Field Name | Exact Encoding & Validation Rule |
|---|---|---|---|---|
| `1` | `0..16` | `16` | `CERT_DOMAIN_SEP` | Literal ASCII `b"TRUEFILL-CERT-V1"` (`54 52 55 45 46 49 4C 4C 2D 43 45 52 54 2D 56 31`). Prevents cross-protocol signature reuse. |
| `2` | `16..18` | `2` | `schema_version` | `u16` BE. Strictly `0x0001` (`1`) in v1. |
| `3` | `18..34` | `16` | `cert_id` | Raw 16-byte big-endian UUIDv7. Primary key in `promotion_certificates` and `cert_revocations`. |
| `4` | `34..50` | `16` | `strategy_id` | Raw 16-byte big-endian UUIDv7 (`StrategyId`). |
| `5` | `50..51` | `1` | `broker_id` | `u8` (`Dhan=1` [NFO/BFO], `Zerodha=2` [NSE/BSE EQ], `Fyers=3` [MCX COM]; `Sim=255` rejected for live certs). |
| `6` | `51..83` | `32` | `broker_account_hash` | `blake3::hash(broker_account_id.as_bytes())` — cryptographically binds cert to one broker client ID (`EC-C18-10`). |
| `7` | `83..84` | `1` | `stage` | `u8` `DeploymentStage` discriminant (`2=MicroLive`, `3=ScaledLive`, `4=FullLive`, `5=Probation`; others block opening). |
| `8` | `84..116` | `32` | `hashes.strategy_ir_hash` | BLAKE3-256 of canonical CBOR `StrategyIr` AST. |
| `9` | `116..148` | `32` | `hashes.ml_model_hash` | BLAKE3-256 of compiled `forust-ml 0.8.1` `FlatTreeNode` binary / `candle-metal` safetensors model bytes (`crates/tf-ml`; `[0u8; 32]` for pure rule-based strategies). |
| `10` | `148..180` | `32` | `hashes.position_mgmt_hash` | BLAKE3-256 of canonical C07 `PositionMgmtConfig`. |
| `11` | `180..212` | `32` | `hashes.kernel_version` | Exact match to `C09::KernelState::kernel_version` (`blake3(git_sha \|\| Cargo.lock)`). |
| `12` | `212..220` | `8` | `max_capital_paise` | `i64` BE (`Paise`, must be `> 0`). Hard cap on deployed capital for this `(strategy, broker_acct)` cell. |
| `13` | `220..224` | `4` | `max_lots` | `u32` BE (must be `>= 1`). Hard cap on simultaneous open lots. |
| `14` | `224..232` | `8` | `issued_at_ns` | `i64` BE UTC nanoseconds at OpenBao sign timestamp. |
| `15` | `232..240` | `8` | `expires_at_ns` | `i64` BE UTC nanoseconds (`issued_at_ns + ttl_days * 86_400_000_000_000`; default `90` days). |
| `16` | `240..272` | `32` | `approved_by_hash` | BLAKE3-256 of operator identity + TOTP audit session ID. |
| `17` | `272..276` | `4` | `key_version` | `u32` BE OpenBao `transit/keys/truefill-cert-signer` key version (`>= 1`). |
| *(pad)* | `276..283` | `7` | `reserved_padding` | Strictly `[0x00; 7]` in v1. Non-zero byte rejects cert with `InvalidReservedPadding`. |

- **Total Byte Count Verification:** `16 + 2 + 16 + 16 + 1 + 32 + 1 + 32 + 32 + 32 + 32 + 8 + 4 + 8 + 8 + 32 + 4 + 7 = 283` bytes (`0..=282`).
- **Dossier Provenance Split:** `dataset_snapshot_hash` (C13/C14) and `rules_snapshot_hash` (C10) are stored immutably in `promotion_dossiers.artifact_hashes_json`, while the 4 runtime-checked hashes (Fields `8..11`) live directly inside the signed 283-byte certificate.

### 2.2 OpenBao Ed25519 Signing, Key Rotation & Revocation Architecture
```mermaid
flowchart TB
  TOTP["Human Approval + RFC 6238 TOTP\n(app-auth transit/keys/app-auth-totp)"] --> SER["Serialize Exact 283B Payload\n(TRUEFILL-CERT-V1 Big-Endian)"]
  SER --> OB["OpenBao Transit Sign\nPOST /v1/transit/sign/truefill-cert-signer\n(Non-Exportable Ed25519 Private Key)"]
  OB --> STORE["Atomic Persist:\nPostgres promotion_certificates + cert_revocations\nValkey tf:governance:cert:* + tf:governance:rev_epoch++"]
  STORE --> NATS["Broadcast NATS tf.certs.updated\n(< 100ms p99; 1000ms Valkey Epoch Poll Fallback)"]
  NATS --> VER["CertCache::reload() Off Hot Path\ned25519_dalek::verify_strict() Using Pinned PubKeys[key_version]"]
  VER -->|"Valid & !Revoked"| HOT["C09 Stage 10a Hot Path (< 200ns, 0 Alloc)\nCertCache::authorize()"]
  VER -->|"Invalid Sig or Tampered DB Row"| P0["Drop Entry + Block Opening +\nEmit C12 P0 Security Tamper Alert"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef proc fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef infra fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class TOTP,SER in
  class OB,NATS proc
  class STORE infra
  class VER gate
  class HOT ok
  class P0 err
```

- **Plain-English Operator Prompt (`ADR-UI-04` / `ADR-UI-05`):** Rendered UI approval modals label RFC 6238 TOTP strictly as **"6-Digit Phone Code (Authenticator App)"** (offline 30s rolling code via Apple Passwords / Google Authenticator / 1Password / Authy — **never** SMS OTP, **never** required for Emergency Stop, downward brakes like `PROBATION`/`DRAIN_ONLY`/`RETIRED`, or tightening risk limits).
- **Governance-Only Scope (`ARCH-14`, Zero Manual Trade Placement):** ALL operator approvals are strictly **governance-only** (Paper→Live strategy promotion, risk-policy tighten/update, pause/wind-down/retire, broker allocation) — **NEVER manual custom trade placement**. Exact `03.4` modal copy: **`Approve Strategy Promotion (Paper → Live)`** / **`Verify & Activate Strategy`**.

1. **OpenBao Wire Payload Contract:**
   - Request: `POST /v1/transit/sign/truefill-cert-signer` with JSON `{"input": "<base64(bytes_283)>", "key_version": <v>}`.
   - Response: `{"data": {"signature": "vault:v<v>:<base64(sig_64)>", "key_version": <v>}}`.
   - `api-gateway` strips the literal prefix `"vault:v{v}:"`, Base64-decodes the exact 64 bytes into `ed25519_sig: [u8; 64]`, immediately runs a local `verify_strict()` self-check before committing to PostgreSQL, and rotates old keys by keeping pinned public keys for all active versions `1..=current` (`EC-C18-11`).
2. **Separate Mutable Revocation Plane (`ADR-C18-03`):**
   - Certificates default to `90` days (`tf.governance.cert_default_ttl_days`) so OpenBao is never on the live trading critical path.
   - Instant revocation inserts `cert_id` into `cert_revocations`, increments Valkey `tf:governance:rev_epoch`, and publishes `tf.certs.updated`. If NATS drops a message, `trading-engine` polls `tf:governance:rev_epoch` every `1_000 ms` (`EC-C18-13`), guaranteeing `< 100 ms` normal propagation and `< 1 s` worst-case fallback.

### 2.3 Exact `< 200 ns` `CertCache::authorize()` Safe Rust Blueprint
```rust
#[inline(always)]
pub fn authorize(
    &self,
    strategy_id: StrategyId,
    broker_acct_hash: [u8; 32],
    runtime_hashes: &ArtifactHashes,
    intent: OrderIntent,
    req_capital: Paise,
    req_lots: u32,
    now_ns: i64,
) -> CertAuthDecision {
    // Risk-reducing and emergency exits NEVER get trapped by cert expiry or drift.
    if matches!(intent, OrderIntent::RiskReducing | OrderIntent::EmergencyFlatten) {
        return CertAuthDecision::AllowRiskReducingOnly { reason: CertBlockReason::StageBlocksOpening };
    }
    let Some(entry) = self.entries.get(&(strategy_id, broker_acct_hash)) else {
        return CertAuthDecision::HardBlock { reason: CertBlockReason::NoCertificate, emit_p0_tamper: false };
    };
    if entry.revoked {
        return CertAuthDecision::HardBlock { reason: CertBlockReason::CertificateRevoked, emit_p0_tamper: false };
    }
    if now_ns >= entry.expires_at_ns {
        return CertAuthDecision::AllowRiskReducingOnly { reason: CertBlockReason::CertificateExpired };
    }
    if !matches!(
        entry.stage,
        DeploymentStage::MicroLive | DeploymentStage::ScaledLive | DeploymentStage::FullLive | DeploymentStage::Probation
    ) {
        return CertAuthDecision::HardBlock { reason: CertBlockReason::StageBlocksOpening, emit_p0_tamper: false };
    }
    if entry.hashes != *runtime_hashes {
        return CertAuthDecision::HardBlock { reason: CertBlockReason::ArtifactHashMismatch, emit_p0_tamper: true };
    }
    // Probation clamps certified capital & lots to 50%; zero-overlap migration caps via dynamic_capital_cap_paise.
    let (stage_cap, stage_lots) = if entry.stage == DeploymentStage::Probation {
        (Paise(entry.max_capital_paise.0 / 2), (entry.max_lots / 2).max(1))
    } else {
        (entry.max_capital_paise, entry.max_lots)
    };
    let eff_cap = Paise(stage_cap.0.min(entry.dynamic_capital_cap_paise.0));
    if eff_cap.0 == 0 {
        return CertAuthDecision::HardBlock { reason: CertBlockReason::MigrationHeadroomZero, emit_p0_tamper: false };
    }
    if req_capital.0 > eff_cap.0 || req_lots > stage_lots {
        return CertAuthDecision::HardBlock { reason: CertBlockReason::CapitalOrLotCapExceeded, emit_p0_tamper: false };
    }
    CertAuthDecision::Authorized { effective_max_capital: eff_cap, effective_max_lots: stage_lots }
}
```

---

## 3. CUSUM / Page-Hinkley Alpha-Decay Detector & Zero-Overlap Migration Proof

### 3.1 Worked Numerical Example (`k = 0.50`, `h_soft = 4.00`, `h_hard = 6.00`, `min_trades = 15`)
From [C18](../components/C18_lifecycle_broker_approval_gates.md) `FR-C18-06`:
$$z_t = \frac{\mu_0 - r_t}{\sigma_0}, \qquad S_0 = 0.00, \qquad S_t = \max\!\left(0.00,\; S_{t-1} + z_t - k\right)$$
Assume a `SCALED_LIVE` strategy with dossier baseline mean $\mu_0 = +20.0\text{ bps}$, standard deviation $\sigma_0 = 40.0\text{ bps}$, reference slack $k = 0.50$, `cusum_min_trades = 15`, `h_soft = 4.00`, `h_hard = 6.00`:

| Trade `t` | Realized Net Return `r_t` (bps) | Standardized Residual `z_t = (20 - r_t)/40` | Increment `z_t - 0.50` | Cumulative `S_t` | `t >= 15` Guard | Lifecycle Action |
|---|---|---|---|---|---|---|
| `1` | `+20.0` | `0.00` | `-0.50` | `0.00` | `false` | Remain `SCALED_LIVE` |
| `2` | `-20.0` | `+1.00` | `+0.50` | `0.50` | `false` | Remain `SCALED_LIVE` |
| `3` | `-40.0` | `+1.50` | `+1.00` | `1.50` | `false` | Remain `SCALED_LIVE` |
| `4` | `+40.0` | `-0.50` | `-1.00` | `0.50` | `false` | Remain `SCALED_LIVE` |
| `5..12` (8 trades) | `-10.0` each | `+0.75` each | `+0.25` each (`+2.00` total) | `0.75 -> 2.50` | `false` | Remain `SCALED_LIVE` |
| `13` | `-40.0` | `+1.50` | `+1.00` | `3.50` | `false` | Remain `SCALED_LIVE` |
| `14` | `-40.0` | `+1.50` | `+1.00` | **`4.50`** | **`false`** | **Alarm suppressed** (`14 < 15`, `EC-C18-09`; C16 handles intraday streak) |
| `15` | `-20.0` | `+1.00` | `+0.50` | **`5.00`** | **`true`** | `5.00 >= 4.00` -> **Auto `PROBATION`** (`50%` capital/lot clamp + C12 P1) |
| `16` | `-20.0` | `+1.00` | `+0.50` | `5.50` | `true` | Remain `PROBATION` (`< 6.00`) |
| `17` | `-20.0` | `+1.00` | `+0.50` | **`6.00`** | **`true`** | `6.00 >= 6.00` -> **Auto `DRAIN_ONLY`** (0 new entries + `3_600 s` timer + C12 P0/P1) |

- **Parallel EWMA Slippage Crowding Check (`alpha = 0.15`, `sim_slip = 10.0 bps`, initialized `E_0 = 1.00`):**
  - Equation: $E_t = 0.15 \cdot (\text{realized\_slip}_t / \text{sim\_slip}_t) + 0.85 \cdot E_{t-1}$; drift percentage $= (E_t - 1.00) \times 100\%$.
  - Fill jumps to `20.0 bps` (`ratio = 2.00`): $E_1 = 0.15(2.00) + 0.85(1.00) = 1.1500$ (`+15.00%`); second fill at `20.0 bps`: $E_2 = 0.15(2.00) + 0.85(1.15) = 1.2775$ (`+27.75% > 25%` -> triggers `PROBATION` once fills `>= 15`).
  - Fill spikes to `30.0 bps` (`ratio = 3.00`): $E_3 = 0.15(3.00) + 0.85(1.2775) = 1.535875$ (`+53.59%`); next fill at `30.0 bps`: $E_4 = 0.15(3.00) + 0.85(1.535875) = 1.755494$ (`+75.55% > 60%` -> triggers `DRAIN_ONLY` once fills `>= 15`).

### 3.2 Zero-Overlap Broker Migration Invariant Proof (`FR-C18-07`)
Let Strategy `X` migrate from `Broker_Old` (`used_0 = U_0 <= C_global`) to `Broker_New` under C16 global cap `C_global`:

1. **Base Case ($t = 0$):** Operator signs Gate for `(X, Broker_New)` with `dynamic_cap_new(0) = 0`. `Broker_Old` flips atomically to `DRAIN_ONLY`, locking `used_old(t)` monotonically non-increasing: $U_{\text{old}}(t) \le U_{\text{old}}(t-1)$ because `Opening`/`ScaleIn` are blocked. At $t = 0$: $U_{\text{old}}(0) + \text{cap}_{\text{new}}(0) = U_0 + 0 \le C_{\text{global}}$.
2. **Inductive Step (Verified Exit Fill `k` on `Broker_Old`):** Only upon receiving a confirmed `KernelEvent::Fill` on `Broker_Old` reducing occupied capital by $\Delta C_k = U_{\text{old}}(t-1) - U_{\text{old}}(t) > 0$, C09/C18 updates $\text{cap}_{\text{new}}(t) = \min\!\big(C_{\text{cert\_new}},\; C_{\text{global}} - U_{\text{old}}(t)\big)$.
3. **Invariant Check:** At every event $t$, $U_{\text{old}}(t) + U_{\text{new}}(t) \le U_{\text{old}}(t) + \text{cap}_{\text{new}}(t) \le U_{\text{old}}(t) + (C_{\text{global}} - U_{\text{old}}(t)) = C_{\text{global}}$. Peak exposure exceeds `C_global` by strictly **`0 Paise`** across partial fills, broker rejections, or restarts.
4. **Termination:** When live C01 reconciliation confirms `open_qty(Broker_Old) == 0 && working_orders(Broker_Old) == 0`, `Broker_Old`'s cert is inserted into `cert_revocations` and `Broker_New` unlocks full `C_cert_new <= C_global`.

---

## 4. Exact 384-Byte POSIX Shared-Memory `WatchdogShmRegion` Specification

### 4.1 Three-Cache-Line Memory Layout (`/tf_kill_watchdog_v1`, `crates/tf-shm`)
`WatchdogShmRegion` (`#[repr(C, align(128))]`) occupies exactly `384` bytes (`3 × 128 B` Apple Silicon cache lines: Cache Line 0 = 128B kill bitmap, Line 1 = 128B heartbeat, Line 2 = 128B watchdog status), created with `0600` permissions owned by the service UID and pinned in physical RAM via `mlock()` so swap pressure can never page-fault the emergency latch. Each cache line has a single primary writer to guarantee zero cross-process cache-line bouncing:

| Cache Line | Byte Offset | Size (B) | Struct / Field Name | Rust Type | Writer(s) | Exact Semantics & Constants |
|---|---|---|---|---|---|---|
| **Line 0** (`0..128`) | `0..8` | `8` | `latch.magic` | `u64` | Init once (`tf-watchdog`) | `SHM_MAGIC = 0x5446_4B49_4C4C_5631` (`"TFKILLV1"`). |
| **Line 0** | `8..12` | `4` | `latch.abi_version` | `u32` | Init once (`tf-watchdog`) | `SHM_ABI_VERSION = 1`. Mismatch aborts boot fail-closed. |
| **Line 0** | `12..16` | `4` | `latch.engine_pid` | `AtomicU32` | `trading-engine` (boot) | PID probed by `tf-watchdog` via `kill(pid, 0) == ESRCH`. |
| **Line 0** | `16..24` | `8` | `latch.kill_bitmap` | `AtomicU64` | C19 trip/re-arm, `tf-watchdog` | Primary 64-bit monotonic latch word (`Section 4.2`). |
| **Line 0** | `24..88` | `64` | `latch.strategy_modes` | `[AtomicU64; 8]` | C19 trip/re-arm | `256` strategy slots × `2` bits (`32` slots per `u64`). |
| **Line 0** | `88..128` | `40` | `latch._pad0` | `[u8; 40]` | Zeroed | Pads `KillLatchBlock` to exact `128` bytes. |
| **Line 1** (`128..256`) | `128..136` | `8` | `engine.heartbeat_seq` | `AtomicU64` | **`trading-engine` ONLY** | Incremented every kernel loop tick (`<= 10 ms` idle max gap). |
| **Line 1** | `136..144` | `8` | `engine.last_ts_ns` | `AtomicI64` | **`trading-engine` ONLY** | `CLOCK_MONOTONIC` nanoseconds (immune to NTP jumps, `EC-C19-16`). |
| **Line 1** | `144..148` | `4` | `engine.open_working_orders` | `AtomicU32` | **`trading-engine` ONLY** | Live count of broker working orders (guides watchdog REST cancel). |
| **Line 1** | `148..152` | `4` | `engine.open_short_option_legs` | `AtomicU32` | **`trading-engine` ONLY** | Live count of short CE/PE legs (elevates blackout response). |
| **Line 1** | `152..156` | `4` | `engine.engine_state` | `AtomicU32` | **`trading-engine` ONLY** | `0=Booting`, `1=Running`, `2=Draining`, `3=ENGINE_STATE_SHUTDOWN_CLEAN`. |
| **Line 1** | `156..160` | `4` | `engine.watchdog_timeout_ms` | `AtomicU32` | **`trading-engine` ONLY** | Default `3_000` ms (`[1_000..15_000]`). |
| **Line 1** | `160..256` | `96` | `engine._pad1` | `[u8; 96]` | Zeroed | Pads `EngineHeartbeatBlock` to exact `128` bytes. |
| **Line 2** (`256..384`) | `256..260` | `4` | `watchdog.watchdog_pid` | `AtomicU32` | **`tf-watchdog` ONLY** | PID checked by `trading-engine` every `5 s` (`PRE-C19-02`). |
| **Line 2** | `260..264` | `4` | `watchdog.watchdog_action_state` | `AtomicU32` | **`tf-watchdog` ONLY** | `0=Watching`, `1=TrippedCancelling`, `2=Confirmed`, `3=PartialFail`. |
| **Line 2** | `264..272` | `8` | `watchdog.watchdog_heartbeat_seq` | `AtomicU64` | **`tf-watchdog` ONLY** | Incremented every `250 ms` (`watchdog_poll_interval_ms`). |
| **Line 2** | `272..280` | `8` | `watchdog.watchdog_last_ts_ns` | `AtomicI64` | **`tf-watchdog` ONLY** | `CLOCK_MONOTONIC` nanoseconds of watchdog liveness. |
| **Line 2** | `280..384` | `104` | `watchdog._pad2` | `[u8; 104]` | Zeroed | Pads `WatchdogStatusBlock` to exact `128` bytes. |

### 4.2 Exact 64-Bit `kill_bitmap: AtomicU64` Layout & Cross-Process CAS Ordering
| Bit Range | Width | Field Name | Exact Encoding |
|---|---|---|---|
| `0..=1` | `2` | `global_mode` | `0b00=Armed`, `0b01=HaltNewEntries`, `0b10=CancelAll`, `0b11=FlattenAll` |
| `2..=11` | `10` | `segment_modes[0..5]` | `5 × 2` bits: `seg 0=NSE_EQ (bits 2..3)`, `1=BSE_EQ (4..5)`, `2=NFO (6..7)`, `3=BFO (8..9)`, `4=MCX (10..11)` |
| `12..=43` | `32` | `broker_slot_modes[0..16]` | `16 × 2` bits: `broker_slot s` occupies bits `(12 + 2*s)..=(13 + 2*s)` |
| `44` | `1` | `any_strategy_killed_flag` | `1` iff any slot in `strategy_modes[0..8]` is non-zero (fast-path skip bit) |
| `45` | `1` | `autonomy_halted` | Set to `1` on any `Global` trip, immediately suspending C17 AutoFactory |
| `46` | `1` | `fail_closed_boot_lock` | Initialized `1` on boot; cleared to `0` strictly after 9-cell quorum passes |
| `47` | `1` | `watchdog_tripped` | Set to `1` by `tf-watchdog` on heartbeat timeout `> 3_000 ms` or `ESRCH` |
| `48..=63` | `16` | `latch_epoch` | Monotonic wrap-safe generation counter incremented on every CAS mutation |

- **Fast-Path Clear Mask (`FAST_CLEAR_MASK = 0x0000_FFFF_FFFF_FFFF`):** C09 loads `kill_bitmap` with `Ordering::Acquire`. When `(bits & FAST_CLEAR_MASK) == 0`, it returns `KillMode::Armed` in `~3–5 ns` without touching `strategy_modes`.
- **Two-Word Strategy Trip Memory-Ordering Proof:** To trip `KillScope::Strategy { slot }` to `mode`:
  1. First update `strategy_modes[slot / 32]` via `compare_exchange_weak` (`Ordering::Release`) setting `new_m = max(old_m, mode)`.
  2. Second update `kill_bitmap` via `compare_exchange_weak` (`Ordering::AcqRel`) setting bit `44` (`any_strategy_killed_flag = 1`) and bumping `latch_epoch`.
  3. Because Step 1 (`Release`) happens-before Step 2 (`AcqRel` on `kill_bitmap`), any C09 `Acquire` load of `kill_bitmap` observing bit `44 == 1` is guaranteed on ARM64 to observe the updated `strategy_modes[slot / 32]` word with zero missed kills.
- **Graceful Post-Close Sentinel (`ENGINE_STATE_SHUTDOWN_CLEAN = 3`):** Before `trading-engine` exits post-close, it confirms `open_working_orders == 0` and stores `engine.engine_state.store(3, Ordering::Release)`. In its `250 ms` loop, `tf-watchdog` loads `engine_state` (`Ordering::Acquire`); if `engine_state == 3`, clean exit is recognized without firing a false watchdog trip. Otherwise, if `now_mono_ns - last_ts_ns > watchdog_timeout_ms * 1_000_000` OR `kill(engine_pid, 0) == ESRCH`, `tf-watchdog` sets `watchdog_tripped = 1` + `global_mode = CANCEL_ALL`, reads OpenBao `secret/data/truefill/broker/sessions/*` read-only, cancels all open broker orders directly via C01 REST, persists Valkey + Postgres, and fires C12 P0.

### 4.3 Exact `KillMode × OrderIntent` Gating Matrix (`KillLatchBlock::allows_intent`)
| Active `effective_mode` | `OrderIntent::Opening (0)` | `OrderIntent::ScaleIn (1)` | `OrderIntent::RiskReducing (2)` | `OrderIntent::EmergencyFlatten (3)` |
|---|---|---|---|---|
| `0b00 Armed` | **ALLOW** | **ALLOW** | **ALLOW** | **ALLOW** |
| `0b01 HaltNewEntries` | BLOCK | BLOCK | **ALLOW** (stops/targets active) | **ALLOW** |
| `0b10 CancelAll` | BLOCK | BLOCK | BLOCK (working orders cancelled) | **ALLOW** |
| `0b11 FlattenAll` | BLOCK | BLOCK | BLOCK (7-phase engine owns exits) | **ALLOW** |

---

## 5. 7-Phase Hedge-Safe `FLATTEN_ALL` Protocol & Edge-Case Walkthrough

### 5.1 Complete 7-Phase Execution State Machine
```mermaid
stateDiagram-v2
  [*] --> Phase1_Latch : Any FLATTEN_ALL trigger (UI / Telegram / CLI / OOB / Auto)
  Phase1_Latch --> Phase2_CancelWorking : SHM 0b11 CAS + Valkey/PG persist + tf.kill.latch
  Phase2_CancelWorking --> Phase3_FetchPositions : All cancels ACKed OR 2000ms timeout
  Phase3_FetchPositions --> Phase7_VerifiedFlat : All scoped broker net_qty == 0 (Idempotent)
  Phase3_FetchPositions --> Phase4_HedgeSafeSort : Open legs detected (net_qty != 0)
  Phase4_HedgeSafeSort --> Phase5_FreezeSlice : Bucket 1 Short Opts -> Bucket 2 Fut/EQ -> Bucket 3 Long Hedges
  Phase5_FreezeSlice --> Phase6_SubmitMarket : Lot-aligned child slices <= rules.freeze_qty
  Phase6_SubmitMarket --> Phase6_StepLimit : Broker rejects MARKET (illiquid option)
  Phase6_StepLimit --> Phase7_VerifyLoop : Progressive +-1% -> +-2% -> +-5% -> circuit_band (500ms)
  Phase6_SubmitMarket --> Phase7_VerifyLoop : MARKET submitted via reserved emergency OPS lane
  Phase7_VerifyLoop --> Phase3_FetchPositions : Bucket 1 filled -> advance to Bucket 2/3 OR retry 250ms..5s
  Phase7_VerifyLoop --> Phase7_VerifiedFlat : Re-query confirms net_qty == 0 across all buckets
  Phase7_VerifyLoop --> Phase7_P0Escalation : Attempt > 12 OR repeated HTTP 5xx / Market Halt
  Phase7_P0Escalation --> Phase3_FetchPositions : Continue polling + fire C12 P0 every 30s
  Phase7_VerifiedFlat --> [*] : Hold KILLED_FAIL_CLOSED until 2-step TOTP Re-Arm

  classDef kill fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef proc fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef sort fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class Phase1_Latch,Phase7_P0Escalation kill
  class Phase2_CancelWorking,Phase3_FetchPositions,Phase5_FreezeSlice,Phase6_SubmitMarket proc
  class Phase4_HedgeSafeSort,Phase6_StepLimit sort
  class Phase7_VerifyLoop gate
  class Phase7_VerifiedFlat ok
```

### 5.2 Worked Hedge-Safe Edge-Case Walkthrough (`C20 Drill 02` Scenario)
Suppose `Global FLATTEN_ALL` trips on `Zerodha(2)` holding an iron condor + futures book:
- `NIFTY 24500 CE`: `net_qty = -3_600` (Short Option, `freeze_qty = 1_800`, `tick_size = ₹0.05`)
- `NIFTY FUT`: `net_qty = +150` (Long Futures)
- `NIFTY 24800 CE`: `net_qty = +3_600` (Long Protective Hedge)
- `BANKNIFTY 51000 PE`: manually closed on broker app 2 seconds earlier (`local cache = -300`, `broker REST = 0`)

1. **Phase 1 (Latch):** CAS sets `global_mode = 0b11` + `autonomy_halted = 1` in `/tf_kill_watchdog_v1` (`< 5 ms` CLI / `< 50 ms` OOB HTTP), persists to Valkey + Postgres, broadcasts `tf.kill.latch`.
2. **Phase 2 (Cancel Working):** Queries C01 `order_book`, cancels `4` open SL-L/limit orders via reserved 20% emergency OPS lane, confirms ACKs within `2_000 ms` (`cancel_confirm_timeout_ms`).
3. **Phase 3 (Fresh Positions):** Queries live C01 `positions` REST API. Sees `BANKNIFTY 51000 PE` has `net_qty == 0` -> **skipped cleanly** (`0` accidental reverse short position, `EC-C19-05`).
4. **Phase 4 (Hedge-Safe Bucket Sort):**
   - **Bucket 1:** `NIFTY 24500 CE (-3_600)` (highest SPAN + short gamma; dispatched FIRST).
   - **Bucket 2:** `NIFTY FUT (+150)` (Futures/EQ).
   - **Bucket 3:** `NIFTY 24800 CE (+3_600)` (**strictly gated** until `positions` confirms `NIFTY 24500 CE net_qty == 0` so protective margin benefit never disappears mid-unwind, `EC-C19-03`).
5. **Phase 5 (`freeze_qty` Slicing):** `abs(-3_600) > 1_800` -> slices Bucket 1 into two lot-aligned BUY-to-cover orders of `1_800` each (`EC-C19-10`).
6. **Phase 6 (`MARKET` + 4-Stage Step-Limit Fallback + Tick Rounding):**
   - Slice 1 (`1_800`) returns `HTTP 500` on attempt 1 -> C19 does **not** blindly resend; it re-queries `order_book`/`positions` (`250 ms` backoff), confirms `0` filled, retries.
   - Broker rejects `MARKET` on illiquid option (`EC-C19-02`) with `mid = ₹123.42`, `upper_circuit = ₹185.00`, `tick = ₹0.05`. C19 computes progressive BUY-to-cover limit prices rounded up to valid `₹0.05` (`500` fixed-point units, `EC-C20-11`), waiting `step_limit_retry_ms = 500 ms` per stage:
     - Stage 1 (`mid + 1%`): `123.42 * 1.01 = 124.6542` -> ceil to `₹0.05` = **`₹124.70`**
     - Stage 2 (`mid + 2%`): `123.42 * 1.02 = 125.8884` -> ceil to `₹0.05` = **`₹125.90`**
     - Stage 3 (`mid + 5%`): `123.42 * 1.05 = 129.5910` -> ceil to `₹0.05` = **`₹129.60`**
     - Stage 4 (`circuit_band`): **`₹185.00`** (`upper_circuit_band`; for SELL exits, floor to `₹0.05` at `-1% / -2% / -5% / lower_circuit_band`).
7. **Phase 7 (Backoff Verify & P0 Pager):** Re-queries `positions` at `250 ms -> 500 ms -> 1_000 ms -> 2_000 ms -> 5_000 ms` (up to `flatten_verify_attempts = 12`). Once Bucket 1 confirms `0`, unwinds Bucket 2 and Bucket 3. If any leg stays non-zero after 12 attempts or during an NSE circuit halt (`EC-C19-15`), fires **C12 P0 continuous escalation every `30 s`** detailing exact `BrokerId`, `InstrumentId`, residual `net_qty`, and broker error code.
8. **C18 `DRAIN_ONLY` Wind-Down Escalation Hook (`FR-C18-08`):** When a strategy in C18 `DRAIN_ONLY` reaches `75%` of `wind_down_deadline_secs` (`2_700 s`), C11 Lane 1 fires C12 P1; at `100%` (`3_600 s`) with `open_qty != 0`, it dispatches `POST http://127.0.0.1:9199/oob-kill/trip` (`Authorization: Bearer <secret/truefill/kill_switch/emergency_token>`) with `{"scope": "STRATEGY", "target": "<slot>", "mode": "FLATTEN", "reason": "GOVERNANCE_DRAIN_DEADLINE_EXCEEDED"}`, running Phases 1–7 scoped strictly to that strategy.

---

## 6. 9-Cell Fail-Closed Boot Quorum Matrix & 2-Step TOTP Re-Arm Protocol

### 6.1 Complete 9-Cell Valkey + PostgreSQL Startup Quorum Matrix (`FR-C19-06`)
On process startup, `trading-engine` sets `fail_closed_boot_lock = 1` before reading any market data, then queries BOTH Valkey (`tf:kill:*`, `tf:kill_switch:epoch`) and PostgreSQL (`kill_switch_state`) within `3_000 ms`:

| Cell # | Valkey State | PostgreSQL State | Epoch & C01 Recon Gate | Boot `fail_closed_boot_lock` | Resulting Boot State | C12 Alert Emitted |
|---|---|---|---|---|---|---|
| `1` | `CLEAR` | `CLEAR` | `vk_epoch == pg_epoch` AND clean C01 recon AND `tf-watchdog` alive | Cleared (`0`) | **`ARMED`** (only armed cell!) | `P2` System Ready |
| `2` | `CLEAR` | `CLEAR` | `vk_epoch != pg_epoch` OR C01 orphan/qty diff OR watchdog missing | Held (`1`) | **`KILLED_FAIL_CLOSED (HALT)`** | `P0` Split-Brain / Recon |
| `3` | `KILLED (m_v)` | `CLEAR` | Any | Held (`1`) | **`KILLED_FAIL_CLOSED (m_v)`** | `P0` Store Divergence |
| `4` | `CLEAR` | `KILLED (m_p)` | Any (repairs Valkey from PG truth) | Held (`1`) | **`KILLED_FAIL_CLOSED (m_p)`** | `P0` Persisted Kill |
| `5` | `KILLED (m_v)` | `KILLED (m_p)` | Any | Held (`1`) | **`KILLED_FAIL_CLOSED (max(m_v, m_p))`** | `P1` Persisted Kill |
| `6` | `UNREACHABLE` | `CLEAR` | Any | Held (`1`) | **`KILLED_FAIL_CLOSED (HALT)`** | `P0` Valkey Down |
| `7` | `CLEAR` | `UNREACHABLE` | Any | Held (`1`) | **`KILLED_FAIL_CLOSED (HALT)`** | `P0` Postgres Down |
| `8` | `UNREACHABLE` | `KILLED (m_p)` | Any | Held (`1`) | **`KILLED_FAIL_CLOSED (m_p)`** | `P0` Valkey Down + Killed |
| `9` | `KILLED` / `UNREACHABLE` | `UNREACHABLE` | Any | Held (`1`) | **`KILLED_FAIL_CLOSED (HALT)`** | `P0` Quorum Unreachable |

### 6.2 Cryptographic 2-Step TOTP + Reconciliation Re-Arm Protocol (`FR-C19-07`)
```mermaid
sequenceDiagram
  autonumber
  participant OP as Operator (UI / tf-cli)
  participant GW as api-gateway (app-auth)
  participant C01 as C01 Broker Recon
  participant DB as Postgres + Valkey + app-audit
  participant SHM as WatchdogShmRegion + NATS

  OP->>GW: Step 1: POST /api/v1/kill/rearm/preflight {scope_key}
  GW->>C01: Live REST order_book + positions recon + feed health
  alt Any orphan order, position mismatch, or store unhealthy
    GW-->>OP: HTTP 409 Conflict (Exact diff payload; latch stays KILLED)
  else Recon 100% clean & Valkey/PG healthy
    GW->>DB: Hash recon_snapshot_hash = blake3(dto) & insert kill_rearm_challenges (TTL 120s)
    GW-->>OP: HTTP 200 {rearm_challenge_id, recon_snapshot_hash, expires_at_ns}
  end

  OP->>GW: Step 2: POST /api/v1/kill/rearm/confirm {rearm_challenge_id, totp_code, reason}
  GW->>GW: Check reason (12..=500 chars), unexpired challenge & single-use RFC 6238 TOTP
  GW->>C01: Re-run live recon & assert new_hash == challenge.recon_snapshot_hash (else 409)
  GW->>DB: Atomic TX: consume challenge, app-audit, clear PG+Valkey, bump latch_epoch
  GW->>SHM: Clear scoped SHM bits + bump latch_epoch + publish tf.kill.latch
  GW-->>OP: HTTP 200 {armed: true, latch_epoch} + C12 P1 Confirmation
```

- **Replay & TOCTOU Resistance Guarantees:**
  1. **Single-Use Challenge (`kill_rearm_challenges.consumed`):** Locked via `SELECT ... FOR UPDATE`; expires strictly at `120 s` (`rearm_challenge_ttl_secs`).
  2. **Single-Use TOTP (`app-auth`):** Records `(operator_id, totp_step_30s)` in Valkey so reusing the same 6-digit code within its 30-second window returns HTTP `401` (`EC-C19-14`). In operator UI copy, this prompt is strictly labeled **"6-Digit Phone Code (Authenticator App)"** (offline 30s rolling TOTP, **never** SMS OTP, **never** required to trip Emergency Stop or tighten risk limits — required strictly to re-arm after a stop).
  3. **Live Recon Re-Hash (`ERR_RECON_CHANGED`):** If a manual fill or orphan order appears between Step 1 and Step 2, `new_recon_hash != challenge.recon_snapshot_hash` aborts re-arm with HTTP `409` (`EC-C19-13`).

---

## 7. Verification Checklist & Acceptance Gates

- [ ] **283-Byte Canonical Cert Bit-Flip Test:** Flip every single bit across bytes `0..=282` (`2_264` mutations) and confirm `ed25519_dalek::verify_strict()` rejects `100%` of mutations; Criterion benchmark `CertCache::authorize()` runs `< 200 ns` p99 (`0` heap allocs).
- [ ] **CUSUM & Migration Property Tests:** Verify exact `PROBATION` at trade `15` (`S_15 = 5.00`) and `DRAIN_ONLY` at trade `17` (`S_17 = 6.00`), EWMA slippage `+27.75%`/`+75.55%` triggers, and `1_000`-fill migration property test with `0 Paise` cap excess.
- [ ] **384-Byte SHM Layout, CAS & Quorum Tests:** Static assertions prove `size_of::<WatchdogShmRegion>() == 384`, `align_of::<WatchdogShmRegion>() == 128`, and each of the 3 blocks (Line 0 kill bitmap, Line 1 heartbeat, Line 2 watchdog status) is `128` bytes and `128`-byte aligned; unit suite proves all `9/9` boot quorum cells, two-word strategy CAS ordering, and `< 10 ns` clear-path check.
- [ ] **Chaos Drills (`C20` Drills 02, 06, 07):** Verify `HTTP 500` + `MARKET` reject step-limit tick-rounded unwind (`0` orphan shorts, `0` reversals), `SIGSTOP` `tf-watchdog` direct cancel in `< 5_000 ms`, and Postgres cert tamper P0 block.

---

## 8. Traversal

- **Parent Specs:** [C18 — Strategy Lifecycle & Approval Gates](../components/C18_lifecycle_broker_approval_gates.md) | [C19 — Fail-Safe Kill Switch & Watchdog](../components/C19_failsafe_kill_switch.md)
- **Implementation Plan:** [P2 — C09 Kernel, C18 Certs & C19 Kill (`tf-p2-f5..f6`)](../../implementation_plan/phase2/P2_f5_f6_c19_kill_and_c18_certs.md) | [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Sub-Specs:** [C09 — Kernel WAL Wire Format & Replay Spec](C09_kernel_wal_wire_format_and_replay_spec.md) | [C21 — Indian ITR FIFO, 112A & CA Pack Spec](C21_indian_itr_fifo_112a_and_ca_pack_spec.md)
- **Cross-Cutting Pillars:** [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Home:** [README.md](../../README.md) | **Architecture:** [ARCHITECTURE.md](../../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../../adr/ADR_RFC_INDEX.md)
- **Connected Components:** [C01 Broker Gateway](../components/C01_broker_gateway_market_data.md) | [C02 OMS](../components/C02_oms_l5_simulator.md) | [C03 RMS](../components/C03_indian_rms_span_charges.md) | [C09 Kernel](../components/C09_unified_deterministic_kernel.md) | [C10 Market Rules](../components/C10_bitemporal_market_rules_ledger.md) | [C12 Alerts](../components/C12_notification_alerting_engine.md) | [C14 Registry](../components/C14_permutation_search_registry.md) | [C16 Constraints](../components/C16_user_constraints_policy_engine.md) | [C20 Chaos Harness](../components/C20_chaos_verification_harness.md)
