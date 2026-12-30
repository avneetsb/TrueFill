# TrueFill — Bundled UI Design Book (102 Full-Page Scrollable Screens)

This folder ships the complete, plain-English **TrueFill Operator Command Center** UI designs directly inside the repository so every full-page scrollable screen, permutation, edge case, empty/loading/error state, popup, hidden drawer, collapsed rail, interaction state, animation storyboard, component, token, and printable PDF stays versioned alongside the specs and code (`ADR-UI-04`, `ADR-UI-05`, `ADR-UI-06`).

> **Live Paper File Sync Notice (`2026-12-31`, 187 Screens Across Pages `00`–`19`):** The bundled offline PNG/JSX snapshot below covers the `102`-screen baseline export. The live Paper design file **`TrueFill — Operator Command Center`** now contains **187 hierarchical screens across 20 pages (`00`–`19`)**, including the Phase 5 Control Plane pages plus newly added **`14.10 · This Machine — Local AI Engine (Splash / oMLX)`** and refreshed **`14.1 · This Machine — Full Page (Single Host)`** / **`09.7 · AI — Pause Discovery, Budgets & Reset`** (`ADR-C15-05`, `tf-p3-f10`). Full repo export of all 187 PNG/JSX files is tracked in **`tf-p5-f5-t02`**.

> **Back to documentation:** [TrueFill Master Hub](../../README.md) · [UI Operator Command Center Spec](../../components/UI_operator_command_center.md)

---

## Quick Downloads & Core Files

| Artifact | Purpose |
| :--- | :--- |
| [TrueFill_UI_Design_Book.pdf](TrueFill_UI_Design_Book.pdf) | Complete **102-page** visual design book covering every full-page scrollable screen and permutation across all 16 sections in reading order |
| [tokens.json](tokens.json) | All **93** semantic design tokens (obsidian dark surfaces, 3-zone chrome/raised/active layers, semantic `-text`/`-tint`/`-border` triplets, Live/Paper safety colors, colorblind-safe blue/orange pair, `6px` dark scrollbar tokens, chart series colors, `Inter` & `JetBrains Mono` typography, spacing, container, and 5-step radii) |
| `screens/` | **102** full-resolution PNG exports (`2x` Retina, full-page scrollable height with zero clipped sections) organized across all 16 sections |
| `jsx/` | **102** exported Tailwind JSX layout modules mirroring every screen |
| `components/` | **20** reusable shared UI component modules |

---

## Key Design Guarantees Baked Into Every Screen

- **Zero Manual Custom Trade Execution Anywhere (`ARCH-14`, `ADR-UI-06`):** Nowhere in any screen is there a `Buy Call`, `Sell Call`, `Place Order`, or custom order ticket. All operator controls are strictly governance and safety (`EMERGENCY STOP`, `Close-Only Flatten All`, `Pause` / `Wind Down`, `Tighten Risk`, and `6-Digit Phone Code` Paper → Live strategy promotion approvals).
- **100% Pure Intraday `MIS` & Zero CAS Trading:** Every strategy, option chain, risk rule, and journal screen operates strictly inside contiguous live-stream windows (`Zerodha EQ MIS` `09:20–14:45` flat `15:05–15:10 IST`; `Dhan F&O MIS` `09:20–14:45` flat `15:05–15:10` / expiry `15:00–15:05 IST`; `Fyers MCX Non-Agri MIS` `09:10–22:30` flat `22:55–23:00 IST`). Pre-Open CAS, Closing Auction Session (`15:30–15:45 IST`), and `PCA`/`T2T`/`ASM`/`GSM` stocks are blocked by design.
- **Top-20 Ranked Conviction Queue Per Broker (`ADR-C16-05`):** Replaced the old 1-symbol limit with up to **20 ranked intraday `MIS` ideas per broker**, scored by live market mood and structure and funded in strict decreasing conviction order (`>= 75%` floor) from each broker's **`08:45 IST` pre-market live funds derivation**.
- **Exact Post-Budget-2026 Costs, Short Margins & Broker Rate Limits:** Reflects April 1, 2026 STT (`FUT 0.05%`, `OPT 0.15%`), MCX CTT (`0.01%`/`0.05%`/`0.01%`), expiry `+2%` short-option ELM, zero expiry calendar-spread benefit (index & stock), EQ short `max(VaR+ELM, 20%)`, and Fyers' `80%` per-minute safety brake protecting against the 3-breach/day API ban.
- **Exhaustive Trade Journal Permutations (View 07 — 13 Full Screens):** Dedicated full-page renders for `Daily`, `Weekly`, `Monthly`, and `Yearly (FY / Calendar)`, groupings by `Broker`, `Strategy`, and `Symbol / Instrument (Long vs Short MIS)`, `Per-Trade Deep Analytics` (entry/exit earlier/later counterfactuals & itemized fees), `Model vs Strategy Comparison`, and `RL Learnings Over Time`.
- **Ultra-Lean Storage (`~15 GB/yr` Live / `~29 GB` 5-Yr Bootstrap / `<= 45 GB` Cap, `ADR-C13-07`):** Honest budget across Top-20 intraday symbols (`<= 52` active), cold `2021–2024` 1-minute + Bhavcopy with on-the-fly Black-76 synthesis, `< 25 MB` 5-year historical rules corpus, `< 120 MB/yr` permanent PG metadata, and `0 GB` permanent Gold features.
- **Unified Design Language (`93` Tokens · `20` Components):** Strict 5-step radii (`4px`, `6px`, `8px`, `12px`, `9999px`), `Inter` + `JetBrains Mono` ligatures, flex layouts, `height: fit-content`, inline SVGs (zero emojis), zero internal spec jargon, and single-host auto-detection (Macs or cloud Linux VM) with offline encrypted USB Vault transfer.

