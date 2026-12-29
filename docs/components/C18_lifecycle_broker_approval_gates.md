# C18 — Strategy Lifecycle, Approval Gates & Broker Deployment Governance

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C18` |
| **Build Phase** | Phase 2 (Core Ed25519 certs + C09 verification), expanded in Phase 4 (CUSUM decay, migration & retirement automation) |
| **Primary Crates** | `crates/tf-governance` |
| **Helper Modules** | `tf_governance::{lifecycle, cert, cert_cache, dossier, decay, migration}` (canonical registry aliases: `tf_governance::{lifecycle, cert, cusum, dossier}`) |
| **Service Binary** | Embedded in `tf-trading-engine`, `tf-api-gateway`, and `tf-event-worker`; offline audit via `tf-cli` (`truefill certs verify`) |
| **Docker / `launchd` Topology** | Docker: `truefill-api-gateway`, `truefill-event-worker` (backed by `truefill-db`, `truefill-redis-safety` / `truefill-redis`, `truefill-nats`, `truefill-openbao`); macOS `launchd`: `com.truefill.trading-engine` (P-Core) |
| **SeaORM Migration ID(s)** | [`m0018_tf_c18_governance_and_c17_autofactory.rs`](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`strategy_broker_deployments`, `promotion_dossiers`, `promotion_certificates`, `cert_revocations`, `retirement_postmortems` in `crates/app-migrations/src/`) |
| **Lint Policy** | `#![forbid(unsafe_code)]` via `[lints] workspace = true` (`unwrap_used`, `expect_used`, `panic`, `await_holding_lock`, `exit`, `dbg_macro` = `"deny"`; `arch-tests` `ARCH-01`, `ARCH-02`, `ARCH-04`, `ARCH-08`, `ARCH-12`) |
| **Profitability Pillar** | Primary **(C) Capital Survival & Tail Protection** \| Secondary **(A) Alpha Generation** ([Pillar 1: Solo Profitability Mission](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Deep Recursive Sub-Spec** | [SUB-C18-C19 — Governance Cryptography, Shared-Memory Latch & Flatten Protocol](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) |
| **Implementation Plan** | [P2 — C09 Kernel, C18 Certs & C19 Kill (`tf-p2-f6`)](../implementation_plan/phase2/P2_f5_f6_c19_kill_and_c18_certs.md) \| [P4 — C05 ML, C06 Regime & C17 AutoFactory (`tf-p4-f5`)](../implementation_plan/phase4/P4_f5_c18_decay_and_hg06.md) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Primary Services** | `< 200 ns` verification table inside `services/trading-engine` ([C09](C09_unified_deterministic_kernel.md)); dossier compilation, OpenBao signing & lifecycle FSM in `services/api-gateway` & `services/event-worker` |
| **Scaffold Reuse** | `OpenBao` (Transit Ed25519 signing), `app-auth` (TOTP confirmation — shown in UI as **"6-Digit Phone Code (Authenticator App)"**, offline 30s rolling code, never SMS OTP), `app-audit`, `PostgreSQL 17`, `Valkey 8`, `NATS JetStream` |
| **Upstream Deps** | [C01 Brokers](C01_broker_gateway_market_data.md), [C03 RMS](C03_indian_rms_span_charges.md), [C08 Ledger](C08_decision_ledger_post_exit_rl.md), [C10 Market Rules](C10_bitemporal_market_rules_ledger.md), [C14 Registry](C14_permutation_search_registry.md), [C16 Constraints](C16_user_constraints_policy_engine.md), [C17 AutoFactory](C17_autonomous_alpha_loop.md) |
| **Downstream Users** | [C02 OMS](C02_oms_l5_simulator.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C12 Alerts](C12_notification_alerting_engine.md), [C14 Registry](C14_permutation_search_registry.md), [C19 Kill Switch](C19_failsafe_kill_switch.md), [C20 Chaos](C20_chaos_verification_harness.md), [UI](UI_operator_command_center.md) |

---

## 1. PRD

### 1.1 Plain-English Problem Statement
Moving an unverified or silently modified trading strategy straight into full live capital — or allowing a decaying live strategy to keep bleeding on an unstable broker — is one of the fastest ways to suffer irreversible capital loss. Simple database flags (`is_live = true`) fail under software bugs, hot-fixed parameters, swapped ML weights, or accidental direct edits.

**C18 is TrueFill's sovereign human-in-the-loop governance engine.** It tracks every **`(Strategy x Broker Account)`** cell independently across a strict **9-state lifecycle** (`PAPER_SHADOW`, `PENDING_GATE`, `MICRO_LIVE`, `SCALED_LIVE`, `FULL_LIVE`, `PROBATION`, `DRAIN_ONLY`, `DEMOTED_TO_SHADOW`, `RETIRED`), enforces machine-verified **Promotion Dossiers**, mints **OpenBao Ed25519 hash-pinned [Promotion Certificates](../GLOSSARY.md)** physically checked in `< 200 ns` inside [C09 Kernel](C09_unified_deterministic_kernel.md), detects live alpha decay via **CUSUM / Page-Hinkley statistics**, orchestrates **zero-overlap broker migrations**, and seals retired strategies permanently inside [C14](C14_permutation_search_registry.md) so dead ideas never return as zombies.

Its governing rule is **asymmetric authority — governance-only human approvals**: *every operator approval is strictly governance-only (Paper→Live strategy promotion, risk-policy tighten/update, pause/wind-down/retire, broker allocation) — **NEVER manual custom trade placement (`ARCH-14`)**. Upward capital steps require explicit human + TOTP signature via modal **`03.4`: `Approve Strategy Promotion (Paper → Live)` / button `Verify & Activate Strategy`**, while hard decay, drawdown, or tamper triggers instant automatic clamp or drain.*

### 1.2 Personas & User Stories
- **Capital Owner:** *"Before any strategy risks real rupees, I want one machine-verified Promotion Dossier proving shadow parity, [DSR](../GLOSSARY.md)/[PBO](../GLOSSARY.md) honesty against true global trial count `N`, and free cash/SPAN headroom on that exact broker — and I want to approve each ramp step (`Micro -> Scaled -> Full`) with my TOTP code."*
- **Multi-Broker Operator:** *"I want to run Strategy X at `60%` on Zerodha and `40%` on Dhan, drain Dhan cleanly if slippage widens, or migrate capital from Dhan to Fyers with a mathematical guarantee that combined exposure never double-sizes during the transition."*
- **Security-Conscious Engineer:** *"Even if someone tampers directly with PostgreSQL or swaps one parameter in a strategy's AST or ML model, C09 must physically refuse every live order with a P0 alert because the Ed25519 signature over exact artifact hashes no longer matches."*

### 1.3 Success KPIs & Measurable Outcomes
| KPI | Measurement Method | Target |
|---|---|---|
| C09 live order certificate verification latency | Criterion benchmark on in-memory verified cert cache | `< 200 ns` p99 (`0` heap allocs) |
| Unauthorized / tampered / hash-drifted live orders | C20 Drill 07 + property tests | `0` orders dispatched |
| Certificate revocation propagation | Wall-clock delta from revoke API to C09 active block | `< 100 ms` p99 |
| Zero-overlap migration peak exposure violation | Integration & property tests across partial fills | `0` excess paise above C16 global cap |
| Hedge-safe wind-down orphan short legs | `DRAIN_ONLY` options basket simulation | `0` long hedges closed before short legs |
| Anti-zombie re-proposal rate | C14/C17 negative tests post-retirement | `0` un-overridden zombie resurfacings |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
C18 operationalizes TrueFill's [Pillar 1](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) **asymmetric governance doctrine** (*human gas pedal, automatic brake*) to keep Risk-of-Ruin `< 0.1%` and solo weekend review strictly under `<= 60 min/week`:
1. **Blocking Overfit & Unproven Strategies (`-₹1,00,000` to `-₹2,50,000` Cost Avoidance):** No autonomous research loop ([C17](C17_autonomous_alpha_loop.md)) or ML model ([C05](C05_strategy_ml_runtime_management.md)) can promote itself to real capital (`REVOKE ALL` SQL wall + OpenBao Transit ACL). Every Gate 1/2/3 ramp requires machine-verified proof of honest multiple-testing (`DSR >= 0.95` over C14 monotonic `global_n`, `PBO <= 0.10`), live shadow parity (`>= 10` days & `>= 30` trades, slippage `<= 25%`), portfolio diversification (`corr <= 0.65`), and live broker free cash (`>= 20%`) before an operator can sign a 283-byte Ed25519 `TRUEFILL-CERT-V1` certificate with RFC 6238 TOTP.
2. **Fast Automatic Decay Brakes Protecting Compounding:** When live alpha degrades or crowding widens slippage, CUSUM / Page-Hinkley (`S_t >= 4.00 -> PROBATION` `50%` cap; `S_t >= 6.00 -> DRAIN_ONLY`) and EWMA slippage drift (`> 25%` / `> 60%`) clamp or wind down losing sleeves automatically — freeing capital for healthier regimes without emotional attachment. Permanent `180`-day `RETIRED_WITH_REASON` C14 zombie tags prevent recycled losses.
3. **Multi-Broker Cost Optimization Without Double-Sizing (`<= 60 min/week`):** Per-`(Strategy x 3 Segment-Locked Brokers)` certification lets the solo operator route each strategy strictly to its segment-locked Indian broker — `Dhan(1)` (NSE/BSE F&O: NFO/BFO), `Zerodha(2)` (NSE/BSE Cash EQ), and `Fyers(3)` (MCX Commodities: COM) — and migrate cleanly via Zero-Overlap Migration (`used(Old) + cap(New) <= C_global`), turning focused multi-broker execution into a net-of-cost compounding advantage with zero manual reconciliation drudgery.

---

## 2. Requirements & Scope

### 2.1 Detailed Functional Requirements (`FR-C18-*`)
- **`FR-C18-01` — Per-`(Strategy x 3 Segment-Locked Brokers)` Deployment Matrix:** Maintain an independent lifecycle cell for every `(strategy_id, broker_account_id)` pair across the `3` segment-locked brokers (`Dhan = 1` NFO/BFO, `Zerodha = 2` NSE/BSE Cash EQ, `Fyers = 3` MCX COM), storing current state, embedded **`StrategyCapitalSpec`**, max lots, active `PromotionCert` ID, CUSUM decay statistics, and allocation share. If live broker capital (`LiveBrokerAccountState`) drops below `min_required_broker_capital_paise`, auto-pause new entries cleanly (`SKIPPED: INSUFFICIENT_LIVE_CAPITAL`).
- **`FR-C18-02` — 9-State Asymmetric Lifecycle FSM:** Enforce the exact 9 states (`PAPER_SHADOW`, `PENDING_GATE`, `MICRO_LIVE`, `SCALED_LIVE`, `FULL_LIVE`, `PROBATION`, `DRAIN_ONLY`, `DEMOTED_TO_SHADOW`, `RETIRED`) with strict guard preconditions detailed in Section 7.4. Any upward step (`PAPER_SHADOW -> MICRO_LIVE`, `MICRO_LIVE -> SCALED_LIVE`, `SCALED_LIVE -> FULL_LIVE`, `PROBATION -> SCALED_LIVE`, or capital/lot increase) enters `PENDING_GATE` and requires explicit `Human + TOTP` approval.
- **`FR-C18-03` — Machine-Verified Promotion Dossier (Hard Prerequisite Gate):** Refuse to open `PENDING_GATE` (cannot even present an Approve button in [UI](UI_operator_command_center.md)) until EVERY machine-checkable prerequisite passes:
  1. **Shadow/Stage Parity Proof (C02/C08):**
     - Gate 1 (`PAPER_SHADOW -> MICRO_LIVE`): `shadow_days >= 10` trading days, `shadow_trades >= 30`, `slippage_drift_pct <= 25%` vs TrueFill L5 model, `|shadow_win_rate - backtest_win_rate| <= 8.00 pp`.
     - Gate 2 (`MICRO_LIVE -> SCALED_LIVE`): `micro_live_days >= 10`, `micro_live_trades >= 20`, `live_slippage_drift_pct <= 25%`, broker order reject rate `<= 2.00%`, broker p99 RTT `<= 250 ms`, `0` unresolved C01 recon breaks.
     - Gate 3 (`SCALED_LIVE -> FULL_LIVE`): `scaled_live_days >= 15`, `scaled_live_trades >= 30`, live expectancy positive (`> 0`), zero `PROBATION` trips during window.
  2. **Honest Multiple-Testing & Stress Proof (C04/C14):** `DSR >= 0.95` (computed using true global trial count `N` from [C14](C14_permutation_search_registry.md)), `PBO <= 0.10`, Black-76 tail stress pass (`-5%` spot / `+40%` IV shock within C16 max drawdown), and C04 causal prefix-truncation certificate valid.
  3. **Broker-Specific & Portfolio Fitness (C01/C03/C06/C16):** Target broker supports every required segment and order type; C03 `DossierFitnessReport` (`POST /api/v1/rms/what-if/margin`) verifies live `broker_cash_headroom_pct >= 20%` (`min_broker_cash_headroom_pct = 20%`) *after* adding incremental SPAN + Exposure margin, passing the SEBI 50:50 cash-collateral check, and bounding `7×3` Spot×IV Black-76 stress worst-case loss; daily return correlation against live deployed book `<= 0.65` (`max_portfolio_corr = 0.65`); full [C16](C16_user_constraints_policy_engine.md) `Strictest-Wins` compliance.
  4. **Exact Artifact Hash Pinning:** Captures the 4 runtime-verified 32-byte BLAKE3 hashes (`strategy_ir_hash`, `ml_model_hash`, `position_mgmt_hash`, `kernel_version`) pinned inside the 283-byte `PromotionCert`, PLUS immutable research provenance hashes `dataset_snapshot_hash` (C13/C14) and `rules_snapshot_hash` (C10) persisted in `promotion_dossiers.artifact_hashes_json` (while live C10 structural shifts route through `EC-C18-15`).
  5. **RL Challenger Promotion & Instant Rollback (`ADR-C05-04`, `m0023`):** Any C05 Offline RL (`CQL`/`IQL`) or contextual-bandit (`LinUCB`/Thompson) challenger MUST pass **`20` trading days of Paper Shadow probation** (`rl_min_shadow_days = 20`), **DR-OPE 95% bootstrap LCB `> champion_dr_mean`** (`rl_ope_evaluations`), **5-regime anti-catastrophic-forgetting check** (max `-5%` drop on any single C06 regime bucket), and **`ECE <= 0.04` / non-degraded Brier** before the human TOTP Approve button unlocks. Post-promotion, one-click **`POST /api/v1/rl/rollback/{policy_id}`** immediately reverts to the prior Champion or base C04 rules (`< 100 ms`, emitting `C05_RL_POLICY_ROLLBACK` `P1` via C12, no TOTP required for downward safety brake).
- **`FR-C18-04` — Hash-Pinned OpenBao Ed25519 Promotion Certificates:** Upon valid `app-auth` TOTP approval, C18 serializes the exact **283-byte canonical big-endian payload** (domain separator `b"TRUEFILL-CERT-V1"`), sends it to OpenBao Transit (`transit/keys/truefill-cert-signer`), stores the resulting 64-byte Ed25519 signature, and broadcasts `tf.certs.updated`. Inside C09 (`Kernel::new()` requires `CertCache`), Stage 10a verifies signature once on load/update against the pinned OpenBao public key and checks `(strategy_id, broker_account_id, stage, strategy_ir_hash, ml_model_hash, position_mgmt_hash, kernel_version, max_capital_paise, max_lots, expires_at_ns, !revoked)` in `< 200 ns` before every `OrderIntent::Opening` / `OrderIntent::ScaleIn` order (`OrderIntent::RiskReducing` and `OrderIntent::EmergencyFlatten` remain permitted to close open risk). Any tamper or hash mismatch fires a **P0 [C12](C12_notification_alerting_engine.md) alert** and hard-blocks execution.
- **`FR-C18-05` — Automatic Change-Control Invalidation:** Modifying ANY byte of `StrategyIr`, ML weights (`C05`), position management config (`C07`), or upgrading `kernel_version` changes its BLAKE3 hash; C09 immediately refuses new opening orders under the old certificate while keeping `RiskReducing` exits operational until a fresh gate is signed.
- **`FR-C18-06` — Statistical Alpha Decay & Slippage Crowding Detector (CUSUM / Page-Hinkley):** Continuously monitors live closed-trade net returns `r_t` against dossier baseline mean `mu_0` and std dev `sigma_0`:
  $$z_t = \frac{\mu_0 - r_t}{\sigma_0}, \qquad S_0 = 0, \qquad S_t = \max\!\left(0,\; S_{t-1} + z_t - k\right)$$
  After `live_trades >= min_trades_for_cusum` (default `15`), with reference slack `k = 0.50`:
  - **Soft Decay (`S_t >= h_soft`, default `4.00`)** OR rolling EWMA (`alpha = 0.15`) slippage drift `> 25%` over `>= 15` fills OR C10 non-breaking fee/lot update -> **Auto-transition to `PROBATION`** (clamps live capital/lots to `50%`, fires C12 P1 + opens Retirement Review Dossier).
  - **Hard Decay (`S_t >= h_hard`, default `6.00`)** OR EWMA slippage drift `> 60%` OR C16 drawdown breach (`>= 1.5x` backtest max DD) OR C10 structural invalidation (expiry delisted, strategy segment banned) -> **Auto-transition to `DRAIN_ONLY`** immediately + fires C12 P0/P1.
- **`FR-C18-07` — Zero-Overlap Broker Migration & Pre-Approved Failover:**
  - Migrate `(Strategy X, Broker Old -> Broker New)` under C16's global cap `C_global`: `Broker Old` enters `DRAIN_ONLY` while `Broker New` (holding a freshly approved cert starting at `dynamic_cap = 0`) unlocks headroom strictly equal to capital already released by verified `Broker Old` exits so `used(Old) + allowed(New) <= C_global` at every tick.
  - Standby failover only activates if the standby broker *already* holds an active, unrevoked, non-expired `PromotionCert` matching identical artifact hashes.
- **`FR-C18-08` — Hedge-Safe `DRAIN_ONLY` Wind-Down & Escalation:** Blocks all `OrderIntent::Opening` / `OrderIntent::ScaleIn` orders while permitting `OrderIntent::RiskReducing` exits ordered strictly `Short Options -> Futures/EQ -> Long Protective Hedges` (or atomic spread close). Enforces `wind_down_deadline_secs` (default `3_600 s` of active market time): emits C12 P1 warning at `75%` elapsed; if open legs remain at `100%` (`3_600 s`), escalates to C12 P0 and invokes scoped [C19 Kill Switch](C19_failsafe_kill_switch.md) `FLATTEN_ALL` (`KillScope::Strategy { slot }`, `KillMode::FlattenAll`) via exact C19 API (`POST http://127.0.0.1:9199/oob-kill/trip` / `KillSwitch::trip(KillScope::Strategy { slot }, KillMode::FlattenAll, "C18_DRAIN_DEADLINE_EXCEEDED")`).
- **`FR-C18-09` — Sealed Anti-Zombie Retirement & Rejection Feedback Loop:** Transitioning to `RETIRED` permanently revokes certificates, writes an immutable `RetirementPostmortem` into Postgres + `app-audit`, and invokes [C14](C14_permutation_search_registry.md) `stamp_retired_zombie(canonical_ast_hash, c18_audit_id, reason_code)`, which stamps Postgres `verdict = 'RETIRED_WITH_REASON'` (`FailReason::RetiredWithReason = 9`) and writes Valkey **`tf:c14:zombie:{canonical_ast_hex}`** (`cooldown_days = 180`, matching C14 verbatim) so [C17](C17_autonomous_alpha_loop.md) cannot re-propose the dead strategy. Rejecting a dossier similarly tags a structured rejection reason stored in C14/C17 to steer future search.

### 2.2 Non-Functional Requirements & SLAs (`NFR-C18-*`)
| Metric | Exact Target | Verification |
|---|---|---|
| C09 live order cert check latency | `< 200 ns` p99 | Criterion benchmark on pre-verified `CertCacheEntry` |
| Unauthorized / hash-mismatch live orders | `0` | Physically enforced in C09 router + C20 Drill 07 |
| Certificate revocation propagation | `< 100 ms` p99 | Postgres commit -> Valkey + NATS `tf.certs.updated` -> C09 swap |
| OpenBao signing call latency | `< 150 ms` p95 | Control-plane approval only (never on trading hot path) |
| Key custody isolation | Private Ed25519 key never leaves OpenBao | Transit engine signing only; public key pinned in `trading-engine` |
| Expiry advance warning | `T-7d` and `T-1d` C12 P1 alerts | Daily C11 Lane 2 cert-hygiene check |

### 2.3 Configuration Reference Table
| Config Key (`tf.c18.*`) | Type | Default | Unit | Valid `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `tf.c18.min_shadow_days` | `u16` | `10` | trading days | `[5..90]` | Gate 1 blocked if `shadow_days < value` |
| `tf.c18.min_shadow_trades` | `u32` | `30` | closed trades | `[10..1000]` | Gate 1 blocked if `shadow_trades < value` |
| `tf.c18.min_micro_live_days` | `u16` | `10` | trading days | `[5..90]` | Gate 2 blocked if `micro_days < value` |
| `tf.c18.min_micro_live_trades` | `u32` | `20` | closed trades | `[10..500]` | Gate 2 blocked if `micro_trades < value` |
| `tf.c18.min_scaled_live_days` | `u16` | `15` | trading days | `[5..120]` | Gate 3 blocked if `scaled_days < value` |
| `tf.c18.min_scaled_live_trades` | `u32` | `30` | closed trades | `[10..1000]` | Gate 3 blocked if `scaled_trades < value` |
| `tf.c18.slippage_drift_max_pct` | `u16` | `25` | percent (`%`) | `[5..100]` | Blocks promotion & triggers `PROBATION` if realized slippage `> (1 + value/100) * sim_slippage` |
| `tf.c18.slippage_hard_drain_pct` | `u16` | `60` | percent (`%`) | `[25..200]` | Auto-transitions to `DRAIN_ONLY` if rolling EWMA slippage exceeds limit over `>= 15` fills |
| `tf.c18.win_rate_drift_max_pp` | `u16` | `8` | percentage pts | `[1..25]` | Blocks promotion if `abs(shadow_wr_pct - backtest_wr_pct) > value` |
| `tf.c18.max_portfolio_corr` | `f64` | `0.65` | Pearson `r` | `[0.10..0.95]` | Blocks promotion if pairwise or book-level daily return correlation `> value` |
| `tf.c18.min_broker_cash_headroom_pct` | `u16` | `20` | percent (`%`) | `[5..80]` | Blocks promotion if post-margin free cash on target broker `< value%` |
| `tf.c18.dsr_min` | `f64` | `0.95` | probability | `[0.80..0.999]` | Blocks promotion if C14-adjusted DSR `< value` |
| `tf.c18.pbo_max` | `f64` | `0.10` | probability | `[0.01..0.30]` | Blocks promotion if CPCV PBO `> value` |
| `tf.c18.micro_live_capital_cap_pct` | `u16` | `10` | percent (`%`) | `[1..25]` | Default max capital ratio at `MICRO_LIVE` (or `1` lot minimum) |
| `tf.c18.scaled_live_capital_cap_pct` | `u16` | `50` | percent (`%`) | `[20..75]` | Default max capital ratio at `SCALED_LIVE` |
| `tf.c18.probation_capital_clamp_pct` | `u16` | `50` | percent (`%`) | `[10..75]` | Automatic capital/lot clamp applied immediately upon entering `PROBATION` |
| `tf.c18.cusum_k` | `f64` | `0.50` | std devs | `[0.20..1.50]` | Page-Hinkley / CUSUM reference slack subtracted per standardized residual |
| `tf.c18.cusum_h_soft` | `f64` | `4.00` | std devs | `[2.50..8.00]` | Auto-transitions live cell to `PROBATION` when `S_t >= value` |
| `tf.c18.cusum_h_hard` | `f64` | `6.00` | std devs | `[4.00..12.00]` | Auto-transitions live cell to `DRAIN_ONLY` when `S_t >= value` (must be `> cusum_h_soft`) |
| `tf.c18.cusum_min_trades` | `u32` | `15` | closed trades | `[10..100]` | Suppresses CUSUM alarms until live trade count `>= value` |
| `tf.c18.cert_default_ttl_days` | `u16` | `90` | calendar days | `[7..180]` | Default validity period (`expires_at_ns - issued_at_ns`); `T-7d`/`T-1d` alerts |
| `tf.c18.wind_down_deadline_secs` | `u32` | `3600` | market seconds | `[300..172800]` | Escalates open `DRAIN_ONLY` positions to C19 scoped `FLATTEN_ALL` at `100%` elapsed |
| `tf.c18.retirement_cooldown_days` | `u16` | `180` | calendar days | `[30..3650]` | Anti-zombie suppression window stamped into C14 on `RETIRED` |

---

## 3. Out of Scope

### 3.1 Explicit Component Boundary Matrix
| Excluded Responsibility | Reason Excluded from C18 | Owning Component |
|---|---|---|
| Strategy discovery, evolutionary search, CPCV/WFO/DSR/PBO calculation | Produces statistical inputs consumed by C18 Promotion Dossiers | [C04 Discovery](C04_automated_strategy_discovery.md) & [C17 AutoFactory](C17_autonomous_alpha_loop.md) |
| Personal account-wide loss ceilings, daily trade counts, cool-off timers, Anti-Tilt | Orthogonal personal risk rules intersected with C18 caps | [C16 User Constraints](C16_user_constraints_policy_engine.md) |
| Instant portfolio-wide emergency halt, dead-man's watchdog, `FLATTEN_ALL` execution | Emergency safety layer invoked if `DRAIN_ONLY` deadline expires | [C19 Fail-Safe Kill Switch](C19_failsafe_kill_switch.md) |
| Storing canonical AST fingerprints & global trial count `N` | Persistent search registry notified by C18 on retirement/rejection | [C14 Permutation Registry](C14_permutation_search_registry.md) |
| Computing SPAN margin, 50:50 collateral, broker RTT telemetry | Upstream data providers queried during Dossier compilation | [C01 Brokers](C01_broker_gateway_market_data.md) & [C03 RMS](C03_indian_rms_span_charges.md) |
| Rendering interactive Dossier comparison cards & TOTP modals | Presentation layer calling C18 OpenAPI endpoints | [UI Command Center](UI_operator_command_center.md) |

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Precondition | Verification Timing | Exact Check Mechanism | Fail-Closed Fallback if Violated |
|---|---|---|---|---|
| `PRE-C18-01` | OpenBao Transit Ed25519 public key is pinned into `trading-engine` startup config | Startup (`trading-engine`) | Load pinned public key bytes (plus valid rotated key versions `1..=current`) and verify format (`32` bytes Ed25519) | Refuse to start live routing; boot in C19 `KILLED_FAIL_CLOSED` + C12 P0 alert |
| `PRE-C18-02` | Every loaded `PromotionCert` verifies cryptographically before entering C09 hot-path table | Startup & every `tf.certs.updated` event | Re-serialize exact 283-byte canonical payload (`b"TRUEFILL-CERT-V1"`) and run `ed25519_dalek::VerifyingKey::verify_strict()` | Drop invalid cert immediately, never add to hot cache, block all openings for `(strategy, broker)`, fire **C12 P0 tamper alert** |
| `PRE-C18-03` | Revocation list is synchronized before routing any live order | Startup & runtime | Load `cert_revocations` from Postgres + verify epoch against Valkey `tf:c18:rev_epoch` | If Postgres AND Valkey disagree or are unreachable at boot, refuse live entries (fail-closed) |
| `PRE-C18-04` | OpenBao Transit signing endpoint is reachable during human approval | Control-plane approval (`POST /api/v1/governance/gates/{id}/approve`) | Call `POST /v1/transit/sign/truefill-cert-signer` after verifying `app-auth` TOTP | Reject approval with HTTP `503`; never mint unsigned or locally signed fallback certificates |
| `PRE-C18-05` | Artifact hashes passed by C09 match compiled runtime strategy/ML/position objects | Startup & on strategy/model load | Compute BLAKE3-256 directly over in-memory `StrategyIr`, compiled `forust-ml 0.8.1` `FlatTreeNode` binary / `candle-metal` safetensors model bytes (`crates/tf-ml`), `PositionMgmtConfig`, and compiled `KERNEL_VERSION_HASH` | Any hash mismatch prevents `Opening`/`ScaleIn` orders and triggers `CHANGE_CONTROL_INVALIDATED` alert |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All 9 lifecycle states, complete transition guards, Promotion Dossier machine prerequisites with concrete defaults, **RL challenger 20-day Paper probation + DR-OPE 95% LCB + 5-regime anti-forgetting gate + instant rollback (`POST /api/v1/rl/rollback/{policy_id}`)**, exact 283-byte Ed25519 canonical serialization and OpenBao Transit integration, CUSUM/Page-Hinkley alpha-decay math, zero-overlap broker migration, hedge-safe wind-down escalation, and C14 anti-zombie retirement handoff are **100% specified in v1 with zero omissions**.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **Unattended Upward Live Promotions:** Permanently prohibited (`ADR-C18-02`). Every upward capital/lot step requires explicit human RFC 6238 TOTP approval.
- **Extensible Governance Metadata Columns (Included in v1 DDL):** `promotion_certificates.approver_signatures_json` and `app-auth` `auth_method: TOTP | WEBAUTHN` enum are built directly into v1 with zero schema break.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crates & Module Layout
```text
crates/tf-governance/
├── Cargo.toml                  # Shared by C18 & C19; ed25519-dalek, blake3, zero I/O in verify path
└── src/
    ├── lib.rs
    ├── lifecycle.rs            # 9-state DeploymentStage FSM & transition guard matrix
    ├── cert.rs                 # PromotionCert struct, 283-byte canonical encoder, strict Ed25519 verify
    ├── cert_cache.rs           # <200ns C09 hot-path pre-verified CertCache & revocation set
    ├── dossier.rs              # PromotionDossier evaluator & hard prerequisite checker
    ├── decay.rs                # CUSUM / Page-Hinkley + EWMA slippage decay detector
    ├── migration.rs            # Zero-overlap Broker_Old -> Broker_New headroom tracker
    └── kill_switch.rs          # C19 shared-memory latch & watchdog protocol (see C19)
```

### 6.2 Exact Rust Structs, Enums & Traits
```rust
use tf_core::{BrokerId, OrderIntent, Paise, StrategyId};

// Canonical shared enum from tf-core (identical across C02, C03, C09, C16, C18, C19):
// pub enum OrderIntent { Opening = 0, ScaleIn = 1, RiskReducing = 2, EmergencyFlatten = 3 }

pub const CERT_DOMAIN_SEP: &[u8; 16] = b"TRUEFILL-CERT-V1";
pub const CERT_CANONICAL_LEN: usize = 283;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum DeploymentStage {
    PaperShadow = 0,
    PendingGate = 1,
    MicroLive = 2,
    ScaledLive = 3,
    FullLive = 4,
    Probation = 5,
    DrainOnly = 6,
    DemotedToShadow = 7,
    Retired = 8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ArtifactHashes {
    pub strategy_ir_hash: [u8; 32],
    pub ml_model_hash: [u8; 32],      // [0u8; 32] if pure rule-based
    pub position_mgmt_hash: [u8; 32],
    pub kernel_version: [u8; 32],     // Exact match to C09::KernelState::kernel_version (blake3(git_sha || Cargo.lock))
}

/// Immutable research & market-rule provenance recorded in promotion_dossiers.artifact_hashes_json.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DossierProvenanceHashes {
    pub dataset_snapshot_hash: [u8; 32], // C13/C14 Silver/Gold dataset manifest BLAKE3 hash
    pub rules_snapshot_hash: [u8; 32],   // C10 compiled RulesSnapshot BLAKE3 hash at dossier compile time
}

/// Embedded inside every PromotionDossier & PromotionCert (Zero Assumed Live Capital).
/// If LiveBrokerAccountState drops below min_required_broker_capital_paise -> SKIPPED: INSUFFICIENT_LIVE_CAPITAL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StrategyCapitalSpec {
    pub min_lot_margin_paise: Paise,
    pub min_cash_component_paise: Paise,
    pub recommended_drawdown_buffer_paise: Paise, // >= 2.5 * max_dd_1_lot
    pub min_required_broker_capital_paise: Paise,
    pub scaling_step_margin_paise: Paise,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PromotionCert {
    pub schema_version: u16,          // 1
    pub cert_id: [u8; 16],            // UUIDv7 bytes
    pub strategy_id: StrategyId,      // [u8; 16] UUIDv7 bytes
    pub broker_id: BrokerId,          // Dhan=1 (NFO/BFO), Zerodha=2 (NSE/BSE EQ), Fyers=3 (MCX COM), Sim=255
    pub broker_account_id: String,    // Hashed with BLAKE3 into canonical payload
    pub stage: DeploymentStage,
    pub hashes: ArtifactHashes,
    pub capital_spec: StrategyCapitalSpec, // Embedded live capital floor & scaling spec
    pub max_capital_paise: Paise,
    pub max_lots: u32,
    pub issued_at_ns: i64,
    pub expires_at_ns: i64,
    pub approved_by_hash: [u8; 32],
    pub key_version: u32,             // OpenBao transit/keys/truefill-cert-signer version
    pub ed25519_sig: [u8; 64],
}

impl PromotionCert {
    /// Deterministic 283-byte big-endian canonical payload signed by OpenBao Transit Ed25519.
    pub fn canonical_signing_bytes(&self) -> [u8; CERT_CANONICAL_LEN] {
        let mut buf = [0u8; CERT_CANONICAL_LEN];
        let acct_hash = *blake3::hash(self.broker_account_id.as_bytes()).as_bytes();
        let mut o = 0;
        buf[o..o+16].copy_from_slice(CERT_DOMAIN_SEP);                        o += 16; // 0..16
        buf[o..o+2].copy_from_slice(&self.schema_version.to_be_bytes());      o += 2;  // 16..18
        buf[o..o+16].copy_from_slice(&self.cert_id);                          o += 16; // 18..34
        buf[o..o+16].copy_from_slice(self.strategy_id.as_bytes());            o += 16; // 34..50
        buf[o] = self.broker_id as u8;                                        o += 1;  // 50..51
        buf[o..o+32].copy_from_slice(&acct_hash);                             o += 32; // 51..83
        buf[o] = self.stage as u8;                                            o += 1;  // 83..84
        buf[o..o+32].copy_from_slice(&self.hashes.strategy_ir_hash);          o += 32; // 84..116
        buf[o..o+32].copy_from_slice(&self.hashes.ml_model_hash);             o += 32; // 116..148
        buf[o..o+32].copy_from_slice(&self.hashes.position_mgmt_hash);        o += 32; // 148..180
        buf[o..o+32].copy_from_slice(&self.hashes.kernel_version);            o += 32; // 180..212
        buf[o..o+8].copy_from_slice(&self.max_capital_paise.0.to_be_bytes()); o += 8;  // 212..220
        buf[o..o+4].copy_from_slice(&self.max_lots.to_be_bytes());            o += 4;  // 220..224
        buf[o..o+8].copy_from_slice(&self.issued_at_ns.to_be_bytes());        o += 8;  // 224..232
        buf[o..o+8].copy_from_slice(&self.expires_at_ns.to_be_bytes());       o += 8;  // 232..240
        buf[o..o+32].copy_from_slice(&self.approved_by_hash);                 o += 32; // 240..272
        buf[o..o+4].copy_from_slice(&self.key_version.to_be_bytes());         o += 4;  // 272..276
        // Bytes 276..283: reserved zero padding (7 bytes, must be 0x00 in v1)
        let _ = o;
        buf
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CertAuthDecision {
    Authorized { effective_max_capital: Paise, effective_max_lots: u32 },
    AllowRiskReducingOnly { reason: CertBlockReason },
    HardBlock { reason: CertBlockReason, emit_p0_tamper: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CertBlockReason {
    NoCertificate,
    InvalidEd25519Signature,
    CertificateRevoked,
    CertificateExpired,
    ArtifactHashMismatch,
    StageBlocksOpening,      // PaperShadow | PendingGate | DrainOnly | DemotedToShadow | Retired
    CapitalOrLotCapExceeded,
    MigrationHeadroomZero,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CusumDecayState {
    pub baseline_mean_bps: f64,
    pub baseline_std_bps: f64,
    pub live_trades_seen: u32,
    pub cusum_stat: f64,         // S_t >= 0.0
    pub slippage_ewma_ratio: f64,
    pub last_updated_ns: i64,
}
```

### 6.3 Exact PostgreSQL 17 DDL, Valkey Keys, NATS Subjects & OpenBao Paths
```sql
CREATE TABLE strategy_broker_deployments (
    strategy_id              UUID NOT NULL,
    broker_id                SMALLINT NOT NULL CHECK (broker_id IN (1,2,3,255)),
    broker_account_id        TEXT NOT NULL,
    stage                    TEXT NOT NULL CHECK (stage IN (
        'PAPER_SHADOW','PENDING_GATE','MICRO_LIVE','SCALED_LIVE',
        'FULL_LIVE','PROBATION','DRAIN_ONLY','DEMOTED_TO_SHADOW','RETIRED')),
    prior_stage              TEXT,
    active_cert_id           UUID,
    dynamic_capital_cap_paise BIGINT NOT NULL DEFAULT 0,
    wind_down_started_at_ns  BIGINT,
    wind_down_deadline_secs  INTEGER NOT NULL DEFAULT 3600,
    cusum_state_json         JSONB NOT NULL DEFAULT '{}'::jsonb,
    migration_peer_account   TEXT,
    updated_at               TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (strategy_id, broker_account_id)
);

CREATE TABLE promotion_dossiers (
    dossier_id               UUID PRIMARY KEY,
    strategy_id              UUID NOT NULL,
    broker_account_id        TEXT NOT NULL,
    from_stage               TEXT NOT NULL,
    target_stage             TEXT NOT NULL,
    machine_checks_passed    BOOLEAN NOT NULL,
    checks_breakdown_json    JSONB NOT NULL,
    artifact_hashes_json     JSONB NOT NULL,
    strategy_capital_spec_json JSONB NOT NULL, -- StrategyCapitalSpec (min_lot_margin, min_cash, dd_buffer >= 2.5x, min_required, scaling_step)
    status                   TEXT NOT NULL CHECK (status IN ('OPEN','APPROVED','REJECTED','EXPIRED')),
    rejection_reason_code    TEXT,
    operator_notes           TEXT,
    created_at               TIMESTAMPTZ NOT NULL DEFAULT now(),
    decided_at               TIMESTAMPTZ
);

CREATE TABLE promotion_certificates (
    cert_id                  UUID PRIMARY KEY,
    dossier_id               UUID NOT NULL REFERENCES promotion_dossiers(dossier_id),
    strategy_id              UUID NOT NULL,
    broker_id                SMALLINT NOT NULL CHECK (broker_id IN (1,2,3,255)),
    broker_account_id        TEXT NOT NULL,
    stage                    TEXT NOT NULL,
    strategy_capital_spec_json JSONB NOT NULL, -- Embedded StrategyCapitalSpec; below min_required -> SKIPPED: INSUFFICIENT_LIVE_CAPITAL
    canonical_payload        BYTEA NOT NULL CHECK (octet_length(canonical_payload) = 283),
    ed25519_sig              BYTEA NOT NULL CHECK (octet_length(ed25519_sig) = 64),
    key_version              INTEGER NOT NULL,
    issued_at_ns             BIGINT NOT NULL,
    expires_at_ns            BIGINT NOT NULL,
    created_at               TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE cert_revocations (
    cert_id                  UUID PRIMARY KEY REFERENCES promotion_certificates(cert_id),
    revoked_at_ns            BIGINT NOT NULL,
    actor                    TEXT NOT NULL,
    reason                   TEXT NOT NULL
);

CREATE TABLE retirement_postmortems (
    postmortem_id            UUID PRIMARY KEY,
    strategy_id              UUID NOT NULL,
    canonical_ast_hash       BYTEA NOT NULL CHECK (octet_length(canonical_ast_hash) = 32),
    broker_account_id        TEXT NOT NULL,
    reason_code              TEXT NOT NULL CHECK (reason_code IN (
        'ALPHA_DECAY','SLIPPAGE_CROWDING','REGULATORY_CHANGE',
        'DRAWDOWN_BREACH','BROKER_INCOMPATIBILITY','OPERATOR_MANUAL')),
    lifetime_pnl_paise       BIGINT NOT NULL,
    lifetime_trades          INTEGER NOT NULL,
    realized_sharpe_bps      INTEGER NOT NULL,
    max_dd_bps               INTEGER NOT NULL,
    c14_cooldown_until_date  DATE NOT NULL,
    notes                    TEXT NOT NULL,
    sealed_at                TIMESTAMPTZ NOT NULL DEFAULT now()
);
```
- **Valkey Keys (`tf:c18:*`):**
  - `tf:c18:cert:{strategy_id}:{broker_account_id}` -> serialized `PromotionCert` + `revoked: bool` + `dynamic_capital_cap_paise` (no TTL; updated atomically on mint/revoke/migration release).
  - `tf:c18:rev_epoch` -> monotonic `u64` integer incremented on every revocation (fast drift check for C09).
- **NATS JetStream Subjects (`tf.*`):**
  - `tf.certs.updated` -> `{cert_id, strategy_id, broker_account_id, event_type: MINTED|REVOKED|STAGE_CHANGED|MIGRATION_HEADROOM, rev_epoch}`.
  - `tf.alerts.emit.{p0|p1|p2}` -> C12 tamper alerts, expiry warnings (`T-7d`, `T-1d`), decay transitions, and wind-down escalations.
- **OpenBao Paths:**
  - `transit/keys/truefill-cert-signer` -> Ed25519 non-exportable signing key (`type = "ed25519"`, `exportable = false`, `allow_plaintext_backup = false`).
  - `POST /v1/transit/sign/truefill-cert-signer` -> signs base64-encoded 283-byte canonical payload.
  - `GET /v1/transit/keys/truefill-cert-signer` -> exports public key set per `key_version` for pinning into `trading-engine`.

### 6.4 Exact Internal & OpenAPI 3.1 Interfaces
| Interface | Method & Path / Signature | Request / Response Contract |
|---|---|---|
| Deployment Matrix | `GET /api/v1/governance/matrix` | Returns all `(strategy_id, broker_account_id)` cells, active stages, cert expiry countdowns, and CUSUM gauges |
| Compile Dossier | `POST /api/v1/governance/dossiers` | Body: `{strategy_id, broker_account_id, target_stage, max_capital_paise, max_lots}`; returns machine check pass/fail report (refuses `PENDING_GATE` if any hard check fails) |
| Approve Gate | `POST /api/v1/governance/dossiers/{dossier_id}/approve` | Body: `{totp_code: String, ttl_days: u16, notes: String}`; **governance-only** approval (NEVER manual custom trade placement, `ARCH-14`) via UI modal **`03.4` (`Approve Strategy Promotion (Paper → Live)` / `Verify & Activate Strategy`)**; verifies **"6-Digit Phone Code (Authenticator App)"** (offline 30s rolling TOTP via Apple Passwords / Google Authenticator / 1Password / Authy; **never** SMS OTP, **never** required for Emergency Stop, tightening risk limits, or downward brakes like `PROBATION`/`DRAIN_ONLY`/`RETIRED`), signs via OpenBao, broadcasts `tf.certs.updated`, returns `PromotionCert` |
| Reject Gate | `POST /api/v1/governance/dossiers/{dossier_id}/reject` | Body: `{reason_code: String, notes: String}`; feeds structured rejection tag into C14/C17 |
| Trigger Drain / Retire | `POST /api/v1/governance/deployments/transition` | Body: `{strategy_id, broker_account_id, target_stage: DRAIN_ONLY|RETIRED, reason_code, notes}`; zero-friction downward brake |
| Start Broker Migration | `POST /api/v1/governance/migrations` | Body: `{strategy_id, from_broker_account_id, to_broker_account_id, totp_code}`; starts Zero-Overlap Migration protocol |
| C09 Hot-Path Gate | `CertCache::authorize(&self, strat: StrategyId, broker_acct: &str, hashes: &ArtifactHashes, intent: OrderIntent, req_cap: Paise, req_lots: u32, now_ns: i64) -> CertAuthDecision` | `< 200 ns` pre-verified check inside `tf-kernel::step()` (`RiskReducing` & `EmergencyFlatten` always permitted) |

### 6.5 Cross-Cluster Integration & Handshake Matrix

| Peer Component | Direction | Exact Contract / Subject / Interface | Payload & Key Invariants | Latency Budget | Failure Propagation |
|---|---|---|---|---|---|
| **[C09 Kernel](C09_unified_deterministic_kernel.md)** | Host Loop (Stage 10a) | Required `Kernel::new(CertCache)`; NATS `tf.certs.updated` -> `CertPolicyUpdate` (prio `3`) | 283-byte `TRUEFILL-CERT-V1` pre-verified Ed25519 cache pinning `strategy_ir_hash`, `ml_model_hash`, `position_mgmt_hash`, `kernel_version` | **`< 200 ns`** (p99, `0` alloc) | Invalid sig, revocation, or hash drift hard-blocks `Opening`/`ScaleIn` + C12 P0 tamper alert |
| **[C02 OMS & L5 Sim](C02_oms_l5_simulator.md)** | Downstream (Stage 10a -> 10b) | Stamps `OrderRecord.cert_hash = blake3(canonical_283B_payload)` | Enforces `OrderIntent::{Opening, ScaleIn, RiskReducing, EmergencyFlatten}`; hedge-safe `DRAIN_ONLY` exits | `< 5 µs` C02 FSM | `LIVE` order cannot reach `Submitted` without valid `cert_hash` |
| **[C03 RMS & SPAN](C03_indian_rms_span_charges.md)** | Upstream (Stage 9 -> 10a & Dossiers) | `DossierFitnessReport` via `POST /api/v1/rms/what-if/margin` | Supplies live `broker_cash_headroom_pct` (`>= 20%`), incremental SPAN + Exposure, and `7×3` Black-76 stress worst-case | `< 20 µs` hot / `< 100 µs` dossier | Headroom `< 20%` or stress breach blocks Dossier opening and `approve()` re-check (`ERR_DOSSIER_STALE_MARGIN`) |
| **[C16 User Constraints](C16_user_constraints_policy_engine.md)** | Upstream (Stage 8 -> 10a) | `EffectivePolicy` caps & `C_global` migration bound | Zero-overlap migration enforces `used(Old) + allowed(New) <= C_global` on every tick | `< 5 µs` C16 stage | C16 hard DD breach auto-transitions live cell to `DRAIN_ONLY` |
| **[C19 Kill Switch](C19_failsafe_kill_switch.md)** | Downstream | `POST http://127.0.0.1:9199/oob-kill/trip` / `KillSwitch::trip(KillScope::Strategy { slot }, KillMode::FlattenAll)` | Triggered automatically when `DRAIN_ONLY` reaches `100%` (`3_600 s`) with `open_qty != 0` | `< 50 ms` trip | Executes 7-phase hedge-safe `FLATTEN_ALL` + C12 P0 escalation |
| **[C14 Registry](C14_permutation_search_registry.md) & [C17 AutoFactory](C17_autonomous_alpha_loop.md)** | Bidirectional | `stamp_retired_zombie(...)`; Valkey `tf:c14:zombie:{canonical_ast_hex}` (`cooldown_days = 180`); global trial `N` | Dossier requires `dsr_min = 0.95` (over C14 `N`), `pbo_max = 0.10`, `dataset_snapshot_hash` | `< 5 ms` DB/Valkey | `RETIRED_WITH_REASON` blocks C17 from re-proposing retired ASTs (`0 CPU`) |
| **[C22 Instrument Screener](C22_autonomous_instrument_screener.md)** | Downstream (Pinning) | Active certificates (`MICRO_LIVE` / `LIVE` / `CANARY` / `SCALED_LIVE` / `FULL_LIVE`) hard-pin their underlyings (`pinned_reason = 'ACTIVE_CERT'`, `RACE-20`) | Screener cannot demote a certified underlying below `TIER_A_FULL_L5` (`PENDING_DEMOTION` held until certificate revocation/retirement) | Off-hot-path async sync | Hard pinning fail-closed; certified live strategies never lose L5 market data |
| **[C08 Ledger](C08_decision_ledger_post_exit_rl.md) & [C10 Rules](C10_bitemporal_market_rules_ledger.md)** | Upstream | `tf:c08:parity:{strategy_id}`; `rules_snapshot_hash` & `tf.rules.snapshot.updated` | Supplies `min_shadow_days = 10`, `min_shadow_trades = 30`, `max_portfolio_corr = 0.65`, live CUSUM returns, C10 structural impact | `< 10 ms` query | C10 structural shift triggers auto `PROBATION` or `DRAIN_ONLY` + C12 P1 |
| **OpenBao & [C12 Alerts](C12_notification_alerting_engine.md)** | Signing & Alerting | `transit/keys/truefill-cert-signer` (Ed25519); `app-auth` (`transit/keys/app-auth-totp`); `tf.alerts.emit.{p0\|p1\|p2}` | Private key never leaves OpenBao; public keys pinned in `trading-engine` | `< 150 ms` sign (control plane) | OpenBao outage fails closed for new approvals (`503`) while existing cached certs & revocations continue uninterrupted |

- **Cluster 2B End-to-End Hot-Path Latency Budget Sum:** `C19 (< 10 ns) + C09 pure kernel core incl. C02 (< 10 µs) + C16 (< 5 µs) + C03 (< 20 µs) + C18 (< 200 ns) + C08 SPSC (< 1 µs)` = **`< 36.21 µs`** deterministic signal-to-dispatch budget.

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

#### Exact Workspace File Tree & Crate Boundaries
Full byte-offset tables (`0..=282`), OpenBao wire payloads, CUSUM worked math, and migration induction proofs live in [SUB-C18-C19](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md). Tracked by [P2 — C09 Kernel, C18 Certs & C19 Kill (`tf-p2-f6`)](../implementation_plan/phase2/P2_f5_f6_c19_kill_and_c18_certs.md), [P4 — C05 ML, C06 Regime & C17 AutoFactory (`tf-p4-f5`)](../implementation_plan/phase4/P4_f5_c18_decay_and_hg06.md), and the [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md).
```text
crates/tf-governance/                     # [TF 10/21] 100% #![forbid(unsafe_code)] (shared by C18 & C19)
├── Cargo.toml                            # [lints] workspace = true; deps: tf-core, ed25519-dalek, blake3, serde, thiserror, uuid
├── src/
│   ├── lib.rs                            # Public safe governance exports
│   ├── lifecycle.rs                      # 9-state DeploymentStage FSM & 81-pair transition guard matrix
│   ├── cert.rs                           # PromotionCert, exact 283B TRUEFILL-CERT-V1 BE encoder, verify_strict()
│   ├── cert_cache.rs                     # <200ns zero-alloc C09 hot-path CertCache & revocation set
│   ├── dossier.rs                        # Machine-verified PromotionDossier evaluator (11 hard prerequisites)
│   ├── decay.rs                          # CUSUM / Page-Hinkley (k=0.50, h=4.00/6.00) + EWMA slippage detector
│   └── migration.rs                      # Zero-overlap Broker_Old -> Broker_New dynamic_capital_cap_paise tracker
├── benches/c18_cert_cache.rs             # criterion 0.8: c18_cert_cache_hit (<200ns p99, 0 allocs)
└── tests/cert_bitflip_and_fsm.rs         # 2_264 single-bit flip proofs, 9x9 FSM, 1_000-fill migration proptest

services/api-gateway/src/routes/governance.rs   # Axum 0.8 + utoipa 6.0 routes (/api/v1/governance/*)
services/event-worker/src/jobs/governance.rs    # C11 Lane 1 DRAIN_ONLY deadline watcher & Lane 2 T-7d/T-1d expiry cron
bins/tf-cli/src/certs.rs                        # `tf-cli certs verify --check-openbao` offline cert verifier
crates/app-migrations/src/m0018_tf_c18_governance_and_c17_autofactory.rs  # Reversible SeaORM 2.0 migration (5 C18 tables)
```

#### Pinned OSS Crates & `rust-app-scaffold v1.2.3` Reuse Anchors
- **Pinned `crates.io` OSS Dependencies (`deny.toml` compliant per [Pillar 4](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)):** `ed25519-dalek 3.0.0` (default `zeroize`, mandatory `verify_strict()`), `blake3 1.8.9`, `zeroize 1.9`, `totp-rs 6.0.0` (via `app-auth`), `uuid 1.30` (`v7`), `serde 1.0`, `thiserror 2.0` (`CertError`), `proptest 1.6`, `criterion 0.8`.
- **Scaffold Foundation Anchors ([Pillar 3](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) & [Coding Pillar](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)):**
  - `crates/app-secrets` (OpenBao Transit `transit/keys/truefill-cert-signer`, non-exportable Ed25519 key with versioned public-key pinning and `autofactory.hcl` hard deny).
  - `crates/app-auth` (`X-TOTP-Code` RFC 6238 confirmation via `transit/keys/app-auth-totp`) and `crates/app-audit` (immutable audit trail on every cert mint, revoke, and `retirement_postmortems` seal).
  - `crates/app-pools` (`ARCH-05`: Postgres 17 with `tf_autofactory_role` `REVOKE ALL` wall on `promotion_certificates`/`cert_revocations`, `truefill-redis-safety` `noeviction` pool for `tf:c18:cert:*` & `tf:c18:rev_epoch`, and `TF_GOVERNANCE_RISK` JetStream stream for `tf.certs.updated`).
  - `crates/app-migrations` (`FACTORY_ANCHOR:migration_mods` / `migration_list`: [`m0018_tf_c18_governance_and_c17_autofactory.rs`](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) enforcing `CHECK (octet_length(canonical_payload) = 283)` and `CHECK (octet_length(ed25519_sig) = 64)`).
  - `crates/arch-tests` compile-time guards: `ARCH-01` (pure deterministic verify modules), `ARCH-02` (`unsafe_code = "forbid"`), `ARCH-04` (C17 zero transitive edge to OpenBao cert signing), `ARCH-06` (`observe_router` + `--dump-openapi`), `ARCH-08` (mandatory `CertCache` in `Kernel::new()`), and `ARCH-12` (`cargo deny check`).
- **Canonical OpenAPI 3.1 & CLI Linkage ([API Pillar](../pillars/API_DESIGN_AND_CONTRACTS.md) §3.17 & §5):** `GET /api/v1/governance/matrix` (`SESSION`, `RL_READ_FAST`), `POST /api/v1/governance/dossiers` (`CSRF`, `RL_MUTATE_STD`), `POST /api/v1/governance/dossiers/{dossier_id}/approve` (`TOTP`, `X-Idempotency-Key`, `RL_MUTATE_TOTP`, returns `409 ERR_DOSSIER_STALE_MARGIN` on stale cash), `POST /api/v1/governance/dossiers/{dossier_id}/reject` (`CSRF`), `POST /api/v1/governance/deployments/transition` (`CSRF`, zero-TOTP downward brake), `POST /api/v1/governance/migrations` (`TOTP`, `RL_MUTATE_TOTP`), plus `tf-cli certs verify [--check-openbao]` (exit `3` on any tampered/expired cert).

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 Startup & Initialization Flow
1. `trading-engine` loads the pinned OpenBao Ed25519 verifying public keys (all active `key_version`s) and queries Postgres `promotion_certificates` + `cert_revocations` + `strategy_broker_deployments`.
2. For EVERY non-revoked certificate, `CertCache::load()` runs `verify_strict()` on the 283-byte canonical payload. Any signature failure immediately fires a **C12 P0 tamper alert** and excludes the row from `CertCache`.
3. `CertCache` cross-checks `rev_epoch` against Valkey `tf:c18:rev_epoch` and subscribes to NATS `tf.certs.updated` before arming live broker routing.

### 7.2 Steady-State Hot-Path, Signing & Migration Flows

```mermaid
flowchart TB
  REQ["C17 Survivor or Operator\nPromotion Request"] --> DOS["Machine-Verified Dossier\n(DSR>=0.95 | PBO<=0.10 | Shadow>=10d/30t |\nSlip<=25% | WR<=8pp | Corr<=0.65 | Cash>=20%)"]
  DOS --> CHK{"All Hard Prerequisites\nPassed?"}
  CHK -->|"No"| BLK1["Block Gate Opening\n(Show Failed Metrics in UI)"]
  CHK -->|"Yes"| PEND["Enter PENDING_GATE\n(Present Dossier Card)"]
  PEND --> HUM{"Human Decision\n(app-auth + TOTP)"}
  HUM -->|"Reject + Reason Tag"| C14R["Log Feedback to C14 / C17"]
  HUM -->|"Approve + Valid TOTP"| OB["OpenBao Transit Ed25519 Sign\n(283B TRUEFILL-CERT-V1 Payload)"]
  OB --> BUS["Postgres + Valkey +\nNATS tf.certs.updated (<100ms)"]
  BUS --> C09["C09 Live Router Check (<200ns)\n(Sig Verified | Hashes | Cap | Exp | !Revoked)"]
  C09 -->|"Authorized"| BR["Dispatch to Certified Broker"]
  C09 -->|"Tamper / Hash Drift / Revoked"| P0["HARD BLOCK +\nC12 P0 Security Alert"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef proc fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class REQ,DOS in
  class PEND,OB,BUS proc
  class CHK,HUM gate
  class C09,BR ok
  class BLK1,C14R,P0 err
```

```mermaid
flowchart LR
  subgraph ZOM["Zero-Overlap Broker Migration (C16 Global Cap = C_global)"]
    S1["1. Approve (X, Broker_New)\nMinted with dynamic_cap = 0"] --> S2["2. Switch (X, Broker_Old)\nto DRAIN_ONLY (0 New Entries)"]
    S2 --> S3["3. Verified Exits on Broker_Old\nRelease Capital Delta dC"]
    S3 --> S4["4. Atomically Unlock dC on Broker_New\nInvariant: used(Old) + cap(New) <= C_global"]
    S4 --> S5{"open_qty(Broker_Old) == 0?"}
    S5 -->|"No"| S3
    S5 -->|"Yes"| S6["5. Revoke Broker_Old Cert\nUnlock Full Certified Cap on Broker_New"]
  end

  classDef step fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef drain fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class S1,S3,S4 step
  class S2 drain
  class S5 gate
  class S6 ok
```

### 7.3 Degraded Mode, Wind-Down Escalation & Shutdown
- **OpenBao Unreachable Mid-Session:** Existing verified certificates already cached in C09 continue operating normally until `expires_at_ns`. New promotions/renewals fail closed (`503`); revocations still work because `cert_revocations` does not require OpenBao signing!
- **Certificate Expiry Mid-Position:** At `now_ns >= expires_at_ns`, C09 blocks all `Opening`/`ScaleIn` orders (`AllowRiskReducingOnly`) while permitting `RiskReducing` stops/exits cleanly and firing a C12 P1 alert.
- **Wind-Down Deadline Breach:** C11 Lane 1 timer checks every `DRAIN_ONLY` cell every `30 s`. At `75%` of `wind_down_deadline_secs` (`2_700 s`), emits C12 P1 warning; at `100%` (`3_600 s`) with `open_qty != 0`, calls C19 exact API `POST http://127.0.0.1:9199/oob-kill/trip` (`KillScope::Strategy { slot }`, `KillMode::FlattenAll`) + C12 P0 alert.

### 7.4 State Machine & Transition Guard Table (All 9 States)

```mermaid
stateDiagram-v2
  [*] --> PAPER_SHADOW : C04/C17 survivor registered
  PAPER_SHADOW --> PENDING_GATE : Gate 1 dossier passes
  PENDING_GATE --> PAPER_SHADOW : Operator rejects or expires
  PENDING_GATE --> MICRO_LIVE : Human TOTP + Ed25519 cert
  MICRO_LIVE --> PENDING_GATE : Gate 2 dossier passes
  PENDING_GATE --> SCALED_LIVE : Human TOTP + Ed25519 cert
  SCALED_LIVE --> PENDING_GATE : Gate 3 dossier passes
  PENDING_GATE --> FULL_LIVE : Human TOTP + Ed25519 cert

  MICRO_LIVE --> PROBATION : Soft CUSUM or slippage drift
  SCALED_LIVE --> PROBATION : Soft CUSUM or slippage drift
  FULL_LIVE --> PROBATION : Soft CUSUM or C10 drift
  PROBATION --> PENDING_GATE : Recovery window met
  PROBATION --> DRAIN_ONLY : Hard decay or operator stop

  MICRO_LIVE --> DRAIN_ONLY : Hard breach or revoke
  SCALED_LIVE --> DRAIN_ONLY : Hard breach or revoke
  FULL_LIVE --> DRAIN_ONLY : Hard breach or revoke

  DRAIN_ONLY --> DEMOTED_TO_SHADOW : Open legs verified zero
  DRAIN_ONLY --> RETIRED : Direct retire + zero legs
  DEMOTED_TO_SHADOW --> PAPER_SHADOW : Reset research cycle
  DEMOTED_TO_SHADOW --> RETIRED : Seal postmortem + C14 stamp
  PAPER_SHADOW --> RETIRED : Permanent discard
  RETIRED --> [*]

  classDef shadow fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef live fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef warn fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef stop fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class PAPER_SHADOW,DEMOTED_TO_SHADOW shadow
  class PENDING_GATE gate
  class MICRO_LIVE,SCALED_LIVE,FULL_LIVE live
  class PROBATION,DRAIN_ONLY warn
  class RETIRED stop
```

| From State | To State | Actor | Machine Preconditions | Side Effects & Emitted Events |
|---|---|---|---|---|
| `PAPER_SHADOW` | `PENDING_GATE` | Auto / Human | `shadow_days >= 10`, `shadow_trades >= 30`, `slip <= 25%`, `wr_drift <= 8pp`, `DSR >= 0.95`, `PBO <= 0.10`, `corr <= 0.65`, `broker_cash >= 20%` | Create `promotion_dossiers(OPEN)`; emit C12 P2 review card |
| `PENDING_GATE` | `MICRO_LIVE` / `SCALED_LIVE` / `FULL_LIVE` | **Human + TOTP** | Valid TOTP + unexpired dossier (`<= 7d` old) + OpenBao Ed25519 sign succeeds | Store `promotion_certificates`; revoke prior cert for same cell; broadcast `tf.certs.updated`; `app-audit` |
| `PENDING_GATE` | `prior_stage` | Human / Auto | Operator rejects (with tag) OR dossier expires (`> 7d`) | Write rejection reason to C14/C17; restore `prior_stage` |
| `MICRO_LIVE` | `PENDING_GATE` | Auto / Human | `micro_days >= 10`, `micro_trades >= 20`, `slip <= 25%`, `reject_rate <= 2%`, `p99_rtt <= 250ms`, `0` recon breaks | Open Gate 2 dossier; `MICRO_LIVE` cert remains active until Gate 2 signed |
| `SCALED_LIVE` | `PENDING_GATE` | Auto / Human | `scaled_days >= 15`, `scaled_trades >= 30`, positive expectancy, `0` probation trips | Open Gate 3 dossier; `SCALED_LIVE` cert remains active until Gate 3 signed |
| `MICRO_LIVE` / `SCALED_LIVE` / `FULL_LIVE` | `PROBATION` | **Auto** / Human | `live_trades >= 15` AND (`S_t >= 4.00` OR `slip_ewma > 25%`) OR non-breaking C10 shift | Clamp capital/lots to `50%` immediately; broadcast `tf.certs.updated`; open Retirement Review Dossier + C12 P1 |
| `PROBATION` | `PENDING_GATE` | Human | Recovery window `>= 15` trades with `S_t < 2.00` and `slip_ewma <= 25%` | Require fresh Human + TOTP sign-off to restore `SCALED_LIVE` |
| `MICRO_LIVE` / `SCALED_LIVE` / `FULL_LIVE` / `PROBATION` | `DRAIN_ONLY` | **Auto** / Human | `S_t >= 6.00` OR `slip_ewma > 60%` OR C16 DD breach OR C10 structural invalidation OR migration start OR operator instant revoke | Block all `Opening`/`ScaleIn`; start `wind_down_deadline_secs` timer; broadcast `tf.certs.updated` + C12 P0/P1 |
| `DRAIN_ONLY` | `DEMOTED_TO_SHADOW` | **Auto** / Human | Live C01 position query confirms `net_qty == 0` AND `0` working orders for `(strategy, broker_acct)` | Insert `cert_revocations`; broadcast `tf.certs.updated`; zero capital |
| `DRAIN_ONLY` / `DEMOTED_TO_SHADOW` / `PAPER_SHADOW` | `RETIRED` | Human (or Auto post-drain if marked retire) | `net_qty == 0` AND `0` working orders + non-empty `reason_code` | Permanently revoke cert; seal `retirement_postmortems` in `app-audit`; invoke C14 `stamp_retired_zombie(...)` writing `RETIRED_WITH_REASON` + Valkey `tf:c14:zombie:{canonical_ast_hex}` (`cooldown_days = 180`) |
| `DEMOTED_TO_SHADOW` | `PAPER_SHADOW` | Human | Updated research thesis or new `strategy_ir_hash` | Resets shadow counters (`days = 0`, `trades = 0`) cleanly |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Exhaustive Edge-Case & Failure Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C18-01` | Direct SQL attack mutates `max_lots` or `stage = 'FULL_LIVE'` in Postgres | `ed25519_dalek::verify_strict()` fails against pinned OpenBao public key on 283-byte payload | Reject cert completely; C09 refuses all live orders; fire **C12 P0 tamper alert** | Audit DB access, restore valid signed cert via formal gate; Operator |
| `EC-C18-02` | Developer modifies 1 threshold in `StrategyIr` or swaps C05 ML model weights | Live `ArtifactHashes` != `cert.hashes` in C09 `< 200 ns` check | Hard-block all `Opening`/`ScaleIn` orders (`ArtifactHashMismatch`); allow `RiskReducing` exits; fire C12 P0 | Re-run shadow parity & sign new change-control gate; Operator |
| `EC-C18-03` | `PromotionCert` expires (`now_ns >= expires_at_ns`) while holding open iron condor | `now_ns >= cert.expires_at_ns` inside `CertCache::authorize()` | Return `AllowRiskReducingOnly(CertificateExpired)` — blocks new entries while closing existing legs cleanly + C12 P1 | Renew via Gate + TOTP or drain to zero; Operator |
| `EC-C18-04` | Primary broker goes down; failover tries routing to standby broker lacking C18 cert | `CertCache::authorize()` finds no valid cert for `(strategy_id, standby_broker_acct)` | Refuse dispatch (`NoCertificate`); hold new entries; fire C12 P1 alert | Pre-certify standby broker ahead of time; Operator |
| `EC-C18-05` | Broker migration causes brief double-sizing when `Broker_New` opens before `Broker_Old` fills exit | C09 enforces `used(Old) + allowed(New) <= C_global` on every tick | `Broker_New` dynamic headroom increases *only after* verified `Fill` events reduce `used(Old)` | Zero overlap by construction; C18 + C09 |
| `EC-C18-06` | Revoking cert during open hedged short strangle risks dropping protective long leg first | `DRAIN_ONLY` enforces hedge-safe leg exit ordering (`Short -> Futures/EQ -> Long Hedge`) | Blocks closing long hedge until paired short leg `net_qty == 0` (or closes atomically as spread) | Automatic; C18 + C07 |
| `EC-C18-07` | `DRAIN_ONLY` position fails to close organically before `wind_down_deadline_secs` (`3600s`) | C11 Lane 1 watchdog detects `elapsed >= wind_down_deadline_secs` with `open_qty != 0` | Fire C12 P0 + trigger C19 scoped `FLATTEN_ALL` (`KillScope::Strategy { slot }`) via `POST http://127.0.0.1:9199/oob-kill/trip` | Automatic emergency square-off; C19 |
| `EC-C18-08` | C17 AutoFactory mutates a retired strategy slightly and re-proposes it 2 weeks later | C14 checks Valkey `tf:c14:zombie:{canonical_ast_hex}` and Postgres `verdict = 'RETIRED_WITH_REASON'` (`cooldown_days = 180`) | Automatically suppress candidate before Dossier creation unless explicit `override_research_thesis` token is supplied | Eliminates zombie strategies; C14 + C17 |
| `EC-C18-09` | Strategy suffers 3 consecutive random stops right after going `MICRO_LIVE` | `live_trades_seen (3) < cusum_min_trades (15)` guard | Suppresses CUSUM false alarm until `>= 15` trades (C16 cool-off handles intraday losing streak separately) | Calibrated statistical separation; C18 + C16 |
| `EC-C18-10` | Replay attack tries reusing an old revoked cert row on a different broker account | `broker_id` + `blake3(broker_account_id)` are signed inside bytes `50..83` of payload; `cert_id` checked against `cert_revocations` | Fails both account binding and revocation check; triggers P0 alert | Cryptographically unforgeable; C18 |
| `EC-C18-11` | OpenBao Transit key rotates from `key_version = 1` to `key_version = 2` | `cert.key_version` selects exact verifying public key from pinned key map | Existing `v1` certs remain valid until natural expiry; new certs sign with `v2`; revoked keys immediately dropped | Seamless rotation; OpenBao + C18 |
| `EC-C18-12` | Operator upgrades `kernel_version` binary over the weekend without renewing certs | `cert.hashes.kernel_version != runtime.kernel_version` on Monday boot | Blocks live entries until operator runs C20 green gate + batch-renews certs with TOTP (1-click Renewal Dossier for verified engine patch) | Prevents silent behavior drift after upgrade; Operator |
| `EC-C18-13` | NATS `tf.certs.updated` message is dropped during a network blip after cert revocation | `trading-engine` polls Valkey `tf:c18:rev_epoch` every `1,000 ms` as backup | Detects `valkey_epoch > local_epoch`, immediately reloads `cert_revocations` from Postgres, and blocks openings | Bounded `< 1 s` worst-case fallback; C18 |
| `EC-C18-14` | Dossier compiled with fresh broker cash, but operator withdraws cash from broker before clicking Approve 3 days later | `approve()` re-validates live C03 broker cash headroom (`>= 20%`) and `dossier_age <= 7d` at approval time | Rejects approval (`ERR_DOSSIER_STALE_MARGIN`) and forces fresh Dossier compilation | Prevents under-margined promotion; C18 + C03 |
| `EC-C18-15` | C10 announces a surprise NSE lot-size doubling or expiry day change mid-week | C10 `RulesUpdate` event triggers C18 structural impact evaluator | Automatically transitions affected live strategies to `PROBATION` (or `DRAIN_ONLY` if `1` lot now exceeds certified `max_capital_paise`) + C12 P1 | Immediate structural safety; C10 + C18 |
| `EC-C18-16` | Two concurrent HTTP requests try approving the same `PENDING_GATE` dossier simultaneously | Postgres `SELECT ... FOR UPDATE` on `promotion_dossiers` + unique active cert check | First succeeds and mints cert; second sees `status = 'APPROVED'` and returns `409 Conflict` | Zero duplicate certificates; Postgres |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Mapped Concurrency & Race-Condition Matrix ([Concurrency Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md))
| Race ID | Scenario Affecting C18 | Exact Concurrency & Fail-Closed Resolution | Verification Proof |
|---|---|---|---|
| **`RACE-11`** | Live C09 order vs concurrent C18 certificate revocation or expiry mid-session | Revocation increments `tf:c18:rev_epoch` (`truefill-redis-safety`) and pushes `KernelEvent::CertPolicyUpdate` at Priority `3` (strictly ahead of Priority `6` `TickL5`). Stage 10a (`< 200 ns`) returns `HardBlock` for `Opening`/`ScaleIn` while returning `AllowRiskReducingOnly` for `RiskReducing`/`EmergencyFlatten` so stops on open short options execute cleanly. | [C20 Drill 07](C20_chaos_verification_harness.md) + `1,000 ms` epoch poll test |
| **`RACE-12`** | Zero-overlap broker migration (`Broker_Old` drain vs `Broker_New` ramp) under C16 `C_global` | `Broker_New` starts with `dynamic_capital_cap_paise = 0` while `Broker_Old` flips atomically to `DRAIN_ONLY`; verified exit `Fill` events on `Broker_Old` unlock delta `dC` on `Broker_New` strictly preserving `used(Old) + dynamic_cap(New) <= C_global` (induction proof in [SUB-C18-C19](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) §3.2). | C18 `1,000`-fill migration property test (`0` paise excess) |
| **`RACE-05` / `RACE-06`** | Stuck `DRAIN_ONLY` open legs hitting `100%` (`3,600 s`) deadline while manual mobile close or wire fill races | C11 Lane 1 dispatches `POST http://127.0.0.1:9199/oob-kill/trip` (`KillScope::Strategy { slot }`, `KillMode::FlattenAll`), delegating safely to C19's Phase 2 cancel + Phase 3 fresh live broker `positions` fetch (`0` accidental reversals, short-before-long ordering). | C18 Wind-Down Escalation Drill + [C20 Drill 02](C20_chaos_verification_harness.md) |
| **`RACE-10`** | Concurrent C14 trial claims & anti-zombie retirement stamping vs overnight C17 discovery | Atomic Postgres `INSERT ... ON CONFLICT DO NOTHING` guarantees honest monotonic `global_n` for `DSR >= 0.95` dossiers, while `stamp_retired_zombie()` writes Postgres `RETIRED_WITH_REASON` + Valkey `tf:c14:zombie:{canonical_ast_hex}` (`180 d`) blocking duplicate proposals at `0` GPU cost. | C14 16-thread claim test + C18 anti-zombie test |

#### Operational Continuity & Performance/Integrity Bounds ([Performance Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
- **Continuity Checks:** (1) *Cold Boot (`PRE-C18-01..05`):* loads all active rotated OpenBao pubkey versions `1..=current`, verifies every non-revoked 283-byte cert with `verify_strict()`, and checks `tf:c18:rev_epoch` parity before arming. (2) *OpenBao Mid-Session Outage:* cached certs and `cert_revocations` continue uninterrupted; new signings fail closed (`HTTP 503`). (3) *NATS Blip Fallback:* `1,000 ms` `tf:c18:rev_epoch` poll bounds worst-case revocation propagation to `< 1 s`. (4) *Weekend Kernel Upgrade:* `kernel_version` (`blake3(git_sha || Cargo.lock)`) mismatch safely blocks Monday openings until C20 green + Renewal Dossier.
- **Hot-Path Latency, Memory & Cryptographic Lineage Bounds:** Criterion gate `c18_cert_cache_hit` `< 200 ns` p99 (`~80 ns` p50, `< 500 ns` p99.9) inside the `< 36.21 µs` Cluster 2B dispatch budget; `0` heap allocations verified by `dhat`; exact `283`-byte big-endian `TRUEFILL-CERT-V1` binary layout (`0..=282`, Law 6 cryptographic lineage pinning `strategy_ir_hash`, `ml_model_hash`, `position_mgmt_hash`, `kernel_version`, backed by C13 `dataset_snapshot_hash` and C10 `rules_snapshot_hash`); `tf:c18:cert:*` and `tf:c18:rev_epoch` isolated inside `truefill-redis-safety` (`256 MiB`, `noeviction` + AOF `everysec`).

---

## 9. ADRs & RFCs

### 9.1 Architecture Decision Records (`ADR-C18-*`)

#### `ADR-C18-01` — Cryptographically Signed 283-Byte Canonical Certificates Over Mutable DB Flags
- **Context:** Boolean `is_live` columns are vulnerable to migration scripts, parameter hot-fixes, stale model files, or accidental SQL edits.
- **Decision:** Require OpenBao Transit Ed25519 signatures (`transit/keys/truefill-cert-signer`) over a fixed-length 283-byte big-endian canonical payload (`b"TRUEFILL-CERT-V1"`) pinned to exact `(strategy_id, broker_account_id, stage, strategy_ir_hash, ml_model_hash, position_mgmt_hash, kernel_version, caps, expiry)` verified strictly inside C09 (`< 200 ns`), backed by `PromotionDossier` provenance (`dataset_snapshot_hash`, `rules_snapshot_hash`).
- **Alternatives Considered:** Canonical JSON signing (rejected: whitespace/key-ordering/float serialization pitfalls); Postgres boolean column (rejected: zero tamper resistance).
- **Consequences:** Airtight, zero-ambiguity cryptographic enforcement at `< 200 ns` runtime cost.

#### `ADR-C18-02` — Asymmetric Authority (Human Gas Pedal, Automatic Brake)
- **Context:** Requiring human TOTP to *halt* a bleeding strategy adds fatal latency during market crashes; allowing bots to *scale up* risks catastrophic blowups.
- **Decision:** Every upward transition or capital increase requires a machine-verified Dossier + `Human + TOTP` signature; downward transitions (`PROBATION`, `DRAIN_ONLY`, `DEMOTED_TO_SHADOW`) trigger automatically on hard CUSUM, slippage, drawdown, or C10 structural breaches.
- **Alternatives Considered:** Symmetric manual-only governance (rejected: slow emergency response) or fully autonomous scaling (rejected: unacceptable capital risk).
- **Consequences:** Maximum speed for capital protection paired with deliberate human judgment for risk expansion.

#### `ADR-C18-03` — Separate Mutable Revocation Set Rather Than Short-Lived 5-Minute Certs
- **Context:** Short-lived certificates would require OpenBao to stay on the live trading critical path every few minutes; long-lived certs need instant killability.
- **Decision:** Default 90-day certs verified offline in C09 paired with a lightweight `cert_revocations` table + NATS `tf.certs.updated` + Valkey `tf:c18:rev_epoch` safety net.
- **Alternatives Considered:** 5-minute rolling auto-signed certs (rejected: adds OpenBao availability risk to live hot path).
- **Consequences:** OpenBao outage never disrupts live trading, yet manual or automatic revocation takes effect in `< 100 ms`.

### 9.2 Requests for Comments (`RFC-C18-*`)

#### `RFC-C18-01` — Batch Kernel-Patch Renewal Dossier
- **Proposal:** When a verified bug-fix release bumps `kernel_version` without altering strategy logic (proven by C20 determinism suite producing `0` order diffs on last 30 days of live WAL), allow the operator to review one consolidated diff table and re-sign all affected active deployments in a single TOTP-authenticated ceremony.

#### `RFC-C18-02` — Multi-Horizon Regime-Conditioned Decay Baselines
- **Proposal:** Condition CUSUM `(mu_0, sigma_0)` baselines on [C06 Market Regime](C06_market_regime_engine.md) volatility state so a quiet-market strategy sitting out a high-VIX week does not accumulate false decay signals.

---

## 10. Verification & Acceptance Criteria

### 10.1 Unit & Property Tests
- [ ] Canonical byte encoder test verifies `canonical_signing_bytes().len() == 283`, exact big-endian offsets, and that mutating any single bit in any of the 17 fields fails `verify_strict()`.
- [ ] FSM property test checks all `9 × 9 = 81` state pairs confirming disallowed transitions (e.g., `PAPER_SHADOW -> FULL_LIVE` skipping `MICRO_LIVE`, or `RETIRED -> MICRO_LIVE`) always return `Err(IllegalTransition)`.
- [ ] CUSUM decay unit tests verify `0` alarms when `live_trades < 15`, exact `PROBATION` trip at `S_t >= 4.00`, and exact `DRAIN_ONLY` trip at `S_t >= 6.00` on synthetic drifted return series.
- [ ] Dossier prerequisite test systematically violates each of the 11 hard gates (`shadow_days=9`, `shadow_trades=29`, `slippage=26%`, `wr_drift=9pp`, `corr=0.66`, `cash=19%`, `dsr=0.94`, `pbo=0.11`, `black76_stress_fail`, `causal_prefix_fail`, `segment_unsupported`) and asserts Gate 1 refuses to open in `100%` of cases.

### 10.2 Integration & Contract Tests
- [ ] End-to-end OpenBao Transit signing test mints a real Ed25519 cert via `transit/keys/truefill-cert-signer`, broadcasts `tf.certs.updated`, and confirms C09 authorizes live order within `100 ms`.
- [ ] Revocation test revokes an active cert and confirms C09 blocks the next `Opening` order within `100 ms` while allowing `RiskReducing` exit.
- [ ] Zero-overlap migration test runs `1,000` simulated fills across `Broker_Old` and `Broker_New` and asserts `max_t(used(Old, t) + used(New, t)) <= C_global` with `0` violations.
- [ ] Anti-zombie integration test retires a strategy, confirms `RETIRED_WITH_REASON` row exists in C14, and verifies C17 filters out the same AST hash during discovery.

### 10.3 Benchmarks & Performance Gates
- [ ] Criterion benchmark `bench_c18_cert_cache_authorize` achieves `< 200 ns` p99 (`< 500 ns` p99.9) with `0` heap allocations.
- [ ] End-to-end revocation-to-block latency test measures `< 100 ms` p99 across `100` consecutive revocations.

### 10.4 Chaos & Fault-Injection Gates
- [ ] **C20 Drill 07 (Tampered Cert & DB Row):** Mutates `max_lots` directly in Postgres; verifies C09 rejects order with `InvalidEd25519Signature` and emits C12 P0 alert.
- [ ] **Wind-Down Escalation Drill:** Injects stuck illiquid short leg during `DRAIN_ONLY`; verifies C12 P1 at `75%` deadline and automatic C19 scoped `FLATTEN_ALL` + C12 P0 at `100%`.

### 10.5 Component Definition of Done (DoD)
Aligned to the 8 mandatory gates in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) §5:
- [ ] **Gate 1 (Spec Parity):** All 9 `DeploymentStage` states, 11 Promotion Dossier hard checks, exact 283-byte `TRUEFILL-CERT-V1` offsets (`0..=282` in [SUB-C18-C19](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)), CUSUM/EWMA formulas, 5 Postgres tables (`m0018`), `tf:c18:*` keys, `tf.certs.updated` NATS subject, and `transit/keys/truefill-cert-signer` path match this spec 1:1.
- [ ] **Gate 2 (Code Hygiene):** `cargo fmt --all -- --check` green; `0` `.unwrap()`/`.expect()`/`panic!`/`await_holding_lock`; `SecretString`/`RedactedText` hygiene (`ARCH-10`); structured `tracing` fields (`decision_id`, `client_order_id`, `broker_tag`, `strategy_id`, `mode`).
- [ ] **Gate 3 (Static, Arch & Deny Gates):** `make check` (`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p arch-tests` passing `ARCH-01`, `ARCH-02`, `ARCH-04`, `ARCH-05`, `ARCH-06`, `ARCH-08`, `ARCH-12`, and `cargo deny check`) passes on macOS ARM64 and Linux CI.
- [ ] **Gate 4 (Unit & Property Proofs):** All `2,264` single-bit cert flip tests (`ed25519_dalek::verify_strict`), `9 × 9` FSM guard tests, CUSUM/EWMA worked cases (`S_15 = 5.00`, `S_17 = 6.00`), 11-gate Dossier negatives, and `1,000`-fill migration property test pass `100%`.
- [ ] **Gate 5 (Real-Infra Integration):** `make check-migrations` (`m0018` `up -> down -> up` + `m0020` `tf_autofactory_role` `REVOKE ALL` proof) passes against real PostgreSQL 17, `truefill-redis-safety`, NATS JetStream, and OpenBao Transit Ed25519; `tf-cli certs verify --check-openbao` passes.
- [ ] **Gate 6 (Benchmarks & Zero-Alloc SLAs):** `criterion 0.8` passes `c18_cert_cache_hit` (`< 200 ns` p99, `0` heap allocs via `dhat`) and `< 100 ms` p99 revocation-to-block propagation.
- [ ] **Gate 7 (Docs & OpenAPI Contracts):** `make contracts` (`api-gateway --dump-openapi` + `ui/src/api/schema.d.ts`) produces `0` diff across all 6 `/api/v1/governance/*` endpoints with zero floating-point money fields.
- [ ] **Gate 8 (Solo-Ops & Chaos Readiness):** Prometheus `tf_c18_*` metrics and C12 `P0`/`P1`/`P2` alerts (`T-7d`/`T-1d` expiry, tamper P0, CUSUM probation, `75%`/`100%` drain escalation) are wired; `make chaos` passes Drill 07 + Wind-Down Drill (`exit code 0`), and `make release-gate` is green.

### 10.6 Live Promotions Paper UI Reference Screens (`64` Artboards / `16` Pages)
Rendered full-page scrollable references bundled in [`design/paper/screens/09-live-promotions/`](../design/paper/screens/09-live-promotions/):

![Live Promotions — Full-Page Funnel](../design/paper/screens/09-live-promotions/09-1-live-promotions-full-page-funnel.png)
![Live Promotions — Edge Cases & Slowing Down](../design/paper/screens/09-live-promotions/09-2-live-promotions-edge-cases-slowing-down.png)
![Live Promotions — Empty, First-Time, Loading & Error States](../design/paper/screens/09-live-promotions/09-3-live-promotions-empty-first-time-loading-error.png)
![Live Promotions — Popups, Drawers & Interactions](../design/paper/screens/09-live-promotions/09-4-live-promotions-popups-drawers-interactions.png)

---

## 11. Traversal

- **Previous:** [C17 — Autonomous Alpha Loop](C17_autonomous_alpha_loop.md) | **Next:** [C19 — Fail-Safe Kill Switch](C19_failsafe_kill_switch.md)
- **Deep Recursive Sub-Spec:** [SUB-C18-C19 — Governance Cryptography, Shared-Memory Latch & Flatten Protocol](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)
- **Implementation Plan:** [P2 — C09 Kernel, C18 Certs & C19 Kill (`tf-p2-f6`)](../implementation_plan/phase2/P2_f5_f6_c19_kill_and_c18_certs.md) | [P4 — C05 ML, C06 Regime & C17 AutoFactory (`tf-p4-f5`)](../implementation_plan/phase4/P4_f5_c18_decay_and_hg06.md) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [API & Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md) | [Async Eventing & Jobs](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [Coding Practices](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Perf & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Connected:** [C01 Brokers](C01_broker_gateway_market_data.md) | [C02 OMS](C02_oms_l5_simulator.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C04 Discovery](C04_automated_strategy_discovery.md) | [C08 Ledger](C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C14 Registry](C14_permutation_search_registry.md) | [C16 Constraints](C16_user_constraints_policy_engine.md) | [C17 AutoFactory](C17_autonomous_alpha_loop.md) | [C19 Kill Switch](C19_failsafe_kill_switch.md) | [C20 Chaos](C20_chaos_verification_harness.md) | [UI](UI_operator_command_center.md)

---

## Paper UI Permutation Design Captures

### 09.5 · Live Promotions — Active Live Strategies & Capital Allocation Board

![09.5 · Live Promotions — Active Live Strategies & Capital Allocation Board](../design/paper/screens/09-live-promotions/09-5-live-promotions-active-allocation-board.png)

### 09.6 · Live Promotions — Retired & Decayed Strategies Archive

![09.6 · Live Promotions — Retired & Decayed Strategies Archive](../design/paper/screens/09-live-promotions/09-6-live-promotions-retired-archive.png)
