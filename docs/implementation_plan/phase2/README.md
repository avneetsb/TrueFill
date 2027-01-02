# Phase 2 — Deterministic Core, Safe Execution, Governance & 20-Drill Chaos Exam (`tf-p2`)

[Plan Index](../README.md) | [Dependency Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Repository Root](../../README.md) | [Development Lifecycle](../../lifecycle/DEVELOPMENT_LIFECYCLE.md)

**Child Implementation Plan Files:**
1. [P2_f1_c02_oms_and_l5_sim.md](P2_f1_c02_oms_and_l5_sim.md) — `tf-p2-f1` (C02 OMS & L5 Sim)
2. [P2_f2_f3_c03_rms_and_c16_policy.md](P2_f2_f3_c03_rms_and_c16_policy.md) — `tf-p2-f2` (C03 RMS, SPAN & Charges), `tf-p2-f3` (C16 User Constraints & Anti-Tilt)
3. [P2_f4_c09_deterministic_kernel.md](P2_f4_c09_deterministic_kernel.md) — `tf-p2-f4` (C09 Deterministic Kernel & WAL)
4. [P2_f5_f6_c19_kill_and_c18_certs.md](P2_f5_f6_c19_kill_and_c18_certs.md) — `tf-p2-f5` (C19 Kill Switch & `tf-watchdog`), `tf-p2-f6` (C18 Ed25519 Promotion Certs)
5. [P2_f7_f10_f11_brokers345_ui2_gates.md](P2_f7_f10_f11_brokers345_ui2_gates.md) — `tf-p2-f7` (Fyers MCX `BrokerId=3`, `LiveBrokerAccountState`, prior `ADR-C16-04` 1-symbol lock superseded by `tf-p2-f13-t6` Top-20 `RACE-26`, SEBI pre-trade compliance), `tf-p2-f10` (UI v2 Safety Cockpit), `tf-p2-f11` (`HG-04` / `HG-05` Human Gates)
6. [P2_f8_f9_c20_chaos_12_drills.md](P2_f8_f9_c20_chaos_12_drills.md) — `tf-p2-f8` (C20 Chaos Harness), `tf-p2-f9` (14 Nightmare Drills: `D01..D14`)
7. [P2_f12_execution_hardening_and_chaos_d15_d18.md](P2_f12_execution_hardening_and_chaos_d15_d18.md) — `tf-p2-f12` (Execution Hardening: `MPP`, `Disaster SL-L`, `RACE-21/22`, Chase Ladder, `OTR 35:1`, Reconnect/NTP, Slippage Breaker, Cloud Dead-Man, Drills `D15..D18`, `cargo-mutants`, WAL Sanitizer)
8. [P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md](P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md) — `tf-p2-f13` (`m0024` Part 2 -> **`18` migrations / `120` tables**, `08:45 IST` `RACE-25`, `IntradayMisOrder` + **`ARCH-14`** banning automated `NRML`/`CNC`/overnight & manual order endpoints, SEBI+broker short margin, zero-CAS & `15:05/15:00/22:55 IST` auto-flat, Top-20 `RACE-26`, unified `<10/s` `OTR 35:1` 80% 3-strike rate-limit simulator, Drills `D19..D20` **`20/20`**)

---

## 1. Phase 2 Bead Dependency DAG (`tf-p2-f1`..`tf-p2-f13`)

