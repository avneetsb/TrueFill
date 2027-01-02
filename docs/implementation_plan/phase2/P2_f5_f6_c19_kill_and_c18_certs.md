# TrueFill Implementation Plan — Phase 2 (`tf-p2-f5`, `tf-p2-f6`): C19 Kill Switch & C18 Ed25519 Certs (`m0013`/`m0018`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p2-f5, tf-p2-f6` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P2_F5["tf-p2-f5\n(Atomic Leaf Beads)"]
  TF_P2_F6["tf-p2-f6\n(Atomic Leaf Beads)"]
  TF_P2_F5 --> TF_P2_F6
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P2_F5 f0
  class TF_P2_F6 f1
```

---
### Feature `tf-p2-f5` — Build C19 kill switch daemon

#### `tf-p2-f5` — Build C19 emergency kill switch
- **Bead ID:** `tf-p2-f5`
- **Parent:** `tf-p2`
- **Type:** `feature`
- **Estimated Effort:** `7 atomic tasks (~35 min total)`
- **Research Completed:** `yes`
- **Owning Component(s):** `C19` (`crates/tf-shm`, `crates/tf-governance`, `bins/tf-watchdog`, `bins/tf-cli`, `services/api-gateway`, `crates/app-migrations`)

##### Objective
Implement TrueFill's out-of-band emergency kill switch: audited `384 B` `crates/tf-shm` leaf, `m0013` kill tables, 9-cell fail-closed boot quorum, 7-phase short-first `FLATTEN_ALL`, standalone `bins/tf-watchdog`, unthrottled `api-gateway` `/oob-kill/trip` proxy + 2-step TOTP re-arm, and triple-path `tf-cli kill`.

##### Description
Delivers `< 10 ns` clear-path atomic kill latch, `< 5 s` hang detection and direct broker `CANCEL_ALL` across all 3 segment-locked brokers (`Dhan=1`, `Zerodha=2`, `Fyers=3`) when `trading-engine` receives `SIGSTOP` or `kill -9`, `host_session_locks` pre-flight conflict check (`RACE-19`), zero-TOTP multi-channel tripping, and strict 2-step live-recon + TOTP re-arming. Only `crates/tf-shm` overrides `unsafe_code = "allow"` (quarantined by `ARCH-02`).

##### Context
- Spec: [C19_failsafe_kill_switch.md](../../spec/components/C19_failsafe_kill_switch.md), [SUB-C18-C19](../../spec/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f3-t8` (Phase 0 `tf-shm` spike), `tf-p1-f5-t6` (C01 emergency OPS cancel lane), `tf-p1-f2-t7` (C12 P0 alert channel).

##### Predecessors
- `tf-p0-f3-t8`, `tf-p1-f2-t7`, `tf-p1-f5-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f5`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-shm -p tf-governance -p tf-watchdog --all-targets`

##### Activity Log
- `2026-12-27`: Decomposed `tf-p2-f5` into 7 atomic task beads `tf-p2-f5-t1..t7`.

##### Decisions
- Enforced `0600` mode, `ftruncate(384)`, `mlock`, and `SHM_MAGIC = 0x5446_4B49_4C4C_5631` inside `crates/tf-shm` exclusively.

---

#### `tf-p2-f5-t1` — Build audited tf-shm 384B leaf crate
- **Bead ID:** `tf-p2-f5-t1`
- **Parent:** `tf-p2-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C19` (`crates/tf-shm/src/{lib,posix}.rs`, `crates/tf-shm/tests/cross_process_fork_kill.rs`)

##### Objective
Implement quarantined POSIX shared-memory crate `crates/tf-shm` mapping `384 B = 3 × 128 B` `WatchdogShmRegion` at `/tf_kill_watchdog_v1` with `ftruncate(384)`, `fchmod(0600)`, `mlock`, and `#![deny(unsafe_op_in_unsafe_fn)]`.