---

## Reusable Shared Components (20)

| Component | Source Module | Role |
| :--- | :--- | :--- |
| `SafetyHeader` | [SafetyHeader.tsx](components/SafetyHeader.tsx) | Always-visible 3-zone top safety bar (`LIVE REAL MONEY`, `PAPER PRACTICE`, `PARTIAL SYNC`, `TRADING HALTED`, live P&L, Greeks, margin/cash ratio, 3-broker strip, `EMERGENCY STOP`) |
| `SidebarNav` | [SidebarNav.tsx](components/SidebarNav.tsx) | Collapsible (`220px` / `64px`) navigation for all 13 plain-English views |
| `BrokerHealthStrip` | [BrokerHealthStrip.tsx](components/BrokerHealthStrip.tsx) | Live health dots and latency tags for `Zerodha · Stocks`, `Dhan · F&O`, and `Fyers · Commodities` |
| `KpiMetricTile` | [KpiMetricTile.tsx](components/KpiMetricTile.tsx) | Primary hero gradient vs secondary metric tile with semantic tones |
| `StatusBadge` | [StatusBadge.tsx](components/StatusBadge.tsx) | Semantic pill badge for modes, health, cash checks, and review statuses |
| `ToastBanner` | [ToastBanner.tsx](components/ToastBanner.tsx) | Actionable alert strip for CAS lockouts, expiry rules, partial sync, and halted states |
| `EmptyStateCard` | [EmptyStateCard.tsx](components/EmptyStateCard.tsx) | Empty, null, partial, holiday, zero-winners, offline, and error-boundary states |
| `ModalShell` | [ModalShell.tsx](components/ModalShell.tsx) | `12px`-radius dialog/drawer frame for safety confirmations, `6-Digit Phone Code`, and promotion checklists |
| `MobileBottomNav` | [MobileBottomNav.tsx](components/MobileBottomNav.tsx) | 4-tab thumb-friendly phone navigation bar |
| `AppButton` | [AppButton.tsx](components/AppButton.tsx) | Unified button variants (no manual trade order placement) |
| `SectionCard` | [SectionCard.tsx](components/SectionCard.tsx) | Standardized surface card container |
| `FormInput` | [FormInput.tsx](components/FormInput.tsx) | Input fields with focus rings, errors, and monospace numbers |
| `SelectDropdown` | [SelectDropdown.tsx](components/SelectDropdown.tsx) | Dropdown selectors for grouping, broker filters, and strategies |
| `DateRangePicker` | [DateRangePicker.tsx](components/DateRangePicker.tsx) | IST calendar range picker with holiday markers |
| `SegmentedControl` | [SegmentedControl.tsx](components/SegmentedControl.tsx) | Pill tab switcher for periods, groupings, and modes |
| `InfoCallout` | [InfoCallout.tsx](components/InfoCallout.tsx) | Plain-English *"What this means"* callout |
| `TooltipPopover` | [TooltipPopover.tsx](components/TooltipPopover.tsx) | Rich hover popover card for chart points and heatmaps |
| `DataTableFrame` | [DataTableFrame.tsx](components/DataTableFrame.tsx) | Sticky-header table frame with `6px` dark scrollbars |
| `ChartCard` | [ChartCard.tsx](components/ChartCard.tsx) | Standardized chart wrapper with legend and takeaway footer |
| `SkeletonBlock` | [SkeletonBlock.tsx](components/SkeletonBlock.tsx) | Reserved-layout loading skeletons |

---

## Complete Screen Catalog (102 Full-Page Screens Across 16 Sections)

### 00 · Design System & Components (4 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 00.1 · Colors, Fonts, Ligatures & Spacing System | [PNG](screens/00-design-system/00-1-colors-fonts-safety-states.png) | [TSX](jsx/00-design-system/00-1-colors-fonts-safety-states.tsx) |
| 00.2 · Reusable Common Component Library (20 Parts) | [PNG](screens/00-design-system/00-2-reusable-ui-parts.png) | [TSX](jsx/00-design-system/00-2-reusable-ui-parts.tsx) |
| 00.3 · States Catalog — Empty, Null, Partial & Error | [PNG](screens/00-design-system/00-3-empty-loading-error-states.png) | [TSX](jsx/00-design-system/00-3-empty-loading-error-states.tsx) |
| 00.4 · Motion, Charts, Scrollbars & Responsive Guide | [PNG](screens/00-design-system/00-4-motion-accessibility-guide.png) | [TSX](jsx/00-design-system/00-4-motion-accessibility-guide.tsx) |

