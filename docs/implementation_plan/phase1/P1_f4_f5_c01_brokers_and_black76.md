# TrueFill Implementation Plan — Phase 1 (`tf-p1-f4`, `tf-p1-f5`): C01 Schema, Black-76, Dhan & Zerodha (`m0008`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p1-f4, tf-p1-f5` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P1_F4["tf-p1-f4\n(Atomic Leaf Beads)"]
  TF_P1_F5["tf-p1-f5\n(Atomic Leaf Beads)"]
  TF_P1_F4 --> TF_P1_F5
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P1_F4 f0
  class TF_P1_F5 f1
```

---
### Feature `tf-p1-f4` — Build C01 Schema, Black-76 Math, OpenBao Auth

#### `tf-p1-f4` — Build C01 Schema, Pricing, Auth Foundation

- **Bead ID:** `tf-p1-f4`
- **Parent:** `tf-p1`
- **Type:** `feature`
- **Estimated Effort:** `~25 min` (`5` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`crates/app-migrations`, `crates/tf-black76`, `crates/tf-brokers`)

##### Objective
Create C01 `m0008` (5 tables), implement `tf-black76` pricing/5 Greeks/hybrid NR+Brent IV solver, build Gatheral SVI arbitrage-free smile + Dealer GEX, wire OpenBao KV v2 TOTP/OAuth session manager (`ZeroizeOnDrop`) with anti-CAPTCHA manual handoff, and verify parity via `proptest` + RFC 6238 tests.

##### Description
Establishes the pure-Rust options-math core (`tf-black76`, zero I/O per `ARCH-01`/`tf-core` rules) and secret-safe broker auth state machine shared by `Dhan=1` (F&O) and `Zerodha=2` (EQ) in Phase 1 and `Fyers=3` (MCX) in Phase 2 (`tf-p2-f7`).

##### Context
Grounded in [`C01_broker_gateway_market_data.md`](../../spec/components/C01_broker_gateway_market_data.md) and [`C01_broker_wire_protocols_and_black76_math.md`](../../spec/subspecs/C01_broker_wire_protocols_and_black76_math.md) §2–§3.

##### Priority
`P0` (Critical path for L5 ingestion, `BACKFILL_SYNTH`, and C03/C04/C07 Greeks).

##### Dependencies
- `tf-p0-f2-t8` (`crates/tf-black76` and `crates/tf-brokers` scaffolded)
- `tf-p1-f1-t1` (`m0007` migration precedes `m0008`)
- `tf-p0-f5-d3` (`HG-03`: OpenBao 2.7.4 root unseal quorum ready)
- `tf-p0-f3-t8` (OpenBao HCL policies committed)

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
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p tf-black76 && cargo test -p tf-brokers auth::tests::`

##### Activity Log
- `2026-12-27`: Feature bead authored with 5 atomic leaves `tf-p1-f4-t1..t5`.

##### Decisions
- Kept `tf-black76` strictly zero-I/O and `#![forbid(unsafe_code)]` for deterministic reuse in C09, C03, and C15 Metal parity tests.

---

#### `tf-p1-f4-t1` — Author C01 `m0008` Broker Migration

- **Bead ID:** `tf-p1-f4-t1`
- **Parent:** `tf-p1-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`crates/app-migrations/src/m0008_tf_brokers_and_instruments.rs`)

##### Objective
Create reversible SeaORM 2.0 migration `m0008_tf_brokers_and_instruments.rs` creating all 5 C01 tables (`broker_accounts`, `instrument_master`, `broker_token_map`, `reconciliation_diffs`, `broker_health_events`) with strict `CHECK` constraints.

##### Description
Register `m0008_tf_brokers_and_instruments` at `// FACTORY_ANCHOR:migration_mods` and `// FACTORY_ANCHOR:migration_list`. Enforce `broker_id IN (1,2,3,255)` (`1=Dhan` F&O, `2=Zerodha` EQ, `3=Fyers` MCX, `255=Sim`), `vault_secret_path LIKE 'secret/truefill/broker/brokers/%'` (zero plaintext credential columns), all 9 `diff_kind` values in `reconciliation_diffs`, `idx_inst_chain`, and `idx_recon_open`. Implement `down()` dropping tables in reverse FK order.