##### Description
Expose safe RAII `ShmKillLatch` wrapping `WatchdogShmRegion` (`KillLatchBlock` offset `0..128`, `EngineHeartbeatBlock` `128..256`, `WatchdogStatusBlock` `256..384`), compile-time `size_of == 384` and `align_of == 128` assertions, `#![deny(unsafe_op_in_unsafe_fn)]`, `#![deny(clippy::undocumented_unsafe_blocks)]`, zero `pub unsafe fn`, `SHM_MAGIC` / `SHM_ABI_VERSION=1` verification, and safe `kill(pid, 0)` helper. Verify via real cross-process fork + `kill -9` + `0600` permission test.

##### Context
- Spec: [C19_failsafe_kill_switch.md](../../spec/components/C19_failsafe_kill_switch.md) §6.1–§6.2, `ARCH-02` allowlist `["tf-sys-apple", "tf-shm"]`.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f3-t8` (Phase 0 `384 B` `tf-shm` spike).

##### Predecessors
- `tf-p0-f3-t8`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f5-t1`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-shm --test cross_process_fork_kill`

##### Activity Log
- `2026-12-27`: Created atomic bead for audited `crates/tf-shm` (`384 B`) leaf crate.

##### Decisions
- Verified `mlock()` return `0` at startup so kill-latch pages can never swap to disk under memory pressure.

---

#### `tf-p2-f5-t2` — Add C19 m0013 kill tables migration
- **Bead ID:** `tf-p2-f5-t2`
- **Parent:** `tf-p2-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C19` (`crates/app-migrations/src/m0013_tf_kernel_and_kill_switch.rs`)

##### Objective
Add the 3 C19 kill-switch tables to `m0013_tf_kernel_and_kill_switch.rs` seeding fail-closed default row `global:all`.

##### Description
Create `kill_switch_state` (`scope_key PK`, `scope_type CHECK`, `mode SMALLINT CHECK (0..3)`, `latch_epoch`, `trigger_channel`, seeded idempotently via `ON CONFLICT DO NOTHING` with `scope_key = 'global:all'`, `mode = 1` fail-closed `HALT_NEW_ENTRIES` until quorum clears), `kill_switch_events` (`action CHECK`, `totp_verified`, `recon_snapshot_hash`), and `kill_rearm_challenges` (`recon_snapshot_hash BYTEA CHECK (octet_length = 32)`, `consumed`). Verify `m0013` `up -> down -> up` cleanly across all 6 tables.

##### Context
- Schema DDL: [C19_failsafe_kill_switch.md](../../spec/components/C19_failsafe_kill_switch.md) §6.3, [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) §2.2 row `m0013`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f4-t1`

##### Predecessors
- `tf-p2-f4-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f5-t2`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p app-migrations -- m0013_kill_seed`

##### Activity Log
- `2026-12-27`: Created atomic bead for the 3 C19 tables and `global:all` seed in `m0013`.

##### Decisions
- Seeded `global:all` fail-closed (`mode = 1`) so a brand-new database never allows accidental live orders prior to explicit operator re-arm.

---

#### `tf-p2-f5-t3` — Implement 9-cell fail-closed boot quorum
- **Bead ID:** `tf-p2-f5-t3`
- **Parent:** `tf-p2-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C19` (`crates/tf-governance/src/{kill_switch,quorum}.rs`)

##### Objective
Implement `< 10 ns` `KillLatchBlock` bitmask math, `allows_intent()` gating, and the exhaustive 9-cell Valkey + PostgreSQL fail-closed boot quorum evaluator.

##### Description
Implement `effective_mode()` (single `Acquire` load checking `FAST_CLEAR_MASK = 0x0000_FFFF_FFFF_FFFF`), monotonic CAS escalation across `Global`/`BrokerAccount`/`Segment`/`Strategy`, and exact 9-cell boot truth table (`CLEAR+CLEAR+equal_epoch+clean_recon -> ARMED`; every other combination including `UNREACHABLE`, epoch mismatch, or store divergence -> `KILLED_FAIL_CLOSED(max mode)` + P0/P1 alert tag). Bench clear path confirming `< 10 ns` p99.

##### Context
- Truth table: [C19_failsafe_kill_switch.md](../../spec/components/C19_failsafe_kill_switch.md) `FR-C19-01`, `FR-C19-02`, `FR-C19-06`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f5-t1`, `tf-p2-f5-t2`