### 01 · Home (7 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 01.1 · Home — Full Page (Live Money) | [PNG](screens/01-home/01-1-home-full-page-live-money.png) | [TSX](jsx/01-home/01-1-home-full-page-live-money.tsx) |
| 01.2 · Home — Edge Cases, Warnings & Degraded States | [PNG](screens/01-home/01-2-home-edge-cases-warnings-degraded.png) | [TSX](jsx/01-home/01-2-home-edge-cases-warnings-degraded.tsx) |
| 01.3 · Home — Empty, First-Time, Loading Skeleton & Error States | [PNG](screens/01-home/01-3-home-empty-first-time-skeleton-error.png) | [TSX](jsx/01-home/01-3-home-empty-first-time-skeleton-error.tsx) |
| 01.4 · Home — Popups, Hidden Drawers, Collapsed Rail & Interactions | [PNG](screens/01-home/01-4-home-popups-drawers-collapsed-interactions.png) | [TSX](jsx/01-home/01-4-home-popups-drawers-collapsed-interactions.tsx) |
| 01.5 · Home — Paper Mode (Virtual Money Simulation) | [PNG](screens/01-home/01-5-home-paper-mode-simulation.png) | [TSX](jsx/01-home/01-5-home-paper-mode-simulation.tsx) |
| 01.6 · Home — Pre-Market Risk Ready & CAS Lockout (08:45–09:19 / 15:30–15:45) | [PNG](screens/01-home/01-6-home-premarket-risk-and-cas-lockout.png) | [TSX](jsx/01-home/01-6-home-premarket-risk-and-cas-lockout.tsx) |
| 01.7 · Home — Live Top-20 Conviction Allocation Matrix (3 Brokers) | [PNG](screens/01-home/01-7-home-live-top20-conviction-matrix.png) | [TSX](jsx/01-home/01-7-home-live-top20-conviction-matrix.tsx) |

### 02 · Option Chain (6 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 02.1 · Option Chain — Full Page (NIFTY Live, Read-Only Analytics) | [PNG](screens/02-option-chain/02-1-option-chain-full-page-nifty-live.png) | [TSX](jsx/02-option-chain/02-1-option-chain-full-page-nifty-live.tsx) |
| 02.2 · Option Chain — Edge Cases, Warnings & Degraded States | [PNG](screens/02-option-chain/02-2-option-chain-edge-cases-warnings-degraded.png) | [TSX](jsx/02-option-chain/02-2-option-chain-edge-cases-warnings-degraded.tsx) |
| 02.3 · Option Chain — Empty, First-Time, Loading Skeleton & Error States | [PNG](screens/02-option-chain/02-3-option-chain-empty-first-time-skeleton-error.png) | [TSX](jsx/02-option-chain/02-3-option-chain-empty-first-time-skeleton-error.tsx) |
| 02.4 · Option Chain — Popups, Hidden Drawers, Collapsed Rail & Interactions | [PNG](screens/02-option-chain/02-4-option-chain-popups-drawers-collapsed-interactions.png) | [TSX](jsx/02-option-chain/02-4-option-chain-popups-drawers-collapsed-interactions.tsx) |
| 02.5 · Option Chain — Expiry Day Mode (+2% Short ELM & Spread Relief Off) | [PNG](screens/02-option-chain/02-5-option-chain-expiry-day-elm.png) | [TSX](jsx/02-option-chain/02-5-option-chain-expiry-day-elm.tsx) |
| 02.6 · Option Chain — MCX Commodities (CRUDEOILM / GOLDM via Fyers MIS) | [PNG](screens/02-option-chain/02-6-option-chain-mcx-commodities.png) | [TSX](jsx/02-option-chain/02-6-option-chain-mcx-commodities.tsx) |

### 03 · Approvals & Alerts (6 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 03.1 · Approvals & Alerts — Full Page (Pending Items) | [PNG](screens/03-approvals-and-alerts/03-1-approvals-full-page-pending-items.png) | [TSX](jsx/03-approvals-and-alerts/03-1-approvals-full-page-pending-items.tsx) |
| 03.2 · Approvals & Alerts — Edge Cases & Locked States | [PNG](screens/03-approvals-and-alerts/03-2-approvals-edge-cases-locked-states.png) | [TSX](jsx/03-approvals-and-alerts/03-2-approvals-edge-cases-locked-states.tsx) |
| 03.3 · Approvals & Alerts — Empty, Loading & Error States | [PNG](screens/03-approvals-and-alerts/03-3-approvals-empty-loading-error-states.png) | [TSX](jsx/03-approvals-and-alerts/03-3-approvals-empty-loading-error-states.tsx) |
| 03.4 · Approvals & Alerts — Popups, Hidden Drawers & Interactions | [PNG](screens/03-approvals-and-alerts/03-4-approvals-popups-drawers-interactions.png) | [TSX](jsx/03-approvals-and-alerts/03-4-approvals-popups-drawers-interactions.tsx) |
| 03.5 · Approvals — Alert Feed & Notification Channels Tab | [PNG](screens/03-approvals-and-alerts/03-5-approvals-alert-feed-channels.png) | [TSX](jsx/03-approvals-and-alerts/03-5-approvals-alert-feed-channels.tsx) |
| 03.6 · Approvals — Decision Audit History Tab (Signed Log) | [PNG](screens/03-approvals-and-alerts/03-6-approvals-decision-audit-history.png) | [TSX](jsx/03-approvals-and-alerts/03-6-approvals-decision-audit-history.tsx) |