##### Context
Matches `C01_broker_gateway_market_data.md` L430–L460 and `DATABASE_AND_SCHEMA_DESIGN.md` §2.2 verbatim.

##### Priority
`P0` (Required by C01 master upsert, auth metadata, and 9-kind reconciler).

##### Dependencies
- `tf-p1-f1-t1` (`m0007` completed)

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
- [ ] **Single Machine Verifier:** `make check-migrations && psql "$DATABASE_URL" -Atc "SELECT count(*) FROM information_schema.tables WHERE table_schema='public' AND table_name IN ('broker_accounts','instrument_master','broker_token_map','reconciliation_diffs','broker_health_events')" | grep -qx 5`

##### Activity Log
- `2026-12-27`: Task authored with exact 5-table C01 schema.

##### Decisions
- Enforced `vault_secret_path` prefix check at DB level so raw secrets cannot enter `broker_accounts`.

---

#### `tf-p1-f4-t2` — Implement `tf-black76` Pricing, Hybrid IV

- **Bead ID:** `tf-p1-f4-t2`
- **Parent:** `tf-p1-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`crates/tf-black76/src/pricing.rs`, `crates/tf-black76/src/iv_solver.rs`)

##### Objective
Implement Black-76 (`ACT/365F`) option pricing, all 5 analytical Greeks (`delta`, `gamma`, `vega`, `theta`, `vanna`/`charm` companion helper), Cody standard normal CDF, and hybrid Newton-Raphson + Brent implied-volatility solver inside `crates/tf-black76`.

##### Description
Use `T = (dt_sec / 31_536_000.0).max(1e-8)` and risk-free rate `r` sourced from C10 (default `0.068`). Price Call/Put off synchronous futures `F > 0` with `D = exp(-r * T)`. Return typed `Result<f64, Black76Error>` (zero `NaN` propagation, zero panics) for prices violating intrinsic bounds. In `iv_solver.rs`, start Newton-Raphson from Brenner-Subrahmanyam seed, switching automatically to bracketed Brent (`[1e-4, 5.0]`) when `|vega| < 1e-10` or iteration diverges, converging to `1e-8` price tolerance within `64` iterations.

##### Context
Exact formulas specified in `C01_broker_wire_protocols_and_black76_math.md` §3.1. Supports statistical/IV outputs; execution prices round back to `Price(i64)`.

##### Priority
`P0` (Required for option chain Greeks, SVI smile fitting, and `BACKFILL_SYNTH`).

##### Dependencies
- `tf-p0-f2-t8` (`crates/tf-black76` scaffolded)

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-black76 pricing::tests:: iv_solver::tests::`

##### Activity Log
- `2026-12-27`: Task authored with exact hybrid NR+Brent convergence guards.

##### Decisions
- Clamped minimum `T` to `1e-8` years so expiry-day `15:29 IST` ticks produce finite Greeks without divide-by-zero.

---

#### `tf-p1-f4-t3` — Implement Gatheral SVI, Dealer GEX

