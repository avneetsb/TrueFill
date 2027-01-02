# ADR-0100: Zero Manual Custom Trade UI & Exhaustive 102-Screen Full-Page Permutation Spec

- **Original ID:** `ADR-UI-06`
- **Status:** Accepted
- **Component:** [UI Cockpit](../spec/components/UI_operator_command_center.md) · [P4_f11](../implementation_plan/phase4/P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md)
- **Owning Spec Section:** [`ADR-UI-06` — Zero Manual Custom Trade UI & Exhaustive 102-Screen Full-Page Permutation Spec](../spec/components/UI_operator_command_center.md#adr-ui-06--zero-manual-custom-trade-ui--exhaustive-102-screen-full-page-permutation-spec)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (Locked)
- **Context:** TrueFill is a 100% autonomous **intraday MIS** systematic desk governed by `ARCH-14` (`IntradayMisOrder` typestate), `08:45 IST` per-broker pre-market risk derivation ([C03/C16 Sub-Spec](../spec/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md)), Top-20 decreasing-conviction allocation, strict CAS (Closing Auction Session) lockout, and bi-temporal historical rule tracking (`2021–2026`, [C10 Sub-Spec](../spec/subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md)). Exposing manual `Buy Call`, `Sell Call`, `Place Order`, or ad-hoc order-ticket widgets invites impulsive discretionary risk that undermines high-conviction selectivity and breaks `IntradayMisOrder` governance. Meanwhile, expanding the `64`-screen Paper baseline by `38` full-page scrollable permutation screens (`102` total across `16` pages) ensures every single period switcher, grouping axis, counterfactual drawer, rule-history timeline, CAS lockout window, Top-20 conviction queue, short-margin audit, and rate-limit simulation profile is visually verified before frontend implementation.
- **Decision:**
  1. **Zero Manual Custom Trade Controls (`ARCH-14`, `PRE-UI-08`):** The UI and REST API **permanently forbid** `Buy Call`, `Sell Call`, `Place Order`, custom strike/lot/limit order tickets, and any manual entry endpoint (`POST /api/v1/orders/manual`, `POST /api/v1/orders/custom`). Permitted mutating controls are strictly limited to:
     - **Governance:** Promote, approve, reject, pause, wind down, or retire auto-generated strategy dossiers and rule-updater draft reviews (with **6-Digit Phone Code (Authenticator App)** where risk-increasing).
     - **Close-Only Flatten & Emergency Stop:** `Close Position`, `Cancel Working Order`, and `EMERGENCY STOP` (zero manual new entries).
  2. **Honest Storage & Single-Host Telemetry Across All Screens:** All storage cards reflect **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)**, `< 120 MB/yr` permanent PG metadata, `< 25 MB` 5-yr rules corpus, and `0 GB` permanent Gold features (`context/PROJECT_CONTEXT.md`).
  3. **Exact 102-Screen Full-Page Scrollable Coverage (`64` Baseline + `38` New Permutation Screens Across `16` Pages):** Every screen renders unclipped top-to-bottom (`height: fit-content`), in plain trader English (`ADR-UI-04`, zero jargon), with **zero broken image links** (PNG exports for the `38` new screens are scheduled for Pass 3 after Paper export):