### 04 · Risk & Rules (6 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 04.1 · Risk & Rules — Full Page (Healthy & Live Capital) | [PNG](screens/04-risk-and-rules/04-1-risk-rules-full-page-healthy-live-capital.png) | [TSX](jsx/04-risk-and-rules/04-1-risk-rules-full-page-healthy-live-capital.tsx) |
| 04.2 · Risk & Rules — Edge Cases & Warning States | [PNG](screens/04-risk-and-rules/04-2-risk-rules-edge-cases-warning-states.png) | [TSX](jsx/04-risk-and-rules/04-2-risk-rules-edge-cases-warning-states.tsx) |
| 04.3 · Risk & Rules — Empty, Loading & Error States | [PNG](screens/04-risk-and-rules/04-3-risk-rules-empty-loading-error-states.png) | [TSX](jsx/04-risk-and-rules/04-3-risk-rules-empty-loading-error-states.tsx) |
| 04.4 · Risk & Rules — Popups, Hidden Drawers & Interactions | [PNG](screens/04-risk-and-rules/04-4-risk-rules-popups-drawers-interactions.png) | [TSX](jsx/04-risk-and-rules/04-4-risk-rules-popups-drawers-interactions.tsx) |
| 04.5 · Risk & Rules — Pre-Market Live Funds Derivation Sheet (08:45 IST) | [PNG](screens/04-risk-and-rules/04-5-risk-premarket-live-funds-sheet.png) | [TSX](jsx/04-risk-and-rules/04-5-risk-premarket-live-funds-sheet.tsx) |
| 04.6 · Risk & Rules — Contiguous Windows, CAS Blocklist & Rate-Limit Governor | [PNG](screens/04-risk-and-rules/04-6-risk-contiguous-windows-cas-ratelimits.png) | [TSX](jsx/04-risk-and-rules/04-6-risk-contiguous-windows-cas-ratelimits.tsx) |

### 05 · Daily Tasks & Storage (6 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 05.1 · Daily Tasks & Storage — Full Page (Running Smoothly) | [PNG](screens/05-daily-tasks-and-storage/05-1-daily-tasks-full-page-running-smoothly.png) | [TSX](jsx/05-daily-tasks-and-storage/05-1-daily-tasks-full-page-running-smoothly.tsx) |
| 05.2 · Daily Tasks & Storage — Edge Cases & Low Disk Alerts | [PNG](screens/05-daily-tasks-and-storage/05-2-daily-tasks-edge-cases-low-disk-alerts.png) | [TSX](jsx/05-daily-tasks-and-storage/05-2-daily-tasks-edge-cases-low-disk-alerts.tsx) |
| 05.3 · Daily Tasks & Storage — Empty, Loading & Error States | [PNG](screens/05-daily-tasks-and-storage/05-3-daily-tasks-empty-loading-error-states.png) | [TSX](jsx/05-daily-tasks-and-storage/05-3-daily-tasks-empty-loading-error-states.tsx) |
| 05.4 · Daily Tasks & Storage — Popups, Hidden Drawers & Interactions | [PNG](screens/05-daily-tasks-and-storage/05-4-daily-tasks-popups-drawers-interactions.png) | [TSX](jsx/05-daily-tasks-and-storage/05-4-daily-tasks-popups-drawers-interactions.tsx) |
| 05.5 · Daily Tasks — Autonomous 5-Year Historical Rules Ledger (2021–2026+) | [PNG](screens/05-daily-tasks-and-storage/05-5-daily-tasks-5yr-historical-rules.png) | [TSX](jsx/05-daily-tasks-and-storage/05-5-daily-tasks-5yr-historical-rules.tsx) |
| 05.6 · Daily Tasks — Job Run History, Logs & Resumable Checkpoints | [PNG](screens/05-daily-tasks-and-storage/05-6-daily-tasks-job-history-checkpoints.png) | [TSX](jsx/05-daily-tasks-and-storage/05-6-daily-tasks-job-history-checkpoints.tsx) |