- **Bead ID:** `tf-p1-f4-t3`
- **Parent:** `tf-p1-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`crates/tf-black76/src/svi.rs`, `crates/tf-black76/src/gex.rs`)

##### Objective
Implement raw Gatheral SVI volatility smile calibration (`a, b, rho, m, sigma`) with Durrleman no-butterfly-arbitrage penalty and net Dealer Gamma Exposure (`GEX`) computation per strike and expiry inside `crates/tf-black76`.

##### Description
Fit total implied variance `w(k) = a + b * (rho * (k - m) + sqrt((k - m)^2 + sigma^2))` over log-moneyness `k = ln(K / F)` weighted by inverse bid-ask spread / vega. Enforce hard parameter bounds (`b >= 0`, `|rho| < 1`, `sigma > 0`, `a + b * sigma * sqrt(1 - rho^2) >= 0`) and reject fits failing Durrleman `g(k) >= 0` across sampled `k`. Compute Dealer `GEX(K) = sign * gamma * OI * lot_size * F^2 * 0.01` per strike plus zero-gamma flip interpolation for C06 regime and UI option-chain overlay.

##### Context
Powers `BACKFILL_SYNTH = 3` arbitrage-free option prices and C06 GEX regime signals.

##### Priority
`P1` (Required by C13 Gold option chain and C01 synthetic backfill).

##### Dependencies
- `tf-p1-f4-t2` (Black-76 pricing, gamma, and IV solver)

##### Predecessors
- `tf-p1-f4-t2`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-black76 svi::tests:: gex::tests::`

##### Activity Log
- `2026-12-27`: Task authored with Durrleman no-arbitrage enforcement.

##### Decisions
- Rejected invalid butterfly smiles with `SviError::ArbitrageViolation` rather than clamping `w(k)` post-hoc.

---

#### `tf-p1-f4-t4` — Build OpenBao TOTP, OAuth Manager

- **Bead ID:** `tf-p1-f4-t4`
- **Parent:** `tf-p1-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`crates/tf-brokers/src/auth/mod.rs`, `crates/tf-brokers/src/auth/totp.rs`)

##### Objective
Implement OpenBao KV v2 broker credential loader (reusing `app_core::SecretString`, `ZeroizeOnDrop`), RFC 6238 TOTP generator (`totp-rs 6.0.0`) with `< 3 s` boundary sleep guard, `24 h` session persistence (`secret/truefill/broker/sessions/{id}`), and strict anti-CAPTCHA `ManualAuthRequired` transition.

##### Description
Fetch credentials exclusively from OpenBao `secret/data/truefill/broker/brokers/{broker_account_id}` via `app-secrets`. In `totp.rs`, compute `rem = 30 - (utc_sec % 30)`; if `rem < TF_BROKER_TOTP_MIN_REMAINING_SEC` (default `3 s`), sleep `(rem + 1) s` before generating HMAC-SHA1 6-digit OTP via `totp-rs 6.0.0` wrapped in `app_core::SecretString`. Route all auth HTTP traffic through Envoy (`egress:3128`, `TF_EGRESS_PROXY_URL`, `app_pools::validate_external_url_with_proxy`). Upon detecting Cloudflare/Turnstile/reCAPTCHA HTML markers, HTTP `403`, or `2` failed attempts (`TF_BROKER_AUTH_MAX_AUTO_RETRIES`), perform `0` further retries, mark `ManualAuthRequired` (`OFFLINE`), and emit C12 `P0` alert containing the one-click UI OAuth URL (`POST /api/v1/brokers/{id}/manual-auth`).

##### Context
Exact state machine from `C01_broker_wire_protocols_and_black76_math.md` §2 and `ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md` Updater #12.

##### Priority
`P0` (Required for automated `08:30–08:45 IST` broker login and safe manual handoff).

##### Dependencies
- `tf-p1-f4-t1` (`broker_accounts` schema)
- `tf-p1-f3-t3` (C12 P0 alert hook for `ManualAuthRequired`)
- `tf-p0-f5-d3` (`HG-03`: OpenBao 2.7.4 KV v2 ready)

##### Predecessors
- `tf-p1-f4-t1`, `tf-p1-f3-t3`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers auth::tests::anti_captcha_zero_retry_handoff`

##### Activity Log
- `2026-12-27`: Task authored strictly enforcing anti-CAPTCHA manual handoff.

