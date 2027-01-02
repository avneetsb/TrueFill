# TrueFill Implementation Plan — Phase 1 (`tf-p1-f2`, `tf-p1-f3`): C11 Resumable Jobs & C12 Alerting (`m0010`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p1-f2, tf-p1-f3` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P1_F2["tf-p1-f2\n(Atomic Leaf Beads)"]
  TF_P1_F3["tf-p1-f3\n(Atomic Leaf Beads)"]
  TF_P1_F2 --> TF_P1_F3
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P1_F2 f0
  class TF_P1_F3 f1
```

---
### Feature `tf-p1-f2` — Build C11 Resumable Job Engine (`m0010`, Seam `S7`)

#### `tf-p1-f2` — Build C11 Resumable Job Engine

- **Bead ID:** `tf-p1-f2`
- **Parent:** `tf-p1`
- **Type:** `feature`
- **Estimated Effort:** `~35 min` (`7` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C11 (`crates/app-jobs`, `crates/app-migrations`, `services/event-worker`)

##### Objective
Create C11 `m0010` job tables (4 tables + `SKIP LOCKED` index), harden `crates/app-jobs` (seam `S7`: `&self.registry.kinds()` filtering, fenced `lease_token` commits with `touch_lease`, transactional `cancel_requested` `SELECT FOR UPDATE`, recurring stale-cron recovery), implement all 8 `CheckpointCursor` schemas, wire `DAG_PRE_MARKET_READINESS` (`08:30 IST`), and enforce Lane 3 preemption (`08:40`/`08:45 IST`, `30 s` grace -> `40 s SIGKILL`).

##### Description
Extends `rust-app-scaffold v1.2.3`'s `crates/app-jobs` in-place rather than introducing a duplicate scheduler crate. Eliminates three scaffold concurrency hazards (seam `S7`: unclaimed unknown-kind starvation, zombie-worker checkpoint overwrites, and stale recurring interval/cron locks) while wiring Indian market-calendar orchestration and cooperative Lane 3 GPU/E-core preemption.

##### Context
Grounded in [`C11_resumable_job_workflow_engine.md`](../../spec/components/C11_resumable_job_workflow_engine.md) and [`ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md`](../../spec/pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) §3.

##### Priority
`P0` (Drives Pre-Market DAG, all `18` updaters (`14` base + `4` circular watchers in `tf-p1-f14-t5`), C13 compaction, and Phase 3–4 research lanes).

##### Dependencies
- `tf-p0-f2-t8` (`crates/app-jobs` workspace baseline ready)
- `tf-p0-f3-t8` (`crates/app-migrations` anchor setup)
- `tf-p0-f5-d1` (PostgreSQL 17 container ready)
- `tf-p0-f5-d3` (NATS 2.15 JetStream container ready)

##### Predecessors
- `tf-p0`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p app-jobs -- --nocapture`

##### Activity Log
- `2026-12-27`: Feature bead authored with 7 leaves `tf-p1-f2-t1..t7`.

##### Decisions
- Extended `crates/app-jobs` in-place per `SCAFFOLD_INTEGRATION_GUIDE.md` §6.1 instead of creating a separate `tf-jobs` crate.

---

#### `tf-p1-f2-t1` — Author C11 `m0010` Job Tables

- **Bead ID:** `tf-p1-f2-t1`
- **Parent:** `tf-p1-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C11 (`crates/app-migrations/src/m0010_tf_workflow_jobs_and_alerts.rs`)

##### Objective
Create the 4 C11 PostgreSQL 17 tables (`job_dag_runs`, `jobs`, `job_dag_edges`, `job_dlq`) and `SKIP LOCKED` claim index `idx_jobs_claim_lane_run_after` inside `m0010_tf_workflow_jobs_and_alerts.rs`.

##### Description
Register `m0010_tf_workflow_jobs_and_alerts` at `// FACTORY_ANCHOR:migration_mods` and `// FACTORY_ANCHOR:migration_list` in `crates/app-migrations/src/lib.rs`. Create `job_dag_runs`, `jobs` (including `lane SMALLINT`, `idempotency_key TEXT UNIQUE`, `lease_token BIGINT`, `lease_expires_at`, `pause_requested`, `cancel_requested`, `requires_nvme_headroom`, `checkpoint_json JSONB`, `progress_pct`, `catch_up_policy`, `market_trigger_spec`), `job_dag_edges` (`failure_policy CHECK IN ('HARD_BLOCK','DEGRADED_CONTINUE')`), and `job_dlq` (`poison_pill BOOLEAN`, `replayed_job_id`). Add partial indexes `idx_jobs_claim_lane_run_after` and `idx_jobs_stale_lease`. Coordinate file ownership with `tf-p1-f3-t1`, which appends the 5 C12 alert tables in the same migration module.