### 06 · Strategy Discovery (6 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 06.1 · Strategy Discovery — Full Page (Backtest Results) | [PNG](screens/06-strategy-discovery/06-1-strategy-discovery-full-page-backtest-results.png) | [TSX](jsx/06-strategy-discovery/06-1-strategy-discovery-full-page-backtest-results.tsx) |
| 06.2 · Strategy Discovery — Edge Cases & Honest Zero Winners | [PNG](screens/06-strategy-discovery/06-2-strategy-discovery-edge-cases-zero-winners.png) | [TSX](jsx/06-strategy-discovery/06-2-strategy-discovery-edge-cases-zero-winners.tsx) |
| 06.3 · Strategy Discovery — Empty, Loading & Error States | [PNG](screens/06-strategy-discovery/06-3-strategy-discovery-empty-loading-error-states.png) | [TSX](jsx/06-strategy-discovery/06-3-strategy-discovery-empty-loading-error-states.tsx) |
| 06.4 · Strategy Discovery — Popups, Hidden Drawers & Interactions | [PNG](screens/06-strategy-discovery/06-4-strategy-discovery-popups-drawers-interactions.png) | [TSX](jsx/06-strategy-discovery/06-4-strategy-discovery-popups-drawers-interactions.tsx) |
| 06.5 · Strategy Discovery — Top-20 Ranked Conviction Queue & Live Capital Fit | [PNG](screens/06-strategy-discovery/06-5-strategy-top20-conviction-queue.png) | [TSX](jsx/06-strategy-discovery/06-5-strategy-top20-conviction-queue.tsx) |
| 06.6 · Strategy Discovery — 6-Pillar Gauntlet, Execution-Stress & Rate-Limit Matrix | [PNG](screens/06-strategy-discovery/06-6-strategy-gauntlet-stress-ratelimits.png) | [TSX](jsx/06-strategy-discovery/06-6-strategy-gauntlet-stress-ratelimits.tsx) |

### 07 · Trade Journal (13 Screens — Full Permutation Matrix)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 07.1 · Trade Journal — Full Page (Monthly Overview, Grouping, Timing & RL) | [PNG](screens/07-trade-journal/07-1-trade-journal-full-page-periods-grouping-timing-rl.png) | [TSX](jsx/07-trade-journal/07-1-trade-journal-full-page-periods-grouping-timing-rl.tsx) |
| 07.2 · Trade Journal — Edge Cases, Timing Leaks & Reconciliation | [PNG](screens/07-trade-journal/07-2-trade-journal-edge-cases-timing-leaks-reconciliation.png) | [TSX](jsx/07-trade-journal/07-2-trade-journal-edge-cases-timing-leaks-reconciliation.tsx) |
| 07.3 · Trade Journal — Empty, First-Time, Loading & Error States | [PNG](screens/07-trade-journal/07-3-trade-journal-empty-first-time-loading-error.png) | [TSX](jsx/07-trade-journal/07-3-trade-journal-empty-first-time-loading-error.tsx) |
| 07.4 · Trade Journal — Popups, Hidden Drawers, Collapsed Rail & Interactions | [PNG](screens/07-trade-journal/07-4-trade-journal-popups-drawers-collapsed-interactions.png) | [TSX](jsx/07-trade-journal/07-4-trade-journal-popups-drawers-collapsed-interactions.tsx) |
| 07.5 · Trade Journal — Daily Period View (Intraday Timeline & Cost Waterfall) | [PNG](screens/07-trade-journal/07-5-trade-journal-daily-period.png) | [TSX](jsx/07-trade-journal/07-5-trade-journal-daily-period.tsx) |
| 07.6 · Trade Journal — Weekly Period View (Mon–Fri & Expiry Isolation) | [PNG](screens/07-trade-journal/07-6-trade-journal-weekly-period.png) | [TSX](jsx/07-trade-journal/07-6-trade-journal-weekly-period.tsx) |
| 07.7 · Trade Journal — Yearly Period View (FY / Calendar 12-Month Matrix) | [PNG](screens/07-trade-journal/07-7-trade-journal-yearly-period.png) | [TSX](jsx/07-trade-journal/07-7-trade-journal-yearly-period.tsx) |
| 07.8 · Trade Journal — Grouped by Broker (Zerodha EQ vs Dhan F&O vs Fyers MCX) | [PNG](screens/07-trade-journal/07-8-trade-journal-grouped-by-broker.png) | [TSX](jsx/07-trade-journal/07-8-trade-journal-grouped-by-broker.tsx) |
| 07.9 · Trade Journal — Grouped by Strategy (Conviction vs Net Expectancy) | [PNG](screens/07-trade-journal/07-9-trade-journal-grouped-by-strategy.png) | [TSX](jsx/07-trade-journal/07-9-trade-journal-grouped-by-strategy.tsx) |
| 07.10 · Trade Journal — Grouped by Symbol / Instrument (Long vs Short MIS) | [PNG](screens/07-trade-journal/07-10-trade-journal-grouped-by-symbol.png) | [TSX](jsx/07-trade-journal/07-10-trade-journal-grouped-by-symbol.tsx) |
| 07.11 · Trade Journal — Per-Trade Deep Analytics (Entry/Exit Counterfactuals & Fees) | [PNG](screens/07-trade-journal/07-11-trade-journal-per-trade-counterfactuals.png) | [TSX](jsx/07-trade-journal/07-11-trade-journal-per-trade-counterfactuals.tsx) |
| 07.12 · Trade Journal — Model vs Strategy Comparison & Statistics | [PNG](screens/07-trade-journal/07-12-trade-journal-model-vs-strategy.png) | [TSX](jsx/07-trade-journal/07-12-trade-journal-model-vs-strategy.tsx) |
| 07.13 · Trade Journal — RL Learnings & System Improvement Over Time | [PNG](screens/07-trade-journal/07-13-trade-journal-rl-learnings-timeline.png) | [TSX](jsx/07-trade-journal/07-13-trade-journal-rl-learnings-timeline.tsx) |