##### Decisions
- Wrapped TOTP seeds, OTPs, passwords, and session tokens in `zeroize::ZeroizeOnDrop` (`SecretString`) with redacted `Debug` impls.

---

#### `tf-p1-f4-t5` — Add Black-76 `proptest`, TOTP Vectors

- **Bead ID:** `tf-p1-f4-t5`
- **Parent:** `tf-p1-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`crates/tf-black76/tests/parity_proptest.rs`, `crates/tf-brokers/tests/rfc6238_vectors.rs`)

##### Objective
Add `proptest` verifying Black-76 put-call parity within `1 tick` (`₹0.05` = `500` `1e-4`), IV round-trip accuracy (`<= 1e-6`), and SVI arbitrage checks across `10_000` random contracts, plus official RFC 6238 SHA-1 TOTP test vectors.

##### Description
Configure `ProptestConfig::with_cases(10_000)` spanning `F in [50.0, 100_000.0]`, `K / F in [0.6, 1.5]`, `T in [1/365, 1.0]`, `r in [0.0, 0.12]`, `sigma in [0.05, 1.50]`. Assert `|C - P - D * (F - K)| <= 0.05`, `|solve_iv(price(sigma)) - sigma| <= 1e-6`, and zero `NaN`/`Inf` outputs. Assert exact 6-digit RFC 6238 Appendix B test vectors (`t = 59, 1_111_111_109, 1_111_111_111, 1_234_567_890, 2_000_000_000`) plus `< 3 s` boundary sleep trigger at `utc_sec = 28` and `59`.

##### Context
Supplies Phase 1 exit gate evidence for EG-P1-4 (`10_000` contracts parity within `1 tick`).

##### Priority
`P0` (Exit gate proof for Feature `tf-p1-f4`).

##### Dependencies
- `tf-p1-f4-t2` (Black-76 pricing + IV solver)
- `tf-p1-f4-t3` (SVI + GEX)
- `tf-p1-f4-t4` (TOTP module)

##### Predecessors
- `tf-p1-f4-t2`, `tf-p1-f4-t3`, `tf-p1-f4-t4`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-black76 --test parity_proptest && cargo test -p tf-brokers --test rfc6238_vectors`

##### Activity Log
- `2026-12-27`: Task authored with exact `10_000`-case `proptest` config and RFC 6238 vectors.

##### Decisions
- Pinned deterministic `proptest` regression seed file in crate tests for reproducible CI checks.

---

---

### Feature `tf-p1-f5` — Build Dhan, Zerodha Decoders, L5 Ingestor

#### `tf-p1-f5` — Build Dhan, Zerodha L5 Ingestion

- **Bead ID:** `tf-p1-f5`
- **Parent:** `tf-p1`
- **Type:** `feature`
- **Estimated Effort:** `~30 min` (`6` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`crates/tf-brokers`, `services/market-ingestor`, `services/api-gateway`)

##### Objective
Implement zero-allocation Dhan binary v2 and Zerodha Kite v3 decoders writing directly into 256-byte `TickL5` slots, multi-broker L5 aggregator with `50 ms` dedup and `BACKFILL_SYNTH`, `15–30 s` REST reconciler (9 diff kinds), `services/market-ingestor` binary, and external ref-counted `WSS /ws/v1/market-data` proxy.

##### Description
Phase 1 connects real L5 feeds from `Dhan=1` (F&O, Little-Endian) and `Zerodha=2` (EQ, Big-Endian) plus the `LiveBrokerAccountState` funds/holdings trait contract (`15 s` poll, `<= 5 s` pre-order freshness, `> 30 s` fail-closed `BlockReason::StaleBrokerCapital`). The 3rd segment-locked broker (`Fyers=3`, MCX Commodities) and full `LiveBrokerAccountState` fetcher land in Phase 2 (`tf-p2-f7`). AngelOne & Upstox are pruned. Every hot-path decoder uses fixed-endian slice reads with `0` heap allocations (`dhat` proven `< 20 µs` p99).