##### Context
Exact DDL specified in `C11_resumable_job_workflow_engine.md` L283–L365 and `DATABASE_AND_SCHEMA_DESIGN.md` §2.2.

##### Priority
`P0` (Blocks all C11 and C12 database code).

##### Dependencies
- `tf-p1-f1-t1` (Migration ordering after `m0007`; runs after `m0009` in final chain)

##### Predecessors
- `tf-p1-f1-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `make check-migrations && psql "$DATABASE_URL" -Atc "SELECT count(*) FROM pg_indexes WHERE indexname IN ('idx_jobs_claim_lane_run_after','idx_jobs_stale_lease')" | grep -qx 2`

##### Activity Log
- `2026-12-27`: Task authored with exact 4-table C11 schema.

##### Decisions
- Ordered `m0010` `down()` drops to remove C12 child tables before `job_dlq`, `job_dag_edges`, `jobs`, `job_dag_runs`.

---

#### `tf-p1-f2-t2` — Filter Job Claims by Registry Kinds

- **Bead ID:** `tf-p1-f2-t2`
- **Parent:** `tf-p1-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C11 (`crates/app-jobs/src/worker.rs`)

##### Objective
Extend `app-jobs` claim query with `AND job_kind = ANY($5::TEXT[])` using `&self.registry.kinds()` so workers never claim unregistered job kinds from sibling binaries (scaffold seam `S7`).

##### Description
Expose `pub fn kinds(&self) -> Vec<String>` on `JobRegistry`. Pass `&self.registry.kinds()` as `$5` into the `FOR UPDATE SKIP LOCKED` claim statement alongside `lane = ANY($1::SMALLINT[])`, the NVMe headroom guard `($2::BOOLEAN = FALSE OR requires_nvme_headroom = FALSE)`, `$3 = worker_id`, and `$4 = lease_secs`, plus `AND pause_requested = FALSE AND cancel_requested = FALSE`. Return immediately with zero DB mutation when `registry.kinds().is_empty()`. Add unit test inserting an unknown job kind alongside a registered kind and asserting the worker claims only the registered kind without incrementing `attempt`.

##### Context
Fixes scaffold seam `S7` cross-worker job stealing between `event-worker` (Lanes 1–2) and `research-worker` (Lane 3).

##### Priority
`P0` (Prevents poisoned DLQ loops when multiple services share `jobs`).

##### Dependencies
- `tf-p1-f2-t1` (`jobs` table and `idx_jobs_claim_lane_run_after`)

##### Predecessors
- `tf-p1-f2-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p app-jobs worker::tests::claims_only_registered_kinds`

##### Activity Log
- `2026-12-27`: Task authored addressing scaffold seam `S7` kind filtering.

##### Decisions
- Filtered in SQL inside the `SKIP LOCKED` CTE rather than in Rust post-claim so rows stay immediately claimable by owning workers.

---

#### `tf-p1-f2-t3` — Implement Fenced `lease_token` Heartbeat