```mermaid
flowchart TB
  P1["tf-p1 (Phase 1 Exit)\nRules Rules, C11 Jobs, C12 Alerts,\nBroker Dhan+Zerodha, C13 Lakehouse"]

  subgraph T2A["Track 2A: Risk & Policy (m0012)"]
    F2["tf-p2-f2: C03 RMS & SPAN\n(6 tasks: m0012, quick-xml .spn,\n16-scen SPAN, 50:50, 7x3, i128)"]
    F3["tf-p2-f3: C16 Policy Engine\n(5 tasks: m0012, PolicySet,\n<5us table, Anti-Tilt, dry-run)"]
  end

  subgraph T2B["Track 2B: OMS & L5 Sim (m0011)"]
    F1["tf-p2-f1: C02 OMS & L5 Sim\n(7 tasks: m0011 T-1..T+3, 11-state,\n18-char tag, STP, HMAC, >=1.5M/s)"]
  end

  subgraph T2C["Track 2C: Kernel, Kill & Certs (m0013, m0018)"]
    F5["tf-p2-f5: C19 Kill & Watchdog\n(7 tasks: tf-shm 384B, m0013,\n9-cell quorum, FLATTEN_ALL, OOB)"]
    F6["tf-p2-f6: C18 Promotion Certs\n(5 tasks: m0018, 283B Ed25519,\n<200ns CertCache, matrix APIs)"]
    F4["tf-p2-f4: C09 Deterministic Kernel\n(7 tasks: m0013, 10-stage step,\nARCH-08, TFWL WAL, 4x rtrb, bisect)"]
  end

  subgraph T2D["Track 2D: Fyers MCX, Live Capital, Chaos & UI v2 (m0020)"]
    F7["tf-p2-f7: Fyers MCX & Guards\n(4 tasks: Fyers MCX, LiveCapital,\nPrior 1-Sym Lock superseded by F13, SEBI)"]
    F8["tf-p2-f8: C20 Chaos Harness\n(3 tasks: m0020, loopback guard,\ntf-chaos-runner, ARCH-03)"]
    F9["tf-p2-f9: 14 Nightmare Drills\n(13 tasks: t01..t13 covering\nD01..D14 incl. RACE-19/20)"]
    F12["tf-p2-f12: Exec Hardening\n(11 tasks: MPP, SL-L, OTR 35:1,\nD15..D18, mutants, sanitizer)"]
    F13["tf-p2-f13: MIS/Top-20/Limits\n(8 tasks: m0024p2, ARCH-14, CAS,\nRACE-25/26, D19..D20 20/20)"]
    F10["tf-p2-f10: UI v2 Safety Cockpit\n(4 tasks: Sticky Kill Header,\nApprovals, Risk/Rules, Promotions)"]
    F11["tf-p2-f11: Phase 2 Human Gates\n(2 decisions: HG-04 1-lot live,\nHG-05 Phase 2 sign-off)"]
  end

  P1 --> F1 & F2 & F3 & F5 & F6 & F7 & F8
  F2 --> F3
  F1 --> F4
  F2 --> F4
  F3 --> F4
  F5 --> F4
  F6 --> F4
  F4 --> F9
  F7 --> F9
  F8 --> F9
  F9 --> F12
  F12 --> F13
  F4 --> F10
  F5 --> F10
  F6 --> F10
  F13 --> F11
  F10 --> F11

  classDef ext fill:#dbeafe,stroke:#1d4ed8,stroke-width:2px,color:#1e3a8a
  classDef core fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef safe fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef gov fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef chaos fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef gate fill:#0f172a,stroke:#be123c,stroke-width:2px,color:#f8fafc

  class P1 ext
  class F1,F2,F3,F4,F7 core
  class F5 safe
  class F6,F10 gov
  class F8,F9 chaos
  class F11 gate
```

---

## 2. Phase 2 Quantitative Exit Gates

Zero real-money orders are permitted outside `tf-p2-f11-d1` (`HG-04`, 1-lot manual reconciliation) until every quantitative gate below exits `100%` green:

| Gate ID | Exit Requirement | Exact Target Threshold | Primary Verification Command |
|---|---|---|---|
| **P2-G1** | Bit-Exact Determinism Proof | `Backtest == Paper == WAL Replay` on `5_000_000`-event fixture: identical BLAKE3 `state_hash`, `0 paise` PnL delta across `10` replays | `cargo test -p tf-kernel --test determinism_5m -- --ignored` |
| **P2-G2** | Hot-Path Latency Budget (Cluster 2B) | `< 36.21 µs` p99 total signal-to-dispatch (`C19 < 10 ns`, `C09+C02 < 10 µs`, `C16 < 5 µs`, `C03 < 20 µs`, `C18 < 200 ns`, `C08 SPSC < 1 µs`); `0` heap allocs/`TickL5` | `cargo bench -p tf-kernel -- kernel_full_dispatch` |
| **P2-G3** | L5 Simulator Throughput | `>= 1,500,000 ticks/sec` single Apple Silicon P-core on 5M-tick Gold dataset | `cargo bench -p tf-oms -- l5_sim_throughput_5m` |
| **P2-G4** | Statutory Cost & SPAN Parity | C03 `i128 -> Paise` charges match 3-broker (`Dhan`, `Zerodha`, `Fyers`) contract notes within `±₹0.05` (`±5 paise`); local SPAN within `±5.0%` median vs live broker margin | `cargo test -p tf-rms --test charges_golden_3brokers` |
| **P2-G5** | **20/20 Nightmare Chaos Exam (`C20`)** | All **`20/20`** drills PASS (`ci_exit_code == 0`, `< 240 s` runtime, `0` duplicate orders, `0` unhedged shorts, `tf-watchdog` cancels `< 5 s`, WAL recovers `< 3 s`, fail-closed reboot, `D13` `RACE-19` host-lock conflict + `> 30 s` `StaleBrokerCapital` fail-closed, `D14` `RACE-20` `256 GB` `<= 125 GB` cap prune + pinned guard, `D15..D18` blackout/SL-L/chase/OTR/MPP/WS-failover/bad-RL-reject, `D19..D20` `RACE-25/26` stale `08:45 IST` / Top-20 / expiry `+2%` ELM / CAS lockout / `15:05/15:00/22:55 IST` auto-flat / `80%` 3-strike `<10/s`); Drill 12 validates `oms_fills.is_virtual_netting` contract (full `m0019` `SQLSTATE 23514` re-executes in `tf-p4-f9`) | `make chaos` (`tf-chaos-runner --all-drills --seed 20261229`) |
| **P2-G6** | 1-Lot Micro-Live Reconciliation (`HG-04`) | Manual 1-lot trade executed via signed 283-byte OpenBao Ed25519 `PromotionCert` matches real broker contract note within `±₹0.05` (`±5 paise`) | `tf-cli certs verify --check-openbao && tf-cli status --mode live` |
| **P2-G7** | Architecture & Scaffold Hygiene | **`ARCH-01..ARCH-14`** green (`ARCH-14` intraday `MIS`-only & zero-manual-trade), `make check-migrations` (`m0007..m0024`, `18` migrations / `120` tables `up -> down -> up`), `make contracts` (`0` drift), `make ui-check` green | `make check && make check-migrations && make contracts && make ui-check` |

---

## 3. Phase 2 Bead Summary Inventory (96 Total Beads)