##### Predecessors
- `tf-p2-f5-t1`, `tf-p2-f5-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f5-t3`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-governance --lib kill_switch quorum && cargo bench -p tf-governance -- kill_switch_latch_clear --test`

##### Activity Log
- `2026-12-27`: Created atomic bead for `< 10 ns` latch bitmask and 9-cell boot quorum matrix.

##### Decisions
- Verified all 9 truth-table cells deterministically with zero silent armed fallbacks.

---

#### `tf-p2-f5-t4` — Build 7-phase short-first flatten coordinator
- **Bead ID:** `tf-p2-f5-t4`
- **Parent:** `tf-p2-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C19` (`crates/tf-governance/src/flatten_engine.rs`)

##### Objective
Implement the deterministic 7-phase hedge-safe `FLATTEN_ALL` coordinator enforcing `cancel_confirm_timeout_ms=2000`, short-first unwind ordering, freeze-qty slicing, and 4-stage tick-rounded step-limit fallback.

##### Description
Execute strictly: (1) latch `0b11` + `tf.kill.latch`, (2) cancel working orders (`cancel_confirm_timeout_ms=2000`), (3) fetch fresh broker REST positions skipping `net_qty == 0`, (4) sort Bucket 1 (`Short Options`) -> Bucket 2 (`FUT/EQ`) -> Bucket 3 (`Long Hedges` strictly after Bucket 1 fills), (5) slice past C10 `freeze_qty` via reserved `20%` emergency OPS lane, (6) dispatch `MARKET` with `500 ms` 4-stage step-limit fallback (`±1% -> ±2% -> ±5% -> circuit_band` rounded to tick size), (7) re-query positions with `250 ms..5000 ms` exponential backoff (`12` attempts) + P0 escalation every `30 s`.

##### Context
- Spec: [C19_failsafe_kill_switch.md](../../spec/components/C19_failsafe_kill_switch.md) `FR-C19-04`, §2.3.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f5-t3`, `tf-p1-f1-t6` (C10 `freeze_qty`, `tick_size`, circuit bands), `tf-p1-f5-t6` (C01 emergency OPS lane).

##### Predecessors
- `tf-p2-f5-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f5-t4`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-governance --lib flatten_engine`

##### Activity Log
- `2026-12-27`: Created atomic bead for 7-phase short-first `FLATTEN_ALL` coordinator.

##### Decisions
- Skipped `net_qty == 0` legs returned from live REST positions so manually closed mobile trades can never be accidentally reversed.

---

#### `tf-p2-f5-t5` — Build standalone tf-watchdog OOB daemon
- **Bead ID:** `tf-p2-f5-t5`
- **Parent:** `tf-p2-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C19` (`bins/tf-watchdog/src/{main,oob_server}.rs`, `infra/launchd/com.truefill.watchdog.plist`)

##### Objective
Build standalone minimal `#![forbid(unsafe_code)]` daemon `bins/tf-watchdog` (`< 15 MB` RSS, `DB_POOL_MAX_CONNECTIONS=2`) polling `CLOCK_MONOTONIC` heartbeats (`SHUTDOWN_CLEAN=3` aware) and serving `127.0.0.1:9199/oob-kill/{trip,status}`.

##### Description
Run `250 ms` `CLOCK_MONOTONIC` loop independent of `tf-kernel` and Tokio UI pools with `DB_POOL_MAX_CONNECTIONS=2` (validated `<= 64` by `app-pools`; 7-service total `64 <= 100`). If `now_mono_ns - last_ts_ns > watchdog_timeout_ms * 1_000_000` (`3_000 ms` default) OR `kill(engine_pid, 0) == ESRCH` while `engine_state != SHUTDOWN_CLEAN (3)`, set `watchdog_tripped=1` + `CANCEL_ALL` in `/tf_kill_watchdog_v1`, persist Valkey/Postgres, cancel working broker orders directly via OpenBao read-only `secret/truefill/broker/sessions/*`, and emit C12 `P0`. Refuse startup if `oob_http_bind_addr` is not loopback or Tailnet (`100.64.0.0/10`); authenticate requests with bearer `secret/truefill/kill_switch/emergency_token`.