- **Bead ID:** `tf-p1-f2-t3`
- **Parent:** `tf-p1-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C11 (`crates/app-jobs/src/lease.rs`)

##### Objective
Implement monotonically incremented fenced `lease_token` checkpoint commits, finalization updates, and periodic `touch_lease` heartbeat renewal (`90 s` TTL, `30 s` pulse) in `crates/app-jobs/src/lease.rs` (seam `S7`).

##### Description
Increment `lease_token = j.lease_token + 1` on every `SKIP LOCKED` claim. Require `WHERE job_id = $1 AND state = 'RUNNING' AND lease_token = $expected` on `commit_checkpoint()`, `complete_job()`, `fail_job()`, and `touch_lease()`. Treat `0` rows affected as typed `LeaseError::StaleFenceToken` triggering immediate cooperative abort so stalled zombie workers can never overwrite newer checkpoint state. Spawn a scoped heartbeat task renewing `lease_expires_at = NOW() + INTERVAL '90 seconds'` every `30 s` and canceling its `CancellationToken` on `StaleFenceToken` (or `pause_requested` / `cancel_requested = TRUE`).

##### Context
Exact fenced-lease SQL contract defined in `ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md` §3.3.3.

##### Priority
`P0` (Required for EG-P1-5 crash-resume drill with `0` duplicate writes).

##### Dependencies
- `tf-p1-f2-t1` (`jobs.lease_token` column)

##### Predecessors
- `tf-p1-f2-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p app-jobs lease::tests::stale_fence_token_aborts`

##### Activity Log
- `2026-12-27`: Task authored addressing scaffold seam `S7` fenced lease tokens.

##### Decisions
- Set heartbeat interval to `30 s` (`<= 1/3` of `90 s` TTL, matching `workflow.lease.heartbeat_interval_secs = 30`) so transient DB latency spikes survive before lease expiry.

---

#### `tf-p1-f2-t4` — Fix Transactional Cancel, Stale Recovery

- **Bead ID:** `tf-p1-f2-t4`
- **Parent:** `tf-p1-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C11 (`crates/app-jobs/src/reaper.rs`, `crates/app-jobs/src/cancel.rs`)

##### Objective
Wrap `cancel_requested` handling inside a `SELECT ... FOR UPDATE` transaction and add recurring `interval`/`cron` stale-lease recovery in `crates/app-jobs` (seam `S7`).

##### Description
Replace non-transactional cancel checks with a single Postgres transaction selecting the row `FOR UPDATE`, checking `state`, setting `cancel_requested = TRUE` (or transitioning queued rows directly to `CANCELLED`), and appending an `app-audit` record. Implement `reap_stale_leases()` querying `idx_jobs_stale_lease` (`state = 'RUNNING' AND lease_expires_at < NOW()`): re-queue non-poison rows with capped full-jitter backoff, quarantine rows reaching `3` crashes without advancing `checkpoint_json` into `job_dlq` (`poison_pill = TRUE`), and reset recurring `interval`/`cron` jobs honoring `COALESCE_LATEST` vs `RUN_EACH` `catch_up_policy`.

##### Context
Eliminates lost cancels during concurrent claim transitions and recovers stuck recurring schedules after host sleep or `SIGKILL`.

##### Priority
`P0` (Required by EG-P1-5 and `PRE-C11-07` DB-polling fallback).

##### Dependencies
- `tf-p1-f2-t3` (Fenced `lease_token` primitives)

##### Predecessors
- `tf-p1-f2-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p app-jobs reaper::tests:: cancel::tests::`

##### Activity Log
- `2026-12-27`: Task authored addressing scaffold seam `S7` transactional cancel + recurring stale recovery.

##### Decisions
- Used `poison_pill = TRUE` after `3` consecutive crashes with identical `checkpoint_json` to halt infinite crash loops.

---

#### `tf-p1-f2-t5` — Define Eight `CheckpointCursor` Schemas

- **Bead ID:** `tf-p1-f2-t5`
- **Parent:** `tf-p1-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C11 (`crates/app-jobs/src/checkpoint.rs`)

##### Objective
Implement the versioned tagged enum `CheckpointCursor` covering all 8 long-running TrueFill job types with strict `serde` validation and round-trip unit tests.

##### Description
Define `#[serde(tag = "job_type", rename_all = "snake_case")] pub enum CheckpointCursor` with variants matching `C11` §6.2 and `SUB-C10-C11-C12-C13` §4.4 verbatim: `Backfill`, `Compaction`, `BacktestOptSweep`, `StrategyDiscovery`, `MlTraining`, `LedgerPostExit`, `AutoFactory`, and `TaxReconcile`. Every variant carries `schema_version: u16` (`1`) and rejects unknown fields (`#[serde(deny_unknown_fields)]`). Provide monotonic progress checker `cursor.advances_past(&prev)` used by the poison-pill classifier in `reaper.rs`.

##### Context
Shared typed checkpoint contract across C01, C02, C04, C05, C08, C13, C17, and C21.