| Feature ID | File | Component(s) | Leaves | Decisions | Feature Total |
|---|---|---|---:|---:|---:|
| `tf-p2` | `README.md` | Phase 2 Epic | `0` | `0` | `1` |
| `tf-p2-f1` | `P2_f1_c02_oms_and_l5_sim.md` | C02 OMS & L5 Sim (`m0011`) | `7` | `0` | `8` |
| `tf-p2-f2` | `P2_f2_f3_c03_rms_and_c16_policy.md` | C03 Indian RMS & SPAN (`m0012`) | `6` | `0` | `7` |
| `tf-p2-f3` | `P2_f2_f3_c03_rms_and_c16_policy.md` | C16 User Constraints (`m0012`) | `5` | `0` | `6` |
| `tf-p2-f4` | `P2_f4_c09_deterministic_kernel.md` | C09 Deterministic Kernel (`m0013`) | `7` | `0` | `8` |
| `tf-p2-f5` | `P2_f5_f6_c19_kill_and_c18_certs.md` | C19 Kill Switch & `tf-watchdog` (`m0013`) | `7` | `0` | `8` |
| `tf-p2-f6` | `P2_f5_f6_c19_kill_and_c18_certs.md` | C18 Promotion Certs (`m0018`) | `5` | `0` | `6` |
| `tf-p2-f7` | `P2_f7_f10_f11_brokers345_ui2_gates.md` | Fyers MCX, Live Capital, Prior 1-Sym Lock *(superseded by `f13` Top-20)* & SEBI Guards | `4` | `0` | `5` |
| `tf-p2-f8` | `P2_f8_f9_c20_chaos_12_drills.md` | C20 Chaos Harness (`m0020`) | `3` | `0` | `4` |
| `tf-p2-f9` | `P2_f8_f9_c20_chaos_12_drills.md` | C20 Base 14 Drills (`D01..D14`; `D15..D20` in `f12/f13` = `20/20`) | `13` | `0` | `14` |
| `tf-p2-f10` | `P2_f7_f10_f11_brokers345_ui2_gates.md` | UI v2 Safety Cockpit | `4` | `0` | `5` |
| `tf-p2-f11` | `P2_f7_f10_f11_brokers345_ui2_gates.md` | Phase 2 Human Gates (`HG-04`, `HG-05`) | `0` | `2` | `3` |
| `tf-p2-f12` | `P2_f12_execution_hardening_and_chaos_d15_d18.md` | Execution Hardening (`m0023`), `D15..D18`, `cargo-mutants` & WAL Sanitizer | `11` | `0` | `12` |
| `tf-p2-f13` | `P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md` | `m0024` Part 2, `08:45 IST` `RACE-25`, `IntradayMisOrder` + `ARCH-14`, Short Margin, CAS/Auto-Flat, Top-20 `RACE-26`, Rate-Limit Sim, `D19..D20` | `8` | `0` | `9` |
| **Total** | **9 files** | **C01, C02, C03, C06, C09, C16, C18, C19, C20, UI v2** | **`80`** | **`2`** | **`96`** |

---

## 4. Epic Bead Definition

#### `tf-p2` — Deliver Phase 2 deterministic execution core
- **Bead ID:** `tf-p2`
- **Parent:** `tf-root`
- **Type:** `epic`
- **Estimated Effort:** `13 features (80 atomic tasks + 2 decision gates)`
- **Research Completed:** `yes`
- **Owning Component(s):** `C02`, `C03`, `C16`, `C09`, `C19`, `C18`, `C01` (Fyers MCX + `LiveBrokerAccountState`), `C20`, `UI v2`

##### Objective
Deliver TrueFill's deterministic pure-Rust execution kernel, Indian RMS/SPAN/short-margin/charges engine, personal constraint constitution (`MIS`-only intraday enforced by `IntradayMisOrder` + `ARCH-14`, Top-20 decreasing-conviction allocator `RACE-26` superseding `ADR-C16-04`), hardware-isolated `tf-watchdog` kill switch, Ed25519 certificate gate, Fyers MCX (`BrokerId=3`) + `08:45 IST` `LiveBrokerAccountState` (`RACE-25`) + full SEBI pre-trade compliance, unified `<10/s` `OTR 35:1` 80% 3-strike rate-limit simulator, loopback-only **`20`-drill chaos exam (`D01..D20`)**, plain-English UI v2 Safety Cockpit, and 1-lot micro-live reconciliation sign-off.