##### Context
- Spec: [C19_failsafe_kill_switch.md](../../spec/components/C19_failsafe_kill_switch.md) `FR-C19-03`, `FR-C19-05`, `PRE-C19-04`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f5-t1`, `tf-p2-f5-t3`

##### Predecessors
- `tf-p2-f5-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f5-t5`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-watchdog --all-targets`

##### Activity Log
- `2026-12-27`: Created atomic bead for standalone `bins/tf-watchdog` (`127.0.0.1:9199`).

##### Decisions
- Added explicit `ENGINE_STATE_SHUTDOWN_CLEAN = 3` guard so graceful post-close engine stops never trigger false `P0` watchdog cancels.

---

#### `tf-p2-f5-t6` — Add api-gateway OOB proxy re-arm
- **Bead ID:** `tf-p2-f5-t6`
- **Parent:** `tf-p2-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C19` (`crates/tf-governance/src/rearm.rs`, `services/api-gateway/src/routes/oob_kill.rs`)

##### Objective
Mount unthrottled zero-rate-limit `POST /oob-kill/trip` proxy (plus `OPTIONS /oob-kill/health`) and 2-step TOTP re-arm endpoints (`/api/v1/kill/rearm/{preflight,confirm}`) in `services/api-gateway`.

##### Description
Bypass standard rate limiters and normal request queues on `POST /oob-kill/trip` forwarding directly to `http://127.0.0.1:9199/oob-kill/trip` (`secret/truefill/kill_switch/emergency_token`, zero TOTP to trip) for Sticky Safety Header, raw-HTML crash fallback, and Telegram `/kill`. Implement Step 1 `preflight` (live C01/C02 recon -> `120 s` `rearm_challenge_id` bound to 32B `recon_snapshot_hash`, `409` on mismatch) and Step 2 `confirm` (single-use RFC 6238 6-digit TOTP via `app-auth`, trimmed `reason >= 12` chars, atomic `app-audit` + PG + Valkey + SHM clear + `tf.kill.latch`).

##### Context
- Spec: [C19_failsafe_kill_switch.md](../../spec/components/C19_failsafe_kill_switch.md) `FR-C19-07`, §6.4.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f5-t5`, `tf-p1-f2-t7` (`app-auth`, `app-audit`).

##### Predecessors
- `tf-p2-f5-t5`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f5-t6`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p api-gateway --test oob_kill_and_rearm`

##### Activity Log
- `2026-12-27`: Created atomic bead for unthrottled `/oob-kill/trip` proxy and 2-step TOTP re-arm.

##### Decisions
- Enforced single-use `rearm_challenge_id` (`consumed = TRUE`) and `>= 12`-char audit reason so re-arm tokens can never replay.

---

#### `tf-p2-f5-t7` — Add tf-cli triple-path kill subcommand
- **Bead ID:** `tf-p2-f5-t7`
- **Parent:** `tf-p2-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C19` (`bins/tf-cli/src/kill.rs`)

##### Objective
Implement `tf-cli kill` (`trip`, `status`, `rearm`) dispatching triple-path emergency trips across POSIX SHM, `127.0.0.1:9199/oob-kill/trip`, and Valkey/Postgres persistence.

##### Description
Implement `truefill kill --scope <global|broker|segment|strategy> --mode <halt|cancel|flatten> [--target <id>] [--reason <msg>]` flipping `/tf_kill_watchdog_v1` directly (`< 5 ms`), posting to `127.0.0.1:9199/oob-kill/trip` (`< 50 ms`), and mirroring to Valkey + Postgres best-effort (succeeding exit `0` if SHM or OOB HTTP confirms trip). Implement `status` (falls back straight to `GET 127.0.0.1:9199/oob-kill/status` if `api-gateway` is down) and `rearm --scope ... --totp <6-digits> --reason ...` calling the 2-step gateway API.

##### Context
- Spec: [C19_failsafe_kill_switch.md](../../spec/components/C19_failsafe_kill_switch.md) §6.4.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f5-t5`, `tf-p2-f5-t6`