### 08 · AI & Market Mood (6 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 08.1 · AI & Market Mood — Full Page (Active Models & Radar) | [PNG](screens/08-ai-and-market-mood/08-1-ai-market-mood-full-page-active-models.png) | [TSX](jsx/08-ai-and-market-mood/08-1-ai-market-mood-full-page-active-models.tsx) |
| 08.2 · AI & Market Mood — Edge Cases & Safety Fallbacks | [PNG](screens/08-ai-and-market-mood/08-2-ai-market-mood-edge-cases-safety-fallbacks.png) | [TSX](jsx/08-ai-and-market-mood/08-2-ai-market-mood-edge-cases-safety-fallbacks.tsx) |
| 08.3 · AI & Market Mood — Empty, Loading & Error States | [PNG](screens/08-ai-and-market-mood/08-3-ai-market-mood-empty-loading-error-states.png) | [TSX](jsx/08-ai-and-market-mood/08-3-ai-market-mood-empty-loading-error-states.tsx) |
| 08.4 · AI & Market Mood — Popups, Hidden Drawers & Interactions | [PNG](screens/08-ai-and-market-mood/08-4-ai-market-mood-popups-drawers-interactions.png) | [TSX](jsx/08-ai-and-market-mood/08-4-ai-market-mood-popups-drawers-interactions.tsx) |
| 08.5 · AI & Market Mood — Live Market Structure & Regime Weighting | [PNG](screens/08-ai-and-market-mood/08-5-ai-market-structure-regime-weights.png) | [TSX](jsx/08-ai-and-market-mood/08-5-ai-market-structure-regime-weights.tsx) |
| 08.6 · AI & Market Mood — Model Training, Calibration & RL/OPE Gate | [PNG](screens/08-ai-and-market-mood/08-6-ai-model-training-calibration-rl-ope.png) | [TSX](jsx/08-ai-and-market-mood/08-6-ai-model-training-calibration-rl-ope.tsx) |

### 09 · Live Promotions (6 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 09.1 · Live Promotions — Full Page (Paper to Live Funnel) | [PNG](screens/09-live-promotions/09-1-live-promotions-full-page-funnel.png) | [TSX](jsx/09-live-promotions/09-1-live-promotions-full-page-funnel.tsx) |
| 09.2 · Live Promotions — Edge Cases & Slowing Down States | [PNG](screens/09-live-promotions/09-2-live-promotions-edge-cases-slowing-down.png) | [TSX](jsx/09-live-promotions/09-2-live-promotions-edge-cases-slowing-down.tsx) |
| 09.3 · Live Promotions — Empty, First-Time, Loading & Error States | [PNG](screens/09-live-promotions/09-3-live-promotions-empty-first-time-loading-error.png) | [TSX](jsx/09-live-promotions/09-3-live-promotions-empty-first-time-loading-error.tsx) |
| 09.4 · Live Promotions — Popups, Hidden Drawers & Interactions | [PNG](screens/09-live-promotions/09-4-live-promotions-popups-drawers-interactions.png) | [TSX](jsx/09-live-promotions/09-4-live-promotions-popups-drawers-interactions.tsx) |
| 09.5 · Live Promotions — Active Live Strategies & Capital Allocation Board | [PNG](screens/09-live-promotions/09-5-live-promotions-active-allocation-board.png) | [TSX](jsx/09-live-promotions/09-5-live-promotions-active-allocation-board.tsx) |
| 09.6 · Live Promotions — Retired & Decayed Strategies Archive | [PNG](screens/09-live-promotions/09-6-live-promotions-retired-archive.png) | [TSX](jsx/09-live-promotions/09-6-live-promotions-retired-archive.tsx) |

### 10 · Tax & ITR (6 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 10.1 · Tax & ITR — Full Page (Yearly Profit & CA Pack) | [PNG](screens/10-tax-and-itr/10-1-tax-itr-full-page-yearly-profit-ca-pack.png) | [TSX](jsx/10-tax-and-itr/10-1-tax-itr-full-page-yearly-profit-ca-pack.tsx) |
| 10.2 · Tax & ITR — Edge Cases & Reconciliation Alerts | [PNG](screens/10-tax-and-itr/10-2-tax-itr-edge-cases-reconciliation-alerts.png) | [TSX](jsx/10-tax-and-itr/10-2-tax-itr-edge-cases-reconciliation-alerts.tsx) |
| 10.3 · Tax & ITR — Empty, First-Time, Loading & Error States | [PNG](screens/10-tax-and-itr/10-3-tax-itr-empty-first-time-loading-error.png) | [TSX](jsx/10-tax-and-itr/10-3-tax-itr-empty-first-time-loading-error.tsx) |
| 10.4 · Tax & ITR — Popups, Hidden Drawers & Interactions | [PNG](screens/10-tax-and-itr/10-4-tax-itr-popups-drawers-interactions.png) | [TSX](jsx/10-tax-and-itr/10-4-tax-itr-popups-drawers-interactions.tsx) |
| 10.5 · Tax & ITR — Speculative (EQ MIS) vs Non-Speculative (F&O & MCX MIS) | [PNG](screens/10-tax-and-itr/10-5-tax-speculative-vs-non-speculative.png) | [TSX](jsx/10-tax-and-itr/10-5-tax-speculative-vs-non-speculative.tsx) |
| 10.6 · Tax & ITR — Contract-Note, AIS/TIS Reconciliation & Family PAN | [PNG](screens/10-tax-and-itr/10-6-tax-ais-tis-reconciliation-family-pan.png) | [TSX](jsx/10-tax-and-itr/10-6-tax-ais-tis-reconciliation-family-pan.tsx) |