##### Priority
`P0` (Required for C13 compaction/backfill and crash-resume tests).

##### Dependencies
- `tf-p1-f2-t3` (Fenced `commit_checkpoint` accepts `CheckpointCursor`)

##### Predecessors
- `tf-p1-f2-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p app-jobs checkpoint::tests::all_eight_variants_roundtrip`

##### Activity Log
- `2026-12-27`: Task authored with all 8 canonical `CheckpointCursor` variants.

##### Decisions
- Enforced `#[serde(deny_unknown_fields)]` plus `schema_version` to catch cursor drift loudly on resume.

---

#### `tf-p1-f2-t6` — Build `DAG_PRE_MARKET_READINESS` Orchestrator

- **Bead ID:** `tf-p1-f2-t6`
- **Parent:** `tf-p1-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C11 (`crates/app-jobs/src/dag.rs`, `services/event-worker/src/dags/pre_market.rs`)

##### Objective
Implement the C11 DAG executor supporting `HARD_BLOCK` and `DEGRADED_CONTINUE` edges plus `DAG_PRE_MARKET_READINESS` triggered at `08:30 IST` (`NSE_OPEN-45m`) with holiday skip logic.

##### Description
Parse C10 Market-Calendar Cron DSL (`NSE_OPEN-45m;TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE;CATCHUP=COALESCE_LATEST`) in `dag.rs`, verifying `PRE-C11-02` `30 d` calendar coverage before firing. On `FULL_HOLIDAY`, record `job_dag_runs.state = 'SKIPPED_HOLIDAY'` and emit a quiet C12 `P3` event. On trading days, fan out 3-broker auth (`Dhan=1`, `Zerodha=2`, `Fyers=3`, `DEGRADED_CONTINUE`), instrument masters (`HARD_BLOCK`), NCL SPAN `.spn` (`HARD_BLOCK`), and ban/freeze/corporate-action sync (`HARD_BLOCK`), converging on margin sync (`LiveBrokerAccountState`) -> Lane 3 pause check -> C06/C09 warmup -> `09:00 IST` C12 green-light card.

##### Context
Satisfies EG-P1-2 and isolates single-broker auth/CAPTCHA failures so healthy brokers stay online (`DEGRADED_SUCCEEDED`).

##### Priority
`P0` (Required for automated daily pre-market readiness).

##### Dependencies
- `tf-p1-f1-t2` (`RulesCalendar` holiday and session lookup)
- `tf-p1-f2-t4` (Reaper and cancel semantics)
- `tf-p1-f2-t5` (`CheckpointCursor` schemas)

##### Predecessors
- `tf-p1-f1-t2`, `tf-p1-f2-t4`, `tf-p1-f2-t5`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p app-jobs dag::tests::pre_market_holiday_and_degraded_continue`

##### Activity Log
- `2026-12-27`: Task authored with exact `08:30 IST` edge policies.

##### Decisions
- Used `DEGRADED_CONTINUE` exclusively for per-broker auth nodes; market-wide masters, SPAN, and ban lists stay `HARD_BLOCK`.

---

#### `tf-p1-f2-t7` — Implement Lane 3 Cooperative Preemption

- **Bead ID:** `tf-p1-f2-t7`
- **Parent:** `tf-p1-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C11 (`crates/app-jobs/src/preempt.rs`)

##### Objective
Implement Lane 3 preemption supervisor firing soft-stop at `08:40 IST`, hard pause on `tf.jobs.control.3` at `08:45 IST`, `30 s` cooperative grace, `SIGTERM` at `+30 s`, and `SIGKILL` escalation at `+40 s`.

##### Description
Execute preemption across four triggers: `08:40 IST` (`JOB_AUTOFACTORY_PRE_OPEN_SOFT_STOP`), `08:45 IST` (`NSE_OPEN-30m`), `MEMORYPRESSURE_CRITICAL` on `tf.compute.telemetry`, and `tf:lakehouse:disk:free_pct < 15.0` (resume hysteresis `>= 17.0%`). Mark `jobs.pause_requested = TRUE`, broadcast `{"cmd":"PAUSE_LANE"}` on Core NATS `tf.jobs.control.3` (`< 10 ms`), wait `30 s` for worker checkpoint flush into `PAUSED`, then escalate `SIGTERM` (`+30 s`) -> `SIGKILL` (`+40 s`) revoking `lease_token` and emitting C12 `P2` (escalating to `P0` if Lane 3 RSS persists at `08:50 IST`). Update Prometheus gauge `tf_workflow_lane3_active_during_market`.

##### Context
Exact escalation contract from `ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md` §3.3.2. Uses injectable clock and signal traits for fast deterministic unit tests.

##### Priority
`P0` (Protects live P-core CPU/RAM before `09:15 IST` NSE open).

##### Dependencies
- `tf-p1-f2-t5` (Checkpoint flush contract)
- `tf-p0-f5-d3` (NATS Core `tf.jobs.control.3`)

##### Predecessors
- `tf-p1-f2-t5`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p app-jobs preempt::tests::grace_30s_then_sigkill_40s`