##### Predecessors
- `tf-p2-f5-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f5-t7`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-cli --lib kill`

##### Activity Log
- `2026-12-27`: Created atomic bead for triple-path `tf-cli kill` subcommand.

##### Decisions
- Ordered direct SHM flip first so even a hung HTTP daemon or paused Postgres never blocks `< 5 ms` latch activation.

---

---

### Feature `tf-p2-f6` — Build C18 Ed25519 promotion certs

#### `tf-p2-f6` — Build C18 certification gate
- **Bead ID:** `tf-p2-f6`
- **Parent:** `tf-p2`
- **Type:** `feature`
- **Estimated Effort:** `5 atomic tasks (~25 min total)`
- **Research Completed:** `yes`
- **Owning Component(s):** `C18` (`crates/tf-governance`, `crates/app-migrations`, `services/api-gateway`)

##### Objective
Implement C18's 5 `m0018` governance tables, exact 283-byte canonical `TRUEFILL-CERT-V1` OpenBao Ed25519 signer, `< 200 ns` in-memory `CertCache` with `tf:governance:rev_epoch` sync, dossier/approve/revoke/matrix APIs, and tamper/expiry proofs.

##### Description
Delivers cryptographic authorization per `(Strategy × 3 Brokers)` cell (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX) ensuring no unapproved, tampered, revoked, expired, stale-capital (`> 30 s` `BlockReason::StaleBrokerCapital`), multi-underlying-conflicting (`MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (superseding legacy = 1)`), or hash-drifted strategy can ever send live `Opening` or `ScaleIn` orders through C09 Stage 10a (`RiskReducing` and `EmergencyFlatten` always permitted).

##### Context
- Spec: [C18_lifecycle_broker_approval_gates.md](../../spec/components/C18_lifecycle_broker_approval_gates.md), [SUB-C18-C19](../../spec/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md).

##### Priority
`P0`

##### Dependencies
- `tf-p2-f4-t1` (sequential migration baseline), `tf-p1-f2-t7` (OpenBao Transit + `app-auth` TOTP + `app-audit`).

##### Predecessors
- `tf-p1-f2-t7`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f6`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-governance --test cert_bitflip_and_fsm && make check-migrations`

##### Activity Log
- `2026-12-27`: Decomposed `tf-p2-f6` into 5 atomic task beads `tf-p2-f6-t1..t5`.

##### Decisions
- Kept C18 CUSUM decay and zero-overlap migration expansion scoped in Phase 4 while shipping complete 283B Ed25519 signing, verification, revocation, and matrix APIs in Phase 2.

---

#### `tf-p2-f6-t1` — Add C18 m0018 governance tables migration
- **Bead ID:** `tf-p2-f6-t1`
- **Parent:** `tf-p2-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C18` (`crates/app-migrations/src/m0018_tf_governance_and_autofactory.rs`)

##### Objective
Create the 5 C18 governance tables inside `m0018_tf_governance_and_autofactory.rs` enforcing `octet_length(canonical_payload) = 283` and `octet_length(ed25519_sig) = 64` `CHECK` constraints.

##### Description
Create `strategy_broker_deployments` (9-stage `CHECK`, `PRIMARY KEY (strategy_id, broker_account_id)`), `promotion_dossiers` (`machine_checks_passed`, `checks_breakdown_json`, `artifact_hashes_json`, `status CHECK`), `promotion_certificates` (`canonical_payload BYTEA CHECK (octet_length = 283)`, `ed25519_sig BYTEA CHECK (octet_length = 64)`, `key_version`, `expires_at_ns`), `cert_revocations`, and `retirement_postmortems` (`canonical_ast_hash` 32B `CHECK`). Leave the 4 additive `C17` AutoFactory tables scoped cleanly to Phase 4 (`tf-p4-f4-t1`) inside the same reversible `m0018` migration module.

##### Context
- Schema DDL: [C18_lifecycle_broker_approval_gates.md](../../spec/components/C18_lifecycle_broker_approval_gates.md) §6.3, [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) §2.2 row `m0018`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f5-t2` (prior migration baseline).