##### Context
Grounded in [`C01_broker_wire_protocols_and_black76_math.md`](../../spec/subspecs/C01_broker_wire_protocols_and_black76_math.md) §1.1–§1.4 and [`C01_broker_gateway_market_data.md`](../../spec/components/C01_broker_gateway_market_data.md).

##### Priority
`P0` (Required for EG-P1-1 live 5-session tick capture and EG-P1-3 `< 20 µs` decode SLA).

##### Dependencies
- `tf-p1-f1-t4` (`Arc<RulesSnapshot>` loaded into `market-ingestor`)
- `tf-p1-f4-t1` (`broker_token_map` and `reconciliation_diffs` tables)
- `tf-p1-f4-t3` (SVI/Black-76 powering `BACKFILL_SYNTH`)
- `tf-p1-f4-t4` (OpenBao session manager)

##### Predecessors
- `tf-p1-f4`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers adapters::dhan:: adapters::zerodha:: aggregator:: recon::`

##### Activity Log
- `2026-12-27`: Feature bead authored with 6 atomic leaves `tf-p1-f5-t1..t6`.

##### Decisions
- Used `from_le_bytes`/`from_be_bytes` with explicit bounds checks instead of `unsafe` pointer casting to preserve `#![forbid(unsafe_code)]`.

---

#### `tf-p1-f5-t1` — Implement Dhan Binary v2 Decoder

- **Bead ID:** `tf-p1-f5-t1`
- **Parent:** `tf-p1-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`crates/tf-brokers/src/adapters/dhan.rs`)

##### Objective
Implement zero-allocation Little-Endian Dhan HQ v2 WebSocket decoder for `code = 8` Full Mode (`162 B`) and `code = 41/51` 20-Depth Mode (`332 B`, top-5 slice) writing straight into `&mut TickL5`.

##### Description
Validate exact frame length before slicing (`162` for `code = 8`; `332` for `code = 41/51`; `50` invokes disconnect handler). Map `(exch_seg, security_id)` via `FxHashMap<(u8, u32), InstrumentKey>`. Reject non-finite or `ltp <= 0.0` frames to bad-tick quarantine (`tf_broker_decode_errors_total`). Scale `f32`/`f64` wire prices via `(val as f64 * 10_000.0).round() as i64`, skip levels `5..19` in O(1) for 20-depth packets, and stamp `broker_id = BrokerId::Dhan (1)` and `provenance = LIVE_REAL (1)`.

##### Context
Exact byte-offset table defined in `C01_broker_wire_protocols_and_black76_math.md` §1.3.

##### Priority
`P0` (Broker 1 hot-path feed adapter).

##### Dependencies
- `tf-p0-f2-t8` (`TickL5` 256 B `align(128)` type in `tf-core`)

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers adapters::dhan::tests::decode_full_162_and_depth_332_zero_alloc`

##### Activity Log
- `2026-12-27`: Task authored with exact Dhan v2 byte offsets.

##### Decisions
- Verified zero steady-state allocations on golden `162 B` and `332 B` fixtures using a counting allocator test harness.

---

#### `tf-p1-f5-t2` — Implement Zerodha Kite v3 Decoder