| Page / Section | Total | Baseline | New Permutation Screens (Exact IDs & Plain-English Scope) |
|---|---|---|---|
| `00 · Design System & Components` | `4` | `00.1–00.4` | *(None added; updated tokens cover Top-20 queue, CAS lockout, and zero-manual-trade governance states)* |
| `01 · Home` | `7` | `01.1–01.4` | **`01.5`** Top-20 Conviction Queue & Live Allocation Waterfall · **`01.6`** `08:45 IST` Pre-Market Risk Plan & Per-Broker Funds Derivation · **`01.7`** Auto-Flat Countdown (`15:05`/`15:00`/`22:55 IST`) & CAS Lockout Guard |
| `02 · Option Chain` | `6` | `02.1–02.4` | **`02.5`** Read-Only Payoff Scenario & Short-Margin Inspector *(zero order ticket / zero Buy Call / zero Sell Call)* · **`02.6`** Historical Expiry Rule Overlay (`2021–2026` Lot/STT/Strike Steps) |
| `03 · Approvals & Alerts` | `6` | `03.1–03.4` | **`03.5`** Governance-Only Promotion & Pause Queue (Close-Only Flatten Controls) · **`03.6`** Regulatory Circular Draft Alert & P1 Review Detail |
| `04 · Risk & Rules` | `6` | `04.1–04.4` | **`04.5`** `2021–2026` Bi-Temporal Rule History & Autonomous Rule Updater Runs · **`04.6`** Contiguous Trading Windows, CAS Lockout Matrix & Short-Margin Audit Log |
| `05 · Daily Tasks & Storage` | `6` | `05.1–05.4` | **`05.5`** Unified Broker Rate-Limit Simulation Profiles & Live Audit Snapshots · **`05.6`** `18`-Updater Health Board (`+4` Circular Watchers: NSE/BSE/MCX/SEBI) & `~15 GB/yr` / `~29 GB` 5-yr Storage Breakdown |
| `06 · Strategy Discovery` | `6` | `06.1–06.4` | **`06.5`** High-Conviction Selectivity & Low-Trade-Count Compounding Curve · **`06.6`** Budget 2026 STT (`0.05%/0.15%`) Cost-Survival Stress Matrix |
| `07 · Trade Journal` | `13` | `07.1–07.4` | **`07.5`** Period View: Daily Breakdown · **`07.6`** Period View: Weekly Breakdown · **`07.7`** Period View: Monthly Breakdown · **`07.8`** Period View: Yearly (`FY / Cal`) Breakdown · **`07.9`** Group-By Axis: Broker / Strategy / Symbol / Regime · **`07.10`** Group-By Axis: Day-of-Week / Hour / Playbook / Mistake Tag · **`07.11`** Per-Trade Entry/Exit Counterfactuals & Cost Waterfall Drawer · **`07.12`** Model vs Strategy Comparison Statistics Matrix · **`07.13`** RL Learnings & Version Evolution Timeline |
| `08 · AI & Market Mood` | `6` | `08.1–08.4` | **`08.5`** Top-20 Decreasing-Conviction Ranking History & Regime-Gated Filter · **`08.6`** Closed-Loop RL Candidate Safety Scorecard & Instant Rollback |
| `09 · Live Promotions` | `6` | `09.1–09.4` | **`09.5`** Intraday MIS Typestate & Zero-CAS Eligibility Gate Verification · **`09.6`** `08:45 IST` Per-Broker Capital Sufficiency & Scale-Step Readiness |
| `10 · Tax & ITR` | `6` | `10.1–10.4` | **`10.5`** `2021–2026` Budget-Versioned STT/CTT/Fee Rule Reconciliation · **`10.6`** Intraday Speculative vs Non-Speculative Business PnL Audit |
| `11 · Symbol Picker` | `6` | `11.1–11.4` | **`11.5`** Excluded Symbols & Hard-Rejection Audit (`CAS`, Margin, Liquidity, Ban) · **`11.6`** Historical F&O Eligibility & Lot/Freeze Timeline (`2021–2026`) |
| `12 · This Machine & Backup` | `6` | `12.1–12.4` | **`12.5`** `<= 45 GB` SSD Ceiling Tracker (`~15 GB/yr` Live + `~29 GB` 5-Yr Bootstrap) · **`12.6`** `D19`/`D20` Chaos Drill Scorecard & Fail-Closed Recovery Audit |
| `13 · Data Analytics` | `6` | `13.1–13.4` | **`13.5`** 5-Year (`2021–2026`) Cold-to-Live Coverage & On-the-Fly Black-76 L5 Synthesis Audit · **`13.6`** Segregated 4-Lane WebSocket Health & Failover Timeline |
| `14 · Safety Modals & Error States` | `4` | `14.1–14.3` | **`14.4`** `08:45 IST` Pre-Market Funds Partial-Failure & Fyers 3-Strike Rate-Limit Recovery Modal |
| `15 · Mobile App & Tablet` | `8` | `15.1–15.5` | **`15.6`** Mobile Top-20 Conviction Queue & Auto-Flat Countdown · **`15.7`** Mobile Governance-Only Approval Sheet (Zero Custom Order Controls) · **`15.8`** Tablet Trade Journal Period/Group-By & Risk Split View |
| **Total** | **`102`** | **`64`** | **`38` new full-page scrollable permutation screens (`64 + 38 = 102`, `16` pages)** |

- **Consequences:** Zero risk of discretionary manual order entry from the browser; 100% visual coverage of every operational state, permutation, and regulatory rule view across desktop, tablet, and mobile. Pass 3 will export and embed the `38` new PNG captures into `design/paper/screens/` (no broken image links are added in Pass 1).