##### Predecessors
- `tf-p2-f5-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f6-t1`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p app-migrations -- m0018_governance_cert_length_checks`

##### Activity Log
- `2026-12-27`: Created atomic bead for the 5 C18 governance tables in `m0018`.

##### Decisions
- Enforced exact `283`/`64` byte lengths at PostgreSQL constraint level so malformed rows can never enter `promotion_certificates`.

---

#### `tf-p2-f6-t2` — Build 283B canonical OpenBao signer
- **Bead ID:** `tf-p2-f6-t2`
- **Parent:** `tf-p2-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C18` (`crates/tf-governance/src/cert.rs`, `services/api-gateway/src/clients/openbao_signer.rs`)

##### Objective
Implement exact 283-byte big-endian `TRUEFILL-CERT-V1` canonical encoding and OpenBao Transit (`transit/keys/truefill-cert-signer`) Ed25519 signing client.

##### Description
Implement `PromotionCert::canonical_signing_bytes() -> [u8; 283]` matching exact byte offsets `0..16` domain separator `b"TRUEFILL-CERT-V1"`, `16..18` schema version, `18..34` cert UUID, `34..50` strategy UUID, `50` `broker_id`, `51..83` BLAKE3(`broker_account_id`), `83` `stage`, `84..212` 4 artifact hashes (`strategy_ir`, `ml_model`, `position_mgmt`, `kernel_version`), `212..240` cap/lots/issued/expires, `240..272` `approved_by_hash`, `272..276` `key_version`, `276..283` zero reserved bytes. Call `POST /v1/transit/sign/truefill-cert-signer` (non-exportable key) returning 64-byte signature; fail closed with HTTP `503` if OpenBao is unreachable.

##### Context
- Spec: [C18_lifecycle_broker_approval_gates.md](../../spec/components/C18_lifecycle_broker_approval_gates.md) `FR-C18-04`, `PRE-C18-04`, §6.2.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f6-t1`, `tf-p1-f2-t7` (`app-secrets` OpenBao client).

##### Predecessors
- `tf-p2-f6-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f6-t2`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-governance --lib cert`

##### Activity Log
- `2026-12-27`: Created atomic bead for 283-byte canonical `TRUEFILL-CERT-V1` OpenBao Ed25519 signer.

##### Decisions
- Private signing key never leaves OpenBao Transit; `trading-engine` pins only versioned 32-byte Ed25519 public verifying keys.

---

#### `tf-p2-f6-t3` — Build CertCache with rev_epoch sync
- **Bead ID:** `tf-p2-f6-t3`
- **Parent:** `tf-p2-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C18` (`crates/tf-governance/src/cert_cache.rs`)

##### Objective
Implement `< 200 ns` zero-alloc in-memory `CertCache` running `ed25519-dalek 3.0.0` (mandatory `verify_strict()`, default `zeroize`) on load/reload and cross-checking monotonic Valkey `tf:governance:rev_epoch`.

##### Description
Verify every non-revoked cert once on load/NATS `tf.certs.updated` against pinned OpenBao verifying keys using `verify_strict()` (non-malleable). Any failure rejects the entry, blocks `Opening`/`ScaleIn`, and returns `emit_p0_tamper = true`. Expose `CertCache::authorize(strat, broker_acct, hashes, intent, req_cap, req_lots, now_ns) -> CertAuthDecision` completing in `< 200 ns` p99 with `0` allocations (`RiskReducing`/`EmergencyFlatten` always return `AllowRiskReducingOnly` rather than blocking exits). Track `tf:governance:rev_epoch` for `< 100 ms` revocation propagation.

##### Context
- Spec: [C18_lifecycle_broker_approval_gates.md](../../spec/components/C18_lifecycle_broker_approval_gates.md) `PRE-C18-02`, `PRE-C18-03`, `NFR-C18-01`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f6-t2`