##### Description
Phase 2 builds all live-capital safety prerequisites on top of Phase 1 (`tf-p1`): `m0011` (`tf-oms`), `m0012` (`tf-rms`, `tf-constraints`), `m0013` (`tf-kernel`, `tf-shm`, `tf-governance` kill latch, `bins/tf-watchdog`), `m0018` (`tf-governance` C18 Ed25519 certs), Fyers MCX (`broker-fyers`, `BrokerId=3`) + `LiveBrokerAccountState` + `BrokerSymbolLockGuard` + SEBI pre-trade compliance (`tf-p2-f7`), `m0020` (`tf-chaos`, `bins/tf-chaos-runner`), 14 isolated chaos drills (`tf-p2-f9-t01..t13`), UI v2 safety views (`ui/`), and human sign-off gates (`HG-04`, `HG-05`). No real-money strategy allocation is permitted until `tf-p2-f11-d2` closes `approved`.

##### Context
- Master Phase 2 lifecycle gates: [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) (Phase 2).
- Database migrations: [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0011`, `m0012`, `m0013`, `m0018`, `m0020`).
- Latency budget sum: `C19 (< 10 ns) + C09/C02 (< 10 µs) + C16 (< 5 µs) + C03 (< 20 µs) + C18 (< 200 ns) + C08 SPSC (< 1 µs) = < 36.21 µs` p99.

##### Priority
`P0` (Critical capital-safety path blocking Phase 3 research integration and any live capital deployment)

##### Dependencies
- Hard external dependency: `tf-p1` (all Phase 1 spine exit gates green, including `C10`, `C11`, `C12`, `C01` Dhan+Zerodha, `C13`, `UI v1`).
- Child features: `tf-p2-f1`, `tf-p2-f2`, `tf-p2-f3`, `tf-p2-f4`, `tf-p2-f5`, `tf-p2-f6`, `tf-p2-f7`, `tf-p2-f8`, `tf-p2-f9`, `tf-p2-f10`, `tf-p2-f11`, `tf-p2-f12`, `tf-p2-f13`.

##### Predecessors
- `tf-p1`

##### Impediments
- `tf-p2-f11-d1` (`HG-04`) requires real broker session tokens provisioned in OpenBao plus `1` lot of live margin during active NSE/NFO market hours.
- Drill 12 (`tf-p2-f9-t12`) checks `oms_fills.is_virtual_netting` in Phase 2 because `m0019` (`C21` tax tables) lands in Phase 4 (`tf-p4-f9` re-executes full `SQLSTATE 23514` FIFO tax verification).

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `make check && make check-migrations && make contracts && make ui-check && make chaos`

##### Activity Log
- `2026-12-27`: Phase 2 epic decomposed into 11 features, 60 atomic task beads, and 2 human decision gates grounded in TrueFill v1 specifications.
- `2026-12-28`: Added `tf-p2-f9-t13` (`D13` `RACE-19` + `D14` `RACE-20`), updating Phase 2 to `61` atomic tasks / `75` total beads and `14/14` chaos drills.
- `2026-12-29`: Added `tf-p2-f12` ([`P2_f12_execution_hardening_and_chaos_d15_d18.md`](P2_f12_execution_hardening_and_chaos_d15_d18.md), `11` tasks, `D15..D18`, `cargo-mutants`, WAL sanitizer) and `tf-p2-f13` ([`P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md`](P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md), `8` tasks, `m0024` Part 2 -> `18` migrations / `120` tables, `RACE-25/26`, `IntradayMisOrder` + `ARCH-14`, zero-CAS & auto-flat, Top-20 superseding `ADR-C16-04`, unified rate-limit simulator, `D19..D20`), bringing Phase 2 to `13` features / `80` atomic tasks / `2` decisions / `96` total beads and **`20/20` chaos drills**.

##### Decisions
- Kept `tf-p2-f11-d1` (`HG-04`) and `tf-p2-f11-d2` (`HG-05`) as explicit `decision` beads requiring operator TOTP approval before scaling any real capital.
- Quarantined raw POSIX shared memory strictly inside `crates/tf-shm` (`384 B = 3 × 128 B`) to preserve `#![forbid(unsafe_code)]` across `tf-governance`, `tf-kernel`, `tf-watchdog`, and `tf-cli`.