### 11 · Symbol Picker (6 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 11.1 · Symbol Picker — Full Page (Active Picks) | [PNG](screens/11-symbol-picker/11-1-symbol-picker-full-page-top-12-picks.png) | [TSX](jsx/11-symbol-picker/11-1-symbol-picker-full-page-top-12-picks.tsx) |
| 11.2 · Symbol Picker — Edge Cases & Review Warnings | [PNG](screens/11-symbol-picker/11-2-symbol-picker-edge-cases-review-warnings.png) | [TSX](jsx/11-symbol-picker/11-2-symbol-picker-edge-cases-review-warnings.tsx) |
| 11.3 · Symbol Picker — Empty, First-Time, Loading & Error States | [PNG](screens/11-symbol-picker/11-3-symbol-picker-empty-first-time-loading-error.png) | [TSX](jsx/11-symbol-picker/11-3-symbol-picker-empty-first-time-loading-error.tsx) |
| 11.4 · Symbol Picker — Popups, Hidden Drawers & Interactions | [PNG](screens/11-symbol-picker/11-4-symbol-picker-popups-drawers-interactions.png) | [TSX](jsx/11-symbol-picker/11-4-symbol-picker-popups-drawers-interactions.tsx) |
| 11.5 · Symbol Picker — Excluded & Blocked Instruments (PCA / T2T / F&O Ban) | [PNG](screens/11-symbol-picker/11-5-symbol-picker-excluded-pca-t2t-ban.png) | [TSX](jsx/11-symbol-picker/11-5-symbol-picker-excluded-pca-t2t-ban.tsx) |
| 11.6 · Symbol Picker — Historical F&O Additions, Removals & Lot Changes (2021–2026) | [PNG](screens/11-symbol-picker/11-6-symbol-picker-historical-fno-changes.png) | [TSX](jsx/11-symbol-picker/11-6-symbol-picker-historical-fno-changes.tsx) |

### 12 · This Machine & Backup (6 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 12.1 · This Machine & Backup — Full Page (Single Host & Storage) | [PNG](screens/12-this-machine-and-backup/12-1-this-machine-full-page-single-host-storage.png) | [TSX](jsx/12-this-machine-and-backup/12-1-this-machine-full-page-single-host-storage.tsx) |
| 12.2 · This Machine & Backup — Edge Cases & Backup Warnings | [PNG](screens/12-this-machine-and-backup/12-2-this-machine-edge-cases-backup-warnings.png) | [TSX](jsx/12-this-machine-and-backup/12-2-this-machine-edge-cases-backup-warnings.tsx) |
| 12.3 · This Machine & Backup — Empty, First-Time, Loading & Error States | [PNG](screens/12-this-machine-and-backup/12-3-this-machine-empty-first-time-loading-error.png) | [TSX](jsx/12-this-machine-and-backup/12-3-this-machine-empty-first-time-loading-error.tsx) |
| 12.4 · This Machine & Backup — Popups, Hidden Drawers & Interactions | [PNG](screens/12-this-machine-and-backup/12-4-this-machine-popups-drawers-interactions.png) | [TSX](jsx/12-this-machine-and-backup/12-4-this-machine-popups-drawers-interactions.tsx) |
| 12.5 · This Machine — Cloud Linux VM / Unknown Host Auto-Detected Mode | [PNG](screens/12-this-machine-and-backup/12-5-this-machine-cloud-linux-auto-mode.png) | [TSX](jsx/12-this-machine-and-backup/12-5-this-machine-cloud-linux-auto-mode.tsx) |
| 12.6 · This Machine — Encrypted Backup Vault, Portable Transfer & Restore Drill | [PNG](screens/12-this-machine-and-backup/12-6-this-machine-vault-backup-restore-drill.png) | [TSX](jsx/12-this-machine-and-backup/12-6-this-machine-vault-backup-restore-drill.tsx) |