- **Bead ID:** `tf-p1-f5-t2`
- **Parent:** `tf-p1-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`crates/tf-brokers/src/adapters/zerodha.rs`)

##### Objective
Implement zero-allocation Big-Endian packed Zerodha Kite v3 WebSocket decoder handling multi-packet frames (`184 B` Full, `44 B` Quote, `8 B` LTP, `<= 1 B` heartbeat) writing directly into `&mut TickL5`.

##### Description
Parse `packet_count: u16 BE` at bytes `0..2`, loop verifying `cursor + pkt_len <= frame.len()`, ignore `<= 1 B` keepalive frames, and decode `184 B` Full Mode fields with `from_be_bytes`. Use `checked_mul(100)` for EQ/FNO/MCX paise -> `1e-4` INR scaling (divisor `1` for CDS currency tokens already at `1e-4`). Map `instrument_token` via `FxHashMap<u32, InstrumentKey>`, populate `bids[0..5]` (`64..124`) and `asks[0..5]` (`124..184`), and stamp `broker_id = BrokerId::Zerodha (2)` and `provenance = LIVE_REAL (1)`.

##### Context
Exact byte-offset table and overflow proof defined in `C01_broker_wire_protocols_and_black76_math.md` §1.4.

##### Priority
`P0` (Broker 2 hot-path feed adapter).

##### Dependencies
- `tf-p0-f2-t8` (`TickL5` 256 B `align(128)` type in `tf-core`)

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers adapters::zerodha::tests::decode_be_packed_184_and_cds_scale`

##### Activity Log
- `2026-12-27`: Task authored with exact Zerodha BE packed framing rules.

##### Decisions
- Used `checked_mul(100)` rather than wrapping multiply so corrupt wire integers quarantine instead of silently wrapping.

---

#### `tf-p1-f5-t3` — Build Multi-Broker L5 Aggregator

- **Bead ID:** `tf-p1-f5-t3`
- **Parent:** `tf-p1-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`crates/tf-brokers/src/aggregator.rs`)

##### Objective
Implement the multi-broker L5 aggregator performing `50 ms` cross-broker deduplication, stale-feed failover, crossed/outlier flag annotation, monotonic per-instrument `seq_no` assignment, and `BACKFILL_SYNTH` gap synthesis via `tf-black76`.

##### Description
Deduplicate identical `(instrument_key, ltp, volume, oi, bids[0], asks[0])` ticks arriving from Dhan and Zerodha within a `50 ms` window, keeping the lowest `exchange_ts_ns` (or healthiest broker score on tie). Set `FLAG_CROSSED` (`0x0001`), `FLAG_OUTLIER` (`0x0002`), `FLAG_PARTIAL_L5` (`0x0004`), or `FLAG_CLOCK_SKEW` (`0x0008`). Maintain per-instrument last-seen timestamps; emit `health_score` decay on silence `> 2 s` and route gap synthesis requests through `tf-black76` SVI marked strictly `Provenance::BACKFILL_SYNTH (3)`.

##### Context
Enforces canonical provenance ranking `LIVE_REAL (1) > HIST_REAL (2) > BACKFILL_SYNTH (3) > FULL_SYNTH (4)` across downstream C09 and C13 consumers.

##### Priority
`P0` (Eliminates duplicate ticks and single-broker outage blind spots).

##### Dependencies
- `tf-p1-f5-t1` (Dhan decoder)
- `tf-p1-f5-t2` (Zerodha decoder)
- `tf-p1-f4-t3` (SVI smile for `BACKFILL_SYNTH`)

##### Predecessors
- `tf-p1-f5-t1`, `tf-p1-f5-t2`, `tf-p1-f4-t3`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers aggregator::tests::dedup_50ms_failover_and_backfill_synth`

##### Activity Log
- `2026-12-27`: Task authored with exact `50 ms` dedup window and `TickL5` bitmask flags.

##### Decisions
- Never let `BACKFILL_SYNTH` overwrite an existing `LIVE_REAL` or `HIST_REAL` slot.

---

#### `tf-p1-f5-t4` — Implement Nine-Kind REST Reconciler

