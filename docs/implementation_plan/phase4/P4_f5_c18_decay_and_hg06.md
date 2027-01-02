# TrueFill Implementation Plan — Phase 4 (`tf-p4-f5`): C18 Decay, Migration & `HG-06` Live Gate

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p4-f5` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P4_F5["tf-p4-f5\n(Atomic Leaf Beads)"]
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P4_F5 f0
```

---
### Feature `tf-p4-f5` — C18 CUSUM Decay, Retirement, Migration & `HG-06` Gate

#### `tf-p4-f5` — Build C18 Decay, Migration, HG-06 Gate

- **Bead ID:** `tf-p4-f5`
- **Parent:** `tf-p4`
- **Type:** `feature`
- **Estimated Effort:** `20 min` (4 atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** `C18` (`crates/tf-governance`, `services/event-worker`, `services/api-gateway`)

##### Objective
Deliver automated C18 live alpha-decay monitoring (`CUSUM` / Page-Hinkley triggering `PROBATION`/`DRAIN_ONLY`), `180`-day C14 anti-zombie retirement tagging, Zero-Overlap Broker Migration (`used(Old) + cap(New) <= C_global`), and operator gate `tf-p4-f5-d1` (`HG-06`).

##### Description
Expands the Phase 2 core C18 `ed25519-dalek 3.0.0` (mandatory `verify_strict`) certificate gate (`tf-p2-f6-t5`) into the complete Phase 4 asymmetric governance engine enforcing fast automatic brakes on decaying strategies while requiring human TOTP approval for every capital promotion.

##### Context
Grounded in [C18_lifecycle_broker_approval_gates.md](../../spec/components/C18_lifecycle_broker_approval_gates.md) §2.1 (`FR-C18-06..09`), §2.3, §6.2–6.4, and [SUB-C18/C19](../../spec/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p2-f6-t5` (C18 Phase 2 core), `tf-p4-f4-t6`, `tf-p3-f3-t6` (C14 zombie API); containment parent: `tf-p4`.

##### Predecessors
- None.

##### Impediments
- `tf-p4-f5-d1` (`HG-06`) requires manual operator Paper-to-Live sign-off via TOTP.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** Leaves `tf-p4-f5-t1..t3` and decision gate `tf-p4-f5-d1` (`HG-06`) cover CUSUM decay, `180 d` zombie tagging, and Zero-Overlap Broker Migration.
- [ ] **Safety & Lint Compliance:** `ARCH-01`, `ARCH-02`, and `cargo clippy -p tf-governance --all-targets -- -D warnings` pass cleanly.
- [ ] **No Reinvention:** Reuses C18 `CertCache`, C14 `stamp_retired_zombie`, and C19 scoped `FLATTEN_ALL` escalation.
- [ ] **Test & Contract Proof:** `1_000`-fill migration property test holds `used(Old) + cap(New) <= C_global` with `0` excess paise; CUSUM and zombie negative tests pass.
- [ ] **Clean Commit Readiness:** `git diff` scoped to `crates/tf-governance/` and governance service routes.
- [ ] **Single Machine Verifier:** `cargo test -p tf-governance --all-targets`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f5` from C18 Phase 4 scope.

##### Decisions
- None yet — append with `bd update tf-p4-f5 --append-notes "Decision: ..."`.

---

#### `tf-p4-f5-t1` — Implement C18 CUSUM decay monitor triggering DRAIN_ONLY

- **Bead ID:** `tf-p4-f5-t1`
- **Parent:** `tf-p4-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C18` (`crates/tf-governance`, `services/event-worker`)

##### Objective
Implement the CUSUM / Page-Hinkley live alpha-decay and EWMA slippage monitor in `crates/tf-governance/src/decay.rs` auto-transitioning cells to `PROBATION` (`50%` clamp) or `DRAIN_ONLY`.

##### Description
Compute `z_t = (mu_0 - r_t) / sigma_0`, `S_t = max(0, S_{t-1} + z_t - 0.50)` after `>= 15` live trades (`cusum_min_trades = 15`). Transition to `PROBATION` at `S_t >= 4.00` or EWMA (`alpha = 0.15`) slippage drift `> 25%`; transition to `DRAIN_ONLY` at `S_t >= 6.00`, EWMA slippage `> 60%`, or DD `>= 1.5×` backtest max DD, publishing `tf.certs.updated` + C12 `P0`/`P1`. Enforce `wind_down_deadline_secs = 3_600` escalating open legs to C19 scoped `FLATTEN_ALL`.

##### Context
Grounded in [C18](../../spec/components/C18_lifecycle_broker_approval_gates.md) §2.1 (`FR-C18-06`, `FR-C18-08`) and §2.3 config table.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p2-f6-t5`, `tf-p4-f4-t6`; containment parent: `tf-p4-f5`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `decay.rs` and `services/event-worker` watcher implement exact CUSUM, EWMA slippage, hedge-safe exit order (`Short Opt -> Fut/EQ -> Long Hedge`), and `3_600 s` escalation.
- [ ] **Safety & Lint Compliance:** `ARCH-01` and `ARCH-02` pass; `cargo clippy -p tf-governance --all-targets -- -D warnings` exits `0`.
- [ ] **No Reinvention:** Reuses C19 `POST http://127.0.0.1:9199/oob-kill/trip` contract without duplicating flatten logic.
- [ ] **Test & Contract Proof:** Tests verify `< 15`-trade suppression, `S_t = 4.00 -> PROBATION`, `S_t = 6.00 -> DRAIN_ONLY`, and `0` long hedges closed before short legs.
- [ ] **Clean Commit Readiness:** `git diff` limited to C18 decay and watcher modules.
- [ ] **Single Machine Verifier:** `cargo test -p tf-governance --test cusum_decay_and_drain`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f5-t1` from C18 `FR-C18-06`/`08`.

##### Decisions
- None yet — append with `bd update tf-p4-f5-t1 --append-notes "Decision: ..."`.

---

#### `tf-p4-f5-t2` — Wire 180-day C14 zombie tagging on retirement

- **Bead ID:** `tf-p4-f5-t2`
- **Parent:** `tf-p4-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C18` (`crates/tf-governance`, `services/api-gateway`)

##### Objective
Wire C18 `RETIRED` transitions to revoke certificates, seal `retirement_postmortems`, and stamp `180`-day `RETIRED_WITH_REASON` zombie tags into C14.

##### Description
On `POST /api/v1/governance/deployments/transition` (`target_stage = 'RETIRED'`), atomically insert `cert_revocations` + increment `tf:governance:rev_epoch` + publish `tf.certs.updated` (`< 100 ms`), write immutable `retirement_postmortems` row (`app-audit` linked), and call C14 `stamp_retired_zombie(canonical_ast_hash, governance_audit_id, reason_code)` writing `verdict = 'RETIRED_WITH_REASON'` and Valkey `tf:registry:zombie:{canonical_ast_hex}` (`cooldown_days = 180`).

##### Context
Grounded in [C18](../../spec/components/C18_lifecycle_broker_approval_gates.md) §2.1 (`FR-C18-09`) and §6.3.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f5-t1`, `tf-p3-f3-t6`; containment parent: `tf-p4-f5`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** Retirement revokes cert, persists `retirement_postmortems` with `registry_cooldown_until_date = today + 180d`, and stamps C14 Postgres + Valkey zombie key.
- [ ] **Safety & Lint Compliance:** `cargo clippy -p tf-governance -p tf-api-gateway --all-targets -- -D warnings` exits `0`.
- [ ] **No Reinvention:** Calls existing C14 `stamp_retired_zombie` contract without duplicating registry SQL.
- [ ] **Test & Contract Proof:** Integration test proves C17 immediately skips the retired AST in `< 0.5 ms` with `0` CPU for `180` days and `rev_epoch` propagates `< 100 ms`.
- [ ] **Clean Commit Readiness:** `git diff` limited to retirement and C14 handoff code.
- [ ] **Single Machine Verifier:** `cargo test -p tf-governance --test retirement_zombie_180d`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f5-t2` from C18 `FR-C18-09`.

##### Decisions
- None yet — append with `bd update tf-p4-f5-t2 --append-notes "Decision: ..."`.

---

#### `tf-p4-f5-t3` — Implement Zero-Overlap Broker Migration headroom protocol

- **Bead ID:** `tf-p4-f5-t3`
- **Parent:** `tf-p4-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C18` (`crates/tf-governance`, `services/api-gateway`)

##### Objective
Implement Zero-Overlap Broker Migration in `crates/tf-governance/src/migration.rs` guaranteeing `used(Old) + cap(New) <= C_global` on every tick and fill.

##### Description
Wire `POST /api/v1/governance/migrations` (`X-TOTP-Code` + `X-Idempotency-Key`) transitioning `Broker Old` to `DRAIN_ONLY` while `Broker New` (holding an active `ed25519-dalek 3.0.0` `verify_strict`-validated cert with identical 4 artifact hashes) initializes at `dynamic_capital_cap_paise = 0` and unlocks headroom strictly equal to verified capital released by `Broker Old` exits via `tf.certs.updated` (`MIGRATION_HEADROOM`).

##### Context
Grounded in [C18](../../spec/components/C18_lifecycle_broker_approval_gates.md) §1.3, §2.1 (`FR-C18-07`), and §6.4.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f5-t2`; containment parent: `tf-p4-f5`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `migration.rs` and `POST /api/v1/governance/migrations` enforce matched artifact hashes, `cap(New) = 0` start, and incremental verified release.
- [ ] **Safety & Lint Compliance:** `ARCH-01`, `ARCH-02`, and `ARCH-06` pass cleanly.
- [ ] **No Reinvention:** Reuses C18 `CertCache` dynamic cap update path and C16 `C_global` ceiling.
- [ ] **Test & Contract Proof:** `1_000`-fill `proptest` across interleaved partial fills/rejects proves `0` excess paise above `C_global` at every step.
- [ ] **Clean Commit Readiness:** `git diff` limited to migration module and gateway route.
- [ ] **Single Machine Verifier:** `cargo test -p tf-governance --test zero_overlap_migration_proptest`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f5-t3` from C18 `FR-C18-07`.

##### Decisions
- None yet — append with `bd update tf-p4-f5-t3 --append-notes "Decision: ..."`.

---

#### `tf-p4-f5-d1` — Approve HG-06 paper-to-live promotion candidate

- **Bead ID:** `tf-p4-f5-d1`
- **Parent:** `tf-p4-f5`
- **Type:** `decision`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C18` / Solo Operator (`HG-06`)

##### Objective
Record explicit operator TOTP decision on the first autonomous C17-compiled `PAPER_SHADOW -> MICRO_LIVE` Promotion Dossier (`HG-06`).

##### Description
Human-in-the-loop governance gate: operator reviews the first `OPEN` C18 Promotion Dossier in View 9 (verifying `>= 10` shadow days, `>= 30` shadow trades, `DSR >= 0.95`, `PBO <= 0.10`, `slippage_drift <= 25%`, `corr <= 0.65`, `broker_cash_headroom >= 20%`, 4 `blake3 1.8.9` hashes, and 283-byte canonical `TRUEFILL-CERT-V1` payload) and approves (or rejects with reason code) via `POST /api/v1/governance/dossiers/{dossier_id}/approve` with RFC 6238 `X-TOTP-Code`.

##### Context
Human gate `HG-06` enforcing TrueFill's asymmetric governance doctrine (*human gas pedal, automatic brake*) documented in [C17](../../spec/components/C17_autonomous_alpha_loop.md) §2.1 Stage 7 and [C18](../../spec/components/C18_lifecycle_broker_approval_gates.md) §2.1 (`FR-C18-03`, `FR-C18-04`).

##### Priority
`P0`

##### Dependencies
- Hard blockers: `tf-p4-f4-t6`, `tf-p4-f5-t3`; containment parent: `tf-p4-f5`.

##### Predecessors
- None.

##### Impediments
- Blocked on explicit human operator review and RFC 6238 TOTP entry; never auto-approved.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** Dossier decision (`APPROVED` with minted OpenBao Ed25519 cert verified via `ed25519-dalek 3.0.0` `verify_strict` or `REJECTED` with structured C14 reason code) persisted in `promotion_dossiers`.
- [ ] **Safety & Lint Compliance:** `tf-cli certs verify --check-openbao` passes (`exit 0`) with zero invalid or unpinned signatures if approved.
- [ ] **No Reinvention:** Uses standard C18 approval endpoint and OpenBao `transit/keys/truefill-cert-signer`.
- [ ] **Test & Contract Proof:** Audit row written to `app-audit`; `tf.certs.updated` broadcast verified.
- [ ] **Clean Commit Readiness:** Decision recorded via `bd update tf-p4-f5-d1 --append-notes "Decision: ..."`.
- [ ] **Single Machine Verifier:** `tf-cli certs verify --check-openbao`

##### Activity Log
- `2026-12-27`: Created human gate `tf-p4-f5-d1` (`HG-06`).

##### Decisions
- None yet — append with `bd update tf-p4-f5-d1 --append-notes "Decision: ..."`.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P4_f1_f2_c05_strategy_ml](P4_f1_f2_c05_strategy_ml.md) | [P4_f3_f4_c06_regime_c17_autofactory](P4_f3_f4_c06_regime_c17_autofactory.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