### 13 · Data Analytics & Readiness (6 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 13.1 · Data Analytics — Full Page (Coverage, Gaps & 4-Stage Readiness) | [PNG](screens/13-data-analytics-and-readiness/13-1-data-analytics-full-page-coverage-gaps-readiness.png) | [TSX](jsx/13-data-analytics-and-readiness/13-1-data-analytics-full-page-coverage-gaps-readiness.tsx) |
| 13.2 · Data Analytics — Edge Cases & Blocked Readiness Alerts | [PNG](screens/13-data-analytics-and-readiness/13-2-data-analytics-edge-cases-blocked-readiness.png) | [TSX](jsx/13-data-analytics-and-readiness/13-2-data-analytics-edge-cases-blocked-readiness.tsx) |
| 13.3 · Data Analytics — Empty, First-Time, Loading & Error States | [PNG](screens/13-data-analytics-and-readiness/13-3-data-analytics-empty-first-time-loading-error.png) | [TSX](jsx/13-data-analytics-and-readiness/13-3-data-analytics-empty-first-time-loading-error.tsx) |
| 13.4 · Data Analytics — Popups, Hidden Drawers, Collapsed Rail & Interactions | [PNG](screens/13-data-analytics-and-readiness/13-4-data-analytics-popups-drawers-collapsed-interactions.png) | [TSX](jsx/13-data-analytics-and-readiness/13-4-data-analytics-popups-drawers-collapsed-interactions.tsx) |
| 13.5 · Data Analytics — 5-Year Historical Coverage Matrix (2021–2026) & Rules | [PNG](screens/13-data-analytics-and-readiness/13-5-data-analytics-5yr-coverage-matrix.png) | [TSX](jsx/13-data-analytics-and-readiness/13-5-data-analytics-5yr-coverage-matrix.tsx) |
| 13.6 · Data Analytics — 4-Lane WebSocket Health, Failover & Feed Quality | [PNG](screens/13-data-analytics-and-readiness/13-6-data-analytics-4lane-ws-health.png) | [TSX](jsx/13-data-analytics-and-readiness/13-6-data-analytics-4lane-ws-health.tsx) |

### 14 · Safety Modals & Error States (4 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 14.1 · Emergency Stop & Resume Checklist | [PNG](screens/14-safety-modals-and-error-states/14-1-emergency-stop-resume-checklist.png) | [TSX](jsx/14-safety-modals-and-error-states/14-1-emergency-stop-resume-checklist.tsx) |
| 14.2 · 6-Digit Phone Code, Paper→Live & Search | [PNG](screens/14-safety-modals-and-error-states/14-2-phone-code-paper-live-quick-search.png) | [TSX](jsx/14-safety-modals-and-error-states/14-2-phone-code-paper-live-quick-search.tsx) |
| 14.3 · Error Screens, Offline & Recovery Bar | [PNG](screens/14-safety-modals-and-error-states/14-3-error-screens-offline-recovery-bar.png) | [TSX](jsx/14-safety-modals-and-error-states/14-3-error-screens-offline-recovery-bar.tsx) |
| 14.4 · Safety Modals — Pre-Market Warning, CAS Lockout, Rate-Limit & Close-Only Flatten | [PNG](screens/14-safety-modals-and-error-states/14-4-safety-modals-premarket-cas-ratelimit.png) | [TSX](jsx/14-safety-modals-and-error-states/14-4-safety-modals-premarket-cas-ratelimit.tsx) |

### 15 · Mobile App & Tablet (8 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 15.1 · Mobile Home — Full Scroll (Live Money) | [PNG](screens/15-mobile-and-tablet/15-1-mobile-home-full-scroll-live-money.png) | [TSX](jsx/15-mobile-and-tablet/15-1-mobile-home-full-scroll-live-money.tsx) |
| 15.2 · Mobile Approvals & Phone Code Sheet | [PNG](screens/15-mobile-and-tablet/15-2-mobile-approvals-phone-code-sheet.png) | [TSX](jsx/15-mobile-and-tablet/15-2-mobile-approvals-phone-code-sheet.tsx) |
| 15.3 · Mobile Option Chain, Paused & Drawer | [PNG](screens/15-mobile-and-tablet/15-3-mobile-option-chain-paused-strike-drawer.png) | [TSX](jsx/15-mobile-and-tablet/15-3-mobile-option-chain-paused-strike-drawer.tsx) |
| 15.4 · Mobile Emergency Stop & 13-View Menu | [PNG](screens/15-mobile-and-tablet/15-4-mobile-emergency-stop-13-view-menu.png) | [TSX](jsx/15-mobile-and-tablet/15-4-mobile-emergency-stop-13-view-menu.tsx) |
| 15.5 · Tablet Home — Side-by-Side & Rail | [PNG](screens/15-mobile-and-tablet/15-5-tablet-home-side-by-side-collapsible-rail.png) | [TSX](jsx/15-mobile-and-tablet/15-5-tablet-home-side-by-side-collapsible-rail.tsx) |
| 15.6 · Mobile — Trade Journal (Periods, Grouping & Timing Scorecard) | [PNG](screens/15-mobile-and-tablet/15-6-mobile-trade-journal-periods-timing.png) | [TSX](jsx/15-mobile-and-tablet/15-6-mobile-trade-journal-periods-timing.tsx) |
| 15.7 · Mobile — Pre-Market Risk, Contiguous Windows & Data Readiness | [PNG](screens/15-mobile-and-tablet/15-7-mobile-premarket-risk-windows-readiness.png) | [TSX](jsx/15-mobile-and-tablet/15-7-mobile-premarket-risk-windows-readiness.tsx) |
| 15.8 · Tablet — Trade Journal & Live Top-20 Conviction Split View | [PNG](screens/15-mobile-and-tablet/15-8-tablet-journal-top20-split-view.png) | [TSX](jsx/15-mobile-and-tablet/15-8-tablet-journal-top20-split-view.tsx) |