- **Bead ID:** `tf-p1-f5-t4`
- **Parent:** `tf-p1-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`crates/tf-brokers/src/recon.rs`)

##### Objective
Implement the `15–30 s` (`TF_BROKER_RECON_INTERVAL_SEC`, default `20 s`) broker REST reconciler detecting all 9 `reconciliation_diffs` kinds with `5 s` in-flight grace and zero silent overwrites of local state.

##### Description
Poll broker orders, trades, positions, holdings (including CNC holdings for short-delivery prevention), and live funds/margins (`LiveBrokerAccountState`: `15 s` poll, `<= 5 s` pre-order freshness, `> 30 s` fail-closed `BlockReason::StaleBrokerCapital`) through Envoy proxy using `app-resilience` read-only retry guards. Skip local orders younger than `TF_BROKER_RECON_INFLIGHT_GRACE_MS` (`5_000 ms`) to prevent false `GHOST_LOCAL_ORDER` flags. Classify diffs across all 9 canonical kinds: `MISSED_WS_FILL`, `MISSED_WS_REJECT_OR_CANCEL`, `GHOST_LOCAL_ORDER`, `EXTERNAL_MANUAL_ORDER` (missing valid 18-char `TF{L|P|B|O}` `broker_tag`), `BROKER_AUTO_SQOFF`, `POSITION_QTY_DRIFT`, `POSITION_AVG_PRICE_DRIFT`, `MARGIN_MISMATCH`, and `HOLDINGS_CORPORATE_DRIFT`. Persist to `reconciliation_diffs` and route `P0` alerts (`GHOST_LOCAL_ORDER`, `EXTERNAL_MANUAL_ORDER`, `POSITION_QTY_DRIFT`) to C12.

##### Context
Exact 9-kind `CHECK` constraint from `C01_broker_gateway_market_data.md` L440–L444.

##### Priority
`P0` (Safety detector for manual mobile-app trades and dropped WS fills).

##### Dependencies
- `tf-p1-f4-t1` (`reconciliation_diffs` table)
- `tf-p1-f4-t4` (OpenBao session tokens)
- `tf-p1-f3-t3` (C12 alert emitter)

##### Predecessors
- `tf-p1-f4-t4`, `tf-p1-f3-t3`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers recon::tests::all_nine_diff_kinds_and_5s_grace`

##### Activity Log
- `2026-12-27`: Task authored covering all 9 canonical diff kinds.

##### Decisions
- Never auto-overwrite local position state on `EXTERNAL_MANUAL_ORDER`; persist `OPEN` diff and emit `P0` alert.

---

#### `tf-p1-f5-t5` — Wire `services/market-ingestor` Binary