##### Predecessors
- `tf-p2-f6-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f6-t3`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-governance --lib cert_cache && cargo bench -p tf-governance -- governance_cert_cache_hit --test`

##### Activity Log
- `2026-12-27`: Created atomic bead for `< 200 ns` `CertCache` and `tf:governance:rev_epoch` sync.

##### Decisions
- Verified signatures once on load/update so Stage 10a stays strictly `< 200 ns` per live order without sacrificing cryptographic guarantees.

---

#### `tf-p2-f6-t4` — Wire C18 dossier approval matrix APIs
- **Bead ID:** `tf-p2-f6-t4`
- **Parent:** `tf-p2-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C18` (`crates/tf-governance/src/{lifecycle,dossier}.rs`, `services/api-gateway/src/routes/governance.rs`)

##### Objective
Expose C18 dossier compilation, TOTP-gated OpenBao approval, zero-TOTP revocation/demotion, and `(Strategy × 3 Brokers)` matrix APIs in `services/api-gateway`.

##### Description
Implement `GET /api/v1/governance/matrix`, `POST /api/v1/governance/dossiers` (validating machine prerequisites and returning `checks_breakdown_json`), `POST /api/v1/governance/dossiers/{dossier_id}/approve` (`app-auth` TOTP + `X-Idempotency-Key`, verifies `LiveBrokerAccountState` freshness `<= 5 s` + live C03 cash headroom `>= 20%` returning `409 ERR_DOSSIER_STALE_MARGIN` on stale cash and enforces `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (superseding legacy = 1)`, signs via OpenBao, writes `tf:governance:cert:*`, publishes `tf.certs.updated`), `POST /api/v1/governance/dossiers/{dossier_id}/reject`, and `POST /api/v1/governance/deployments/transition` (zero-TOTP downward brake to `DRAIN_ONLY`/`RETIRED`, increments `tf:governance:rev_epoch`).

##### Context
- Spec: [C18_lifecycle_broker_approval_gates.md](../../spec/components/C18_lifecycle_broker_approval_gates.md) §6.4, `ARCH-06` (`observe_router` + `--dump-openapi`).

##### Priority
`P1`

##### Dependencies
- `tf-p2-f6-t3`, `tf-p2-f2-t4` (C03 cash headroom check).

##### Predecessors
- `tf-p2-f6-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f6-t4`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p api-gateway --test governance_cert_apis`

##### Activity Log
- `2026-12-27`: Created atomic bead for C18 dossier, approve, revoke, and matrix APIs.

##### Decisions
- Kept downward brakes (`DRAIN_ONLY`, `RETIRED`, revoke) zero-TOTP while requiring RFC 6238 TOTP for every upward capital ramp.

---

#### `tf-p2-f6-t5` — Verify C18 crypto tamper expiry tests
- **Bead ID:** `tf-p2-f6-t5`
- **Parent:** `tf-p2-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C18` (`crates/tf-governance/tests/cert_bitflip_and_fsm.rs`)

##### Objective
Verify exhaustive 2,264 single-bit flip tamper rejections, 9×9 lifecycle FSM guard coverage, hash drift blocking, revocation sync, and certificate expiry enforcement.

##### Description
Flip every single bit across all `283` bytes (`2,264` iterations) of a valid Ed25519-signed `PromotionCert` and assert `CertCache::load()` rejects `100%` with `InvalidEd25519Signature` and `emit_p0_tamper = true`. Test 1-bit changes to `strategy_ir_hash`, `ml_model_hash`, `position_mgmt_hash`, and `kernel_version`, expired `expires_at_ns <= now_ns`, revoked certs (`tf:governance:rev_epoch`), and all 81 `(from, to)` transitions in `DeploymentStage` FSM. Assert `OrderIntent::RiskReducing` always stays allowed.

##### Context
- Spec: [C18_lifecycle_broker_approval_gates.md](../../spec/components/C18_lifecycle_broker_approval_gates.md) §6.6 (`cert_bitflip_and_fsm.rs`).

##### Priority
`P0`

##### Dependencies
- `tf-p2-f6-t3`, `tf-p2-f6-t4`

##### Predecessors
- `tf-p2-f6-t4`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f6-t5`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-governance --test cert_bitflip_and_fsm`

##### Activity Log
- `2026-12-27`: Created atomic bead for 2,264 single-bit flip, expiry, and 9×9 FSM tests.

##### Decisions
- Verified all `283 × 8 = 2,264` bits deterministically rather than random sampling so reserved bytes `276..283` are covered 100%.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P2_f4_c09_deterministic_kernel](P2_f4_c09_deterministic_kernel.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