##### Activity Log
- `2026-12-27`: Task authored with exact `30 s -> 40 s` escalation timeline.

##### Decisions
- Abstracted OS signal dispatch behind a `SignalSender` trait so tests verify the exact `0/30/40 s` timeline without sleeping 40 real seconds.

---

---

### Feature `tf-p1-f3` — Build C12 Notification Engine (`m0010`)

#### `tf-p1-f3` — Build C12 Notification Engine

- **Bead ID:** `tf-p1-f3`
- **Parent:** `tf-p1`
- **Type:** `feature`
- **Estimated Effort:** `~30 min` (`6` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C12 (`crates/app-notify`, `crates/app-migrations`, `services/event-worker`, `services/api-gateway`)

##### Objective
Create C12 `m0010` alert tables (5 tables), implement the 8-class `SecretScrubber` -> `RedactedText` type, build the `< 2 s` P0 in-memory direct-fire failover cascade (`Telegram -> PWA -> ntfy -> Email`), expose Alertmanager v4 `/internal/alerts/alertmanager`, implement authenticated 2-way Telegram webhooks (`300 s` nonce + numeric allowlist + zero-TOTP `/kill`), and prove failover + redaction via automated tests.

##### Description
Extends `rust-app-scaffold v1.2.3`'s `crates/app-notify` in-place so zero unredacted secrets can ever reach PostgreSQL or external channels (`ARCH-10`), `P0` alerts bypass job queues to land in `< 2 s` (`< 5 s` failover), and `/kill` from Telegram cellular data reaches `127.0.0.1:9199/oob-kill/trip` frictionlessly without TOTP.

##### Context
Grounded in [`C12_notification_alerting_engine.md`](../../spec/components/C12_notification_alerting_engine.md) and [`API_DESIGN_AND_CONTRACTS.md`](../../spec/pillars/API_DESIGN_AND_CONTRACTS.md).

##### Priority
`P0` (Required for live auth handoff alerts, DQ/disk alerts, and emergency `/kill`).

##### Dependencies
- `tf-p0-f2-t8` (`crates/app-notify` baseline ready)
- `tf-p1-f2-t1` (`m0010` migration file created)
- `tf-p0-f5-d2` (Valkey 8.1 `tf:notify:nonce:*` ready)
- `tf-p0-f5-d3` (NATS 2.15 `TF_JOBS_ALERTS` stream ready)

##### Predecessors
- `tf-p1-f2-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p app-notify -- --nocapture && make check-migrations`

##### Activity Log
- `2026-12-27`: Feature bead authored with 6 atomic leaves `tf-p1-f3-t1..t6`.

##### Decisions
- Kept `RedactedText` inner `String` private so `ARCH-10` guarantees only `SecretScrubber::scrub()` constructs persisted/dispatched text.

---

#### `tf-p1-f3-t1` — Author C12 `m0010` Alert Tables

- **Bead ID:** `tf-p1-f3-t1`
- **Parent:** `tf-p1-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C12 (`crates/app-migrations/src/m0010_tf_workflow_jobs_and_alerts.rs`)

##### Objective
Append the 5 C12 PostgreSQL 17 tables (`notifications`, `notification_deliveries`, `notification_routes`, `notification_nonces`, `notification_digest_buffer`) and supporting partial indexes inside `m0010_tf_workflow_jobs_and_alerts.rs`.

##### Description
Add `notifications` (`severity CHECK IN ('P0','P1','P2','P3')`, `dedup_key`, `acked_at`), `notification_deliveries` (`channel`, `attempt`, `status`, `latency_ms`), `notification_routes`, `notification_nonces` (`nonce_id PK`, `expires_at`, `consumed_at`), and `notification_digest_buffer` (`digest_slot`, `payload_json`). Create partial indexes `idx_notifications_active_p0` and `idx_notif_nonces_expiry`. Update `down()` to drop these 5 tables in FK-safe order before the 4 C11 tables.

##### Context
Matches `C12_notification_alerting_engine.md` L318–L380 and `DATABASE_AND_SCHEMA_DESIGN.md` §2.2 (`9` total tables in `m0010`).

##### Priority
`P0` (Blocks C12 persistence, P0 retries, and Telegram replay protection).

##### Dependencies
- `tf-p1-f2-t1` (C11 half of `m0010` created)

##### Predecessors
- `tf-p1-f2-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `make check-migrations && psql "$DATABASE_URL" -Atc "SELECT count(*) FROM information_schema.tables WHERE table_schema='public' AND table_name LIKE 'notification%'" | grep -qx 5`

##### Activity Log
- `2026-12-27`: Task authored with exact 5-table C12 schema.

##### Decisions
- Kept zero raw secret columns across all 5 tables; channel credentials stay exclusively in OpenBao `secret/truefill/alert/channels/*`.

---

#### `tf-p1-f3-t2` — Build Eight-Class `SecretScrubber` Newtype

- **Bead ID:** `tf-p1-f3-t2`
- **Parent:** `tf-p1-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C12 (`crates/app-notify/src/scrubber.rs`)

##### Objective
Implement `SecretScrubber` compiling all 8 regex classes (`SCRUB-01`..`SCRUB-08`) into the opaque `RedactedText(String)` newtype with the `PRE-C12-04` 12-canary startup self-test.

##### Description
Compile static `LazyLock<Regex>` matchers for all 8 C12 secret classes: `SCRUB-01` Bearer/JWT (`[REDACTED:JWT]`), `SCRUB-02` OpenBao tokens (`[REDACTED:OPENBAO_TOKEN]`), `SCRUB-03` Telegram bot tokens (`[REDACTED:TG_BOT_TOKEN]`), `SCRUB-04` broker API keys/secrets/access tokens (`[REDACTED:SECRET]`), `SCRUB-05` TOTP Base32 seeds (`[REDACTED:TOTP_SEED]`), `SCRUB-06` MPIN/PIN/passwords (`[REDACTED:CRED]`), `SCRUB-07` Ed25519/PEM private keys (`[REDACTED:PRIVATE_KEY]`), and `SCRUB-08` Indian PAN masking (`[REDACTED:PAN]`). Export `self_test_canaries() -> Result<(), ScrubberError>` running 12 canary strings and returning `EX_SOFTWARE` on any leak. Require `RedactedText` on all `Notification` persistence and channel-dispatch traits.

##### Context
Exact patterns defined verbatim in `C12_notification_alerting_engine.md` L240–L247 and enforced by `ARCH-10`.

##### Priority
`P0` (Security invariant: `0` secrets ever logged, stored, or sent).

##### Dependencies
- `tf-p1-f3-t1` (C12 notification schema ready)

##### Predecessors
- `tf-p1-f3-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p app-notify scrubber::tests::all_twelve_canaries_redacted`

##### Activity Log
- `2026-12-27`: Task authored with exact `SCRUB-01..08` regex rules.

##### Decisions
- Redacted JSON metadata recursively by value and key name so nested broker payloads cannot evade scrubbing.

---

#### `tf-p1-f3-t3` — Implement P0 Direct-Fire Failover Cascade

- **Bead ID:** `tf-p1-f3-t3`
- **Parent:** `tf-p1-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C12 (`crates/app-notify/src/dispatcher.rs`, `crates/app-notify/src/channels/`)

##### Objective
Implement the in-memory `< 2 s` `P0` direct-fire dispatcher executing the ordered failover cascade `Telegram -> PWA -> ntfy -> Email` with `120 s` unacked repeat escalation bypassing quiet hours.

##### Description
On `Severity::P0`, bypass the PostgreSQL job queue and `notification_digest_buffer`: invoke the primary channel adapter (`Telegram`) directly with a `3_000 ms` primary HTTP timeout (`alert.channel.primary_timeout_ms = 3000`), immediately falling through `Telegram -> PwaPush -> Ntfy -> Email` (`5_000 ms` backup timeout `alert.channel.backup_timeout_ms = 5000`) until delivery returns `2xx` (`< 5 s` total failover ceiling). Record each attempt in `notification_deliveries` asynchronously while keeping `tf.alerts.ack` zero-conflation bypass active. Schedule repeat dispatch every `120 s` until `acked_at` is set, ignoring C10 quiet hours (`22:00–07:30 IST`). Buffer `P3` digests and coalesce `P1`/`P2` bursts via Valkey `tf:notify:coalesce:*`.

##### Context
Satisfies EG-P1-5 (`< 2 s` direct-fire, `< 5 s` failover) and `ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md` §5.3.

##### Priority
`P0` (Critical operator alerting path for auth failure, SPAN stale, and kill events).

##### Dependencies
- `tf-p1-f3-t2` (`RedactedText` required on channel senders)
- `tf-p0-f5-d3` (NATS `tf.alerts.emit.p0` and `tf.alerts.ack`)

##### Predecessors
- `tf-p1-f3-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p app-notify dispatcher::tests::p0_failover_under_5s`

##### Activity Log
- `2026-12-27`: Task authored with exact 4-channel P0 cascade order.

##### Decisions
- Matched C12 `alert.channel.primary_timeout_ms = 3000` and `backup_timeout_ms = 5000` so failover completes within the `< 5 s` SLA on primary timeout or HTTP `5xx`.

---

#### `tf-p1-f3-t4` — Wire Alertmanager v4 Receiver Endpoint

- **Bead ID:** `tf-p1-f3-t4`
- **Parent:** `tf-p1-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C12 (`services/api-gateway/src/routes/alerts_internal.rs`)

##### Objective
Expose internal-only `POST /internal/alerts/alertmanager` accepting Prometheus Alertmanager v4 JSON webhooks, mapping severity labels (`critical -> P0`, `warning -> P1`, `info -> P3`), deduplicating by `fingerprint`, and forwarding scrubbed alerts into C12.

##### Description
Validate internal bearer token via `subtle::ConstantTimeEq` and restrict route strictly to Docker/loopback listener (blocked at Caddy ingress). Deserialize Alertmanager v4 `alerts[]` (`status`, `labels`, `annotations`, `fingerprint`, `startsAt`). Scrub every label/annotation value via `SecretScrubber` into `RedactedText`, deduplicate via `dedup_key = "am:" + fingerprint + ":" + status`, and invoke the C12 dispatcher (`P0` uses direct-fire path). Return `202 Accepted` with accepted count and ignored duplicate count.

##### Context
Matches `FR-C12-08` and `API_DESIGN_AND_CONTRACTS.md` §2.2 internal namespace rules.

##### Priority
`P1` (Bridges infra alerts such as `tf_nats_stream_bytes_ratio > 0.85` and `tf_lakehouse_nvme_free_pct < 15.0` into C12).

##### Dependencies
- `tf-p1-f3-t2` (`SecretScrubber` -> `RedactedText`)
- `tf-p1-f3-t3` (C12 dispatcher)

##### Predecessors
- `tf-p1-f3-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p tf-api-gateway alerts_internal::tests::alertmanager_v4_dedup_and_map`

##### Activity Log
- `2026-12-27`: Task authored matching Alertmanager v4 contract.

##### Decisions
- Mapped `resolved` status notifications to `P3` digest updates so recovery noise never triggers a second phone siren.

---

#### `tf-p1-f3-t5` — Build Two-Way Telegram Webhook Handler

- **Bead ID:** `tf-p1-f3-t5`
- **Parent:** `tf-p1-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C12 (`crates/app-notify/src/two_way.rs`, `services/api-gateway/src/routes/webhooks_telegram.rs`)

##### Objective
Implement `POST /webhooks/v1/telegram` (plus alias `/api/v1/webhooks/telegram`) enforcing constant-time secret header verification, numeric `i64` `chat_id`/`from_id` allowlist, single-use `300 s` HMAC nonces for `/approve`/`/reject`, and zero-TOTP `/kill <scope> <mode>` forwarding to `/oob-kill/trip`.

##### Description
Verify `X-Telegram-Bot-Api-Secret-Token` with `subtle::ConstantTimeEq` against OpenBao `secret/truefill/alert/channels/telegram`; silently return `200 OK` empty body + log `app-audit` + emit `ALERT_UNAUTHORIZED_TELEGRAM_CMD` (`P1`) on any mismatch or non-allowlisted `chat.id`/`from.id`. Implement commands `/status`, `/pnl`, `/positions`, `/regime`, `/approve <req_id> <totp>` (consumes `300 s` nonce in Valkey `tf:notify:nonce:{id}` + Postgres `notification_nonces` + RFC 6238 TOTP), `/reject <req_id> <reason>` (consumes `300 s` nonce), and `/kill <scope> <mode>` (zero TOTP, bypasses rate limiter, forwards straight to `http://127.0.0.1:9199/oob-kill/trip`).

##### Context
Matches `C12_notification_alerting_engine.md` L250–L264 and `FR-C12-07`.

##### Priority
`P0` (Mobile emergency brake path for solo operator).

##### Dependencies
- `tf-p1-f3-t1` (`notification_nonces` table)
- `tf-p1-f3-t2` (`SecretScrubber` for reply formatting)
- `tf-p0-f5-d2` (Valkey `tf:notify:nonce:*`)

##### Predecessors
- `tf-p1-f3-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p app-notify two_way::tests::nonce_replay_and_zero_totp_kill`

##### Activity Log
- `2026-12-27`: Task authored with exact silent-drop unauthorized behavior.

##### Decisions
- Returned empty `200 OK` on unauthorized webhook requests so Telegram does not retry attacker probes or confirm endpoint state.

---

#### `tf-p1-f3-t6` — Add C12 Failover, Redaction Tests

- **Bead ID:** `tf-p1-f3-t6`
- **Parent:** `tf-p1-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C12 (`crates/app-notify/tests/failover_and_redaction.rs`)

##### Objective
Add `wiremock 0.6.5`-backed integration tests proving `P0` failover delivers via backup channel in `< 5 s` when Telegram returns HTTP `500`, `P3` digests remain queued in `notification_digest_buffer` during quiet hours, and `0` secret tokens survive DB persistence or HTTP payloads across all 8 `SCRUB-01..08` classes.

##### Description
Spin up `wiremock` servers for Telegram, PWA Push, and `ntfy` alongside an in-process loopback SMTP test server (or `app-testkit` `lettre` test transport) and `app-testkit` PostgreSQL 17. Test scenario 1: Telegram returns `500` -> `PwaPush` returns `200` within `< 5 s` and both attempts log in `notification_deliveries`. Test scenario 2: Telegram + `PwaPush` fail/time out (`3_000 ms` primary timeout) -> `ntfy` succeeds within `< 5 s`. Test scenario 3: payload containing all 8 secret classes (JWT, `hvs.` token, bot token, `api_secret`, Base32 seed, MPIN, PEM key, PAN) asserts zero substring matches in both Postgres `notifications` rows and `wiremock` captured request bodies.

##### Context
Directly supplies Phase 1 exit gate evidence for EG-P1-4 (`0` secrets logged) and EG-P1-5 (`< 5 s` failover).

##### Priority
`P0` (Exit gate proof for Feature `tf-p1-f3`).

##### Dependencies
- `tf-p1-f3-t3` (P0 failover dispatcher)
- `tf-p1-f3-t4` (Alertmanager v4 receiver)
- `tf-p1-f3-t5` (2-way Telegram handler)

##### Predecessors
- `tf-p1-f3-t3`, `tf-p1-f3-t4`, `tf-p1-f3-t5`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p app-notify --test failover_and_redaction -- --nocapture`

##### Activity Log
- `2026-12-27`: Task authored with 3 deterministic `wiremock` scenarios.

##### Decisions
- Asserted raw DB column text and captured outbound HTTP request bodies rather than unit-testing `scrub()` in isolation.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P1_f1_c10_rules](P1_f1_c10_rules.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