- **Bead ID:** `tf-p1-f5-t5`
- **Parent:** `tf-p1-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`services/market-ingestor/src/main.rs`)

##### Objective
Implement the `tf-market-ingestor` production binary wiring `bootstrap_service_config`, `shutdown_signal`, OpenBao sessions, Dhan + Zerodha WebSocket loops, L5 aggregator, NATS Core `tf.ticks.l5.*` publishing, and `TF_TICKS_LIVE` mirror.

##### Description
Reuse scaffold `app-config::bootstrap_service_config`, `app-http::shutdown_signal`, `app-telemetry`, and `app-pools` (`ARCH-05`). Enforce `host_session_locks` pre-flight fencing (`RACE-19`, `ARCH-13`) before opening any broker WebSocket, refusing boot into `STANDBY_LOCKED` on stale `lock_epoch`. Subscribe solely to C22 `ActiveUniverseSnapshot` (`tf.screener.universe_updated` / Valkey `tf:screener:universe:active`, `ARCH-13`) for dynamic symbol subscription sets (honoring `max_ws_symbols` and hard-pinned `OPEN_POS`/`LIVE_CERT`/`SHADOW_SLOT`). Load `Arc<RulesSnapshot>` and `broker_token_map` at boot. Spawn dedicated per-broker WS tasks (`tokio-tungstenite 0.30.0`) routing through Envoy (`egress:3128`, `app_pools::validate_external_url_with_proxy`), feeding the L5 aggregator over bounded `rtrb 0.3.1` `SpscRing128` rings (zero locks across `.await`). Publish 256-byte `TickL5` payloads to NATS Core `tf.ticks.l5.{ex}.{und}.{key}` (`< 1 ms`), mirror to `TF_TICKS_LIVE` JetStream, and publish broker health telemetry on NATS `tf.broker.health.{broker_account_id}` while updating Valkey metadata `tf:broker:session:{broker_account_id}` and `tf:broker:ratelimit:*`. Exit with `ExitCode::from(78)` on fatal config errors and drain all pending ring frames on `shutdown_signal`.

##### Context
Matches `NAMING_AND_TOPOLOGY_REGISTRY.md` (`tf-market-ingestor`, Prod Bin 2/9) and `ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md` §2.2.

##### Priority
`P0` (Runs the 5 consecutive live sessions required for EG-P1-1).

##### Dependencies
- `tf-p1-f5-t3` (L5 aggregator)
- `tf-p1-f5-t4` (REST reconciler)
- `tf-p1-f1-t4` (`Arc<RulesSnapshot>`)
- `tf-p0-f5-d3` (NATS 2.15 Core + JetStream)

##### Predecessors
- `tf-p1-f5-t3`, `tf-p1-f5-t4`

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
- [ ] **Single Machine Verifier:** `cargo build -p tf-market-ingestor && cargo test -p tf-market-ingestor`

##### Activity Log
- `2026-12-27`: Task authored with exact scaffold `bootstrap_service_config` and `shutdown_signal` lifecycle hooks.
- `2026-12-28`: Wired C22 `ActiveUniverseSnapshot` subscription boundary (`ARCH-13`) and `host_session_locks` startup fencing (`RACE-19`).

##### Decisions
- Returned `ExitCode::from(78)` (`EX_CONFIG`) on boot failure instead of calling `std::process::exit`.

---

#### `tf-p1-f5-t6` — Build Ref-Counted `WSS /ws/v1/market-data` Proxy

- **Bead ID:** `tf-p1-f5-t6`
- **Parent:** `tf-p1-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`services/api-gateway/src/ws/market_data.rs`)

##### Objective
Implement authenticated external WebSocket proxy `GET /ws/v1/market-data` with reference-counted `tf.broker.sub.{add|remove}` fan-out, `100 ms` per-instrument conflation, and bounded `1_024`-frame drop-oldest queues.

##### Description
Authenticate external clients (e.g., Python research notebooks) via scoped `app-auth` bearer tokens. Maintain a lock-free/RwLock-free subscription counter map per `InstrumentKey(u64)`: publish `tf.broker.sub.add` on `0 -> 1` transition and `tf.broker.sub.remove` on `1 -> 0` (including abrupt socket drop cleanup in `Drop`/exit path). Conflate incoming `tf.ticks.l5.*` messages per `InstrumentKey` emitting only the newest frame every `100 ms` into a bounded `1_024`-frame channel with drop-oldest eviction so slow external clients never backpressure NATS or `market-ingestor`.

##### Context
Matches `API_DESIGN_AND_CONTRACTS.md` §2.2 and `ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md` §2.4.

##### Priority
`P1` (Provides safe external read-only market-data streaming without exposing broker credentials).

##### Dependencies
- `tf-p1-f5-t5` (`tf.ticks.l5.*` publisher)
- `tf-p1-f8-t2` (Scoped bearer auth middleware)

##### Predecessors
- `tf-p1-f5-t5`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-api-gateway ws::market_data::tests::refcount_and_slow_consumer_drop`

##### Activity Log
- `2026-12-27`: Task authored with exact `100 ms` conflation and `1_024` queue ceiling.

##### Decisions
- Enforced drop-oldest eviction on slow external clients so one stalled consumer cannot affect sibling clients or `market-ingestor`.

---

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P1_f6_f7_c13_lakehouse_and_updaters](P1_f6_f7_c13_lakehouse_and_updaters.md) | [P1_f8_f9_api_gateway_and_ui1](P1_f8_f9_api_gateway_and_ui1.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
