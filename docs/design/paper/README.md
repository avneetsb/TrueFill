# TrueFill — Bundled UI Design Book (187 Full-Page Scrollable Screens)

This folder ships the complete, plain-English **TrueFill Operator Command Center** UI designs directly inside the repository across all **20 hierarchically ordered pages (`00`–`19`)** and **187 full-page scrollable screens** so every screen, permutation, edge case, empty/loading/error state, modal, hidden drawer, responsive Mobile (`390px`) / Tablet (`768px`) layout, Control Plane console (`01 · Login, Auth & Security`, `15 · Broker Hub`, `16 · Secret Vault`, `17 · Logs & Monitor`), and Local AI Engine (`14.10`) stays versioned alongside the specs and code (`ADR-UI-04`, `ADR-UI-05`, `ADR-UI-06`).

> **Back to documentation:** [TrueFill Master Hub](../../README.md) · [UI Operator Command Center Spec](../../spec/components/UI_operator_command_center.md)

---

## Quick Downloads & Core Files

| Artifact | Purpose |
| :--- | :--- |
| [TrueFill_UI_Design_Book.pdf](TrueFill_UI_Design_Book.pdf) | Printable visual reference book |
| [tokens.json](tokens.json) | All **93** semantic design tokens (obsidian dark surfaces, Okabe-Ito colorblind-safe pair, `Inter` & `JetBrains Mono` typography, spacing, and 5-step radii) |
| `screens/` | **187** full-resolution PNG exports (`2x` Retina) organized across all **20** hierarchical pages (`00`–`19`) |
| `jsx/` | **187** exported Tailwind JSX layout modules mirroring every screen (`00`–`19`) |
| `components/` | **20** reusable shared UI component modules |

---

## Complete Screen Catalog (187 Full-Page Screens Across 20 Pages)

### 00 · Design System & Components (5 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 00.1 · Colors, Fonts, Ligatures & Spacing System | [PNG](screens/00/00-1-colors-fonts-ligatures-and-spacing-system.png) | [TSX](jsx/00/00-1-colors-fonts-ligatures-and-spacing-system.tsx) |
| 00.2 · Reusable Common Component Library (20 Parts) | [PNG](screens/00/00-2-reusable-common-component-library-20-parts.png) | [TSX](jsx/00/00-2-reusable-common-component-library-20-parts.tsx) |
| 00.3 · States Catalog — Empty, Null, Partial & Error | [PNG](screens/00/00-3-states-catalog-empty-null-partial-and-error.png) | [TSX](jsx/00/00-3-states-catalog-empty-null-partial-and-error.tsx) |
| 00.4 · Motion, Charts, Scrollbars & Responsive Guide | [PNG](screens/00/00-4-motion-charts-scrollbars-and-responsive-guide.png) | [TSX](jsx/00/00-4-motion-charts-scrollbars-and-responsive-guide.tsx) |
| 00.5 · Colorblind Palette & 17-View System | [PNG](screens/00/00-5-colorblind-palette-and-17-view-system.png) | [TSX](jsx/00/00-5-colorblind-palette-and-17-view-system.tsx) |

### 01 · Login, Auth & Security (9 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 01.1 · Global Login Gate | [PNG](screens/01/01-1-global-login-gate.png) | [TSX](jsx/01/01-1-global-login-gate.tsx) |
| 01.2 · First-Time Operator Setup | [PNG](screens/01/01-2-first-time-operator-setup.png) | [TSX](jsx/01/01-2-first-time-operator-setup.tsx) |
| 01.3 · Idle Lock, Lockout & 401_403 | [PNG](screens/01/01-3-idle-lock-lockout-and-401-403.png) | [TSX](jsx/01/01-3-idle-lock-lockout-and-401-403.tsx) |
| 01.4 · Security & Sessions Console | [PNG](screens/01/01-4-security-and-sessions-console.png) | [TSX](jsx/01/01-4-security-and-sessions-console.tsx) |
| 01.5 · Auth & Security — Responsive Grid | [PNG](screens/01/01-5-auth-and-security-responsive-grid.png) | [TSX](jsx/01/01-5-auth-and-security-responsive-grid.tsx) |
| 01.6 · Recovery Sign-In, Password & Passkey | [PNG](screens/01/01-6-recovery-sign-in-password-and-passkey.png) | [TSX](jsx/01/01-6-recovery-sign-in-password-and-passkey.tsx) |
| 01.7 · Scoped API Keys & Audit Filters | [PNG](screens/01/01-7-scoped-api-keys-and-audit-filters.png) | [TSX](jsx/01/01-7-scoped-api-keys-and-audit-filters.tsx) |
| 01.8 · Mobile — Login, Idle Lock & Security | [PNG](screens/01/01-8-mobile-login-idle-lock-and-security.png) | [TSX](jsx/01/01-8-mobile-login-idle-lock-and-security.tsx) |
| 01.9 · Tablet — Login Gate & Security Split | [PNG](screens/01/01-9-tablet-login-gate-and-security-split.png) | [TSX](jsx/01/01-9-tablet-login-gate-and-security-split.tsx) |

### 02 · Home (11 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 02.1 · Home — Full Page (Live Money) | [PNG](screens/02/02-1-home-full-page-live-money.png) | [TSX](jsx/02/02-1-home-full-page-live-money.tsx) |
| 02.2 · Home — Edge Cases & Warnings | [PNG](screens/02/02-2-home-edge-cases-and-warnings.png) | [TSX](jsx/02/02-2-home-edge-cases-and-warnings.tsx) |
| 02.3 · Home — Empty, Loading & Errors | [PNG](screens/02/02-3-home-empty-loading-and-errors.png) | [TSX](jsx/02/02-3-home-empty-loading-and-errors.tsx) |
| 02.4 · Home — Modals, Drawers & Rail | [PNG](screens/02/02-4-home-modals-drawers-and-rail.png) | [TSX](jsx/02/02-4-home-modals-drawers-and-rail.tsx) |
| 02.5 · Home — Practice Mode (Paper) | [PNG](screens/02/02-5-home-practice-mode-paper.png) | [TSX](jsx/02/02-5-home-practice-mode-paper.tsx) |
| 02.6 · Home — Pre-Market & CAS Lockout | [PNG](screens/02/02-6-home-pre-market-and-cas-lockout.png) | [TSX](jsx/02/02-6-home-pre-market-and-cas-lockout.tsx) |
| 02.7 · Home — Top-20 Conviction Matrix | [PNG](screens/02/02-7-home-top-20-conviction-matrix.png) | [TSX](jsx/02/02-7-home-top-20-conviction-matrix.tsx) |
| 02.8 · Home — Emergency Stop Active (Halted) | [PNG](screens/02/02-8-home-emergency-stop-active-halted.png) | [TSX](jsx/02/02-8-home-emergency-stop-active-halted.tsx) |
| 02.9 · Home — Market Closed / Holiday Summary | [PNG](screens/02/02-9-home-market-closed-holiday-summary.png) | [TSX](jsx/02/02-9-home-market-closed-holiday-summary.tsx) |
| 02.10 · Home — Mobile (Live & Practice) | [PNG](screens/02/02-10-home-mobile-live-and-practice.png) | [TSX](jsx/02/02-10-home-mobile-live-and-practice.tsx) |
| 02.11 · Home — Tablet (3-Broker Split) | [PNG](screens/02/02-11-home-tablet-3-broker-split.png) | [TSX](jsx/02/02-11-home-tablet-3-broker-split.tsx) |

### 03 · Option Chain (10 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 03.1 · Option Chain — Full Page (NIFTY Live) | [PNG](screens/03/03-1-option-chain-full-page-nifty-live.png) | [TSX](jsx/03/03-1-option-chain-full-page-nifty-live.tsx) |
| 03.2 · Option Chain — Edge Cases & Warnings | [PNG](screens/03/03-2-option-chain-edge-cases-and-warnings.png) | [TSX](jsx/03/03-2-option-chain-edge-cases-and-warnings.tsx) |
| 03.3 · Option Chain — Empty, Loading & Errors | [PNG](screens/03/03-3-option-chain-empty-loading-and-errors.png) | [TSX](jsx/03/03-3-option-chain-empty-loading-and-errors.tsx) |
| 03.4 · Option Chain — Modals, Drawers & Rail | [PNG](screens/03/03-4-option-chain-modals-drawers-and-rail.png) | [TSX](jsx/03/03-4-option-chain-modals-drawers-and-rail.tsx) |
| 03.5 · Option Chain — Expiry Day (+2% ELM) | [PNG](screens/03/03-5-option-chain-expiry-day-2-elm.png) | [TSX](jsx/03/03-5-option-chain-expiry-day-2-elm.tsx) |
| 03.6 · Option Chain — MCX Commodities (Fyers) | [PNG](screens/03/03-6-option-chain-mcx-commodities-fyers.png) | [TSX](jsx/03/03-6-option-chain-mcx-commodities-fyers.tsx) |
| 03.7 · Option Chain — Payoff Curve & Smile | [PNG](screens/03/03-7-option-chain-payoff-curve-and-smile.png) | [TSX](jsx/03/03-7-option-chain-payoff-curve-and-smile.tsx) |
| 03.8 · Option Chain — Index Switch & Backfill | [PNG](screens/03/03-8-option-chain-index-switch-and-backfill.png) | [TSX](jsx/03/03-8-option-chain-index-switch-and-backfill.tsx) |
| 03.9 · Option Chain — Mobile Strike Ladder | [PNG](screens/03/03-9-option-chain-mobile-strike-ladder.png) | [TSX](jsx/03/03-9-option-chain-mobile-strike-ladder.tsx) |
| 03.10 · Option Chain — Tablet Chain & Smile | [PNG](screens/03/03-10-option-chain-tablet-chain-and-smile.png) | [TSX](jsx/03/03-10-option-chain-tablet-chain-and-smile.tsx) |

### 04 · Approvals & Alerts (9 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 04.1 · Approvals — Full Page (Pending Queue) | [PNG](screens/04/04-1-approvals-full-page-pending-queue.png) | [TSX](jsx/04/04-1-approvals-full-page-pending-queue.tsx) |
| 04.2 · Approvals — Edge Cases & Locked States | [PNG](screens/04/04-2-approvals-edge-cases-and-locked-states.png) | [TSX](jsx/04/04-2-approvals-edge-cases-and-locked-states.tsx) |
| 04.3 · Approvals — Empty, Loading & Errors | [PNG](screens/04/04-3-approvals-empty-loading-and-errors.png) | [TSX](jsx/04/04-3-approvals-empty-loading-and-errors.tsx) |
| 04.4 · Approvals — Modals, Drawers & Controls | [PNG](screens/04/04-4-approvals-modals-drawers-and-controls.png) | [TSX](jsx/04/04-4-approvals-modals-drawers-and-controls.tsx) |
| 04.5 · Approvals — Alert Feed & Channels | [PNG](screens/04/04-5-approvals-alert-feed-and-channels.png) | [TSX](jsx/04/04-5-approvals-alert-feed-and-channels.tsx) |
| 04.6 · Approvals — Decision Audit Log | [PNG](screens/04/04-6-approvals-decision-audit-log.png) | [TSX](jsx/04/04-6-approvals-decision-audit-log.tsx) |
| 04.7 · Approvals — Reduce Size & Webhook Log | [PNG](screens/04/04-7-approvals-reduce-size-and-webhook-log.png) | [TSX](jsx/04/04-7-approvals-reduce-size-and-webhook-log.tsx) |
| 04.8 · Approvals — Mobile Queue & Phone Code | [PNG](screens/04/04-8-approvals-mobile-queue-and-phone-code.png) | [TSX](jsx/04/04-8-approvals-mobile-queue-and-phone-code.tsx) |
| 04.9 · Approvals — Tablet Queue & Detail | [PNG](screens/04/04-9-approvals-tablet-queue-and-detail.png) | [TSX](jsx/04/04-9-approvals-tablet-queue-and-detail.tsx) |

### 05 · Risk & Rules (9 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 05.1 · Risk & Rules — Full Page (Healthy) | [PNG](screens/05/05-1-risk-and-rules-full-page-healthy.png) | [TSX](jsx/05/05-1-risk-and-rules-full-page-healthy.tsx) |
| 05.2 · Risk & Rules — Edge Cases & Warnings | [PNG](screens/05/05-2-risk-and-rules-edge-cases-and-warnings.png) | [TSX](jsx/05/05-2-risk-and-rules-edge-cases-and-warnings.tsx) |
| 05.3 · Risk & Rules — Empty, Loading & Errors | [PNG](screens/05/05-3-risk-and-rules-empty-loading-and-errors.png) | [TSX](jsx/05/05-3-risk-and-rules-empty-loading-and-errors.tsx) |
| 05.4 · Risk & Rules — Modals & Drawers | [PNG](screens/05/05-4-risk-and-rules-modals-and-drawers.png) | [TSX](jsx/05/05-4-risk-and-rules-modals-and-drawers.tsx) |
| 05.5 · Risk & Rules — Pre-Market Funds Sheet | [PNG](screens/05/05-5-risk-and-rules-pre-market-funds-sheet.png) | [TSX](jsx/05/05-5-risk-and-rules-pre-market-funds-sheet.tsx) |
| 05.6 · Risk & Rules — Windows, CAS & Limits | [PNG](screens/05/05-6-risk-and-rules-windows-cas-and-limits.png) | [TSX](jsx/05/05-6-risk-and-rules-windows-cas-and-limits.tsx) |
| 05.7 · Risk — What-If Margin & Limit Loosen | [PNG](screens/05/05-7-risk-what-if-margin-and-limit-loosen.png) | [TSX](jsx/05/05-7-risk-what-if-margin-and-limit-loosen.tsx) |
| 05.8 · Risk — Mobile Stress & Cash Cushion | [PNG](screens/05/05-8-risk-mobile-stress-and-cash-cushion.png) | [TSX](jsx/05/05-8-risk-mobile-stress-and-cash-cushion.tsx) |
| 05.9 · Risk — Tablet Heatmap & Rules Split | [PNG](screens/05/05-9-risk-tablet-heatmap-and-rules-split.png) | [TSX](jsx/05/05-9-risk-tablet-heatmap-and-rules-split.tsx) |

### 06 · Daily Tasks & Storage (9 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 06.1 · Daily Tasks — Full Page (Running) | [PNG](screens/06/06-1-daily-tasks-full-page-running.png) | [TSX](jsx/06/06-1-daily-tasks-full-page-running.tsx) |
| 06.2 · Daily Tasks — Edge Cases & Low Disk | [PNG](screens/06/06-2-daily-tasks-edge-cases-and-low-disk.png) | [TSX](jsx/06/06-2-daily-tasks-edge-cases-and-low-disk.tsx) |
| 06.3 · Daily Tasks — Empty, Loading & Errors | [PNG](screens/06/06-3-daily-tasks-empty-loading-and-errors.png) | [TSX](jsx/06/06-3-daily-tasks-empty-loading-and-errors.tsx) |
| 06.4 · Daily Tasks — Modals & Drawers | [PNG](screens/06/06-4-daily-tasks-modals-and-drawers.png) | [TSX](jsx/06/06-4-daily-tasks-modals-and-drawers.tsx) |
| 06.5 · Daily Tasks — 5-Yr Rules Ledger | [PNG](screens/06/06-5-daily-tasks-5-yr-rules-ledger.png) | [TSX](jsx/06/06-5-daily-tasks-5-yr-rules-ledger.tsx) |
| 06.6 · Daily Tasks — History & Checkpoints | [PNG](screens/06/06-6-daily-tasks-history-and-checkpoints.png) | [TSX](jsx/06/06-6-daily-tasks-history-and-checkpoints.tsx) |
| 06.7 · Daily Tasks — Live Log & Speed Test | [PNG](screens/06/06-7-daily-tasks-live-log-and-speed-test.png) | [TSX](jsx/06/06-7-daily-tasks-live-log-and-speed-test.tsx) |
| 06.8 · Daily Tasks — Mobile Checklist & Disk | [PNG](screens/06/06-8-daily-tasks-mobile-checklist-and-disk.png) | [TSX](jsx/06/06-8-daily-tasks-mobile-checklist-and-disk.tsx) |
| 06.9 · Daily Tasks — Tablet DAG & Storage | [PNG](screens/06/06-9-daily-tasks-tablet-dag-and-storage.png) | [TSX](jsx/06/06-9-daily-tasks-tablet-dag-and-storage.tsx) |

### 07 · Strategy Discovery (9 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 07.1 · Strategy Discovery — Backtests | [PNG](screens/07/07-1-strategy-discovery-backtests.png) | [TSX](jsx/07/07-1-strategy-discovery-backtests.tsx) |
| 07.2 · Strategy Discovery — Zero Winners | [PNG](screens/07/07-2-strategy-discovery-zero-winners.png) | [TSX](jsx/07/07-2-strategy-discovery-zero-winners.tsx) |
| 07.3 · Strategy Discovery — Empty & Errors | [PNG](screens/07/07-3-strategy-discovery-empty-and-errors.png) | [TSX](jsx/07/07-3-strategy-discovery-empty-and-errors.tsx) |
| 07.4 · Strategy Discovery — Modals & Rail | [PNG](screens/07/07-4-strategy-discovery-modals-and-rail.png) | [TSX](jsx/07/07-4-strategy-discovery-modals-and-rail.tsx) |
| 07.5 · Strategy Discovery — Top-20 Queue | [PNG](screens/07/07-5-strategy-discovery-top-20-queue.png) | [TSX](jsx/07/07-5-strategy-discovery-top-20-queue.tsx) |
| 07.6 · Strategy Discovery — 6-Pillar Matrix | [PNG](screens/07/07-6-strategy-discovery-6-pillar-matrix.png) | [TSX](jsx/07/07-6-strategy-discovery-6-pillar-matrix.tsx) |
| 07.7 · Strategy — Start Run & Fill Calibration | [PNG](screens/07/07-7-strategy-start-run-and-fill-calibration.png) | [TSX](jsx/07/07-7-strategy-start-run-and-fill-calibration.tsx) |
| 07.8 · Strategy — Mobile Cards & Quality | [PNG](screens/07/07-8-strategy-mobile-cards-and-quality.png) | [TSX](jsx/07/07-8-strategy-mobile-cards-and-quality.tsx) |
| 07.9 · Strategy — Tablet Rule Tree & Queue | [PNG](screens/07/07-9-strategy-tablet-rule-tree-and-queue.png) | [TSX](jsx/07/07-9-strategy-tablet-rule-tree-and-queue.tsx) |

### 08 · Trade Journal (17 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 08.1 · Trade Journal — Full Page (Monthly) | [PNG](screens/08/08-1-trade-journal-full-page-monthly.png) | [TSX](jsx/08/08-1-trade-journal-full-page-monthly.tsx) |
| 08.2 · Trade Journal — Timing Leaks & Reconcile | [PNG](screens/08/08-2-trade-journal-timing-leaks-and-reconcile.png) | [TSX](jsx/08/08-2-trade-journal-timing-leaks-and-reconcile.tsx) |
| 08.3 · Trade Journal — Empty, Loading & Errors | [PNG](screens/08/08-3-trade-journal-empty-loading-and-errors.png) | [TSX](jsx/08/08-3-trade-journal-empty-loading-and-errors.tsx) |
| 08.4 · Trade Journal — Modals, Drawers & Rail | [PNG](screens/08/08-4-trade-journal-modals-drawers-and-rail.png) | [TSX](jsx/08/08-4-trade-journal-modals-drawers-and-rail.tsx) |
| 08.5 · Trade Journal — Daily Period & Costs | [PNG](screens/08/08-5-trade-journal-daily-period-and-costs.png) | [TSX](jsx/08/08-5-trade-journal-daily-period-and-costs.tsx) |
| 08.6 · Trade Journal — Weekly Period View | [PNG](screens/08/08-6-trade-journal-weekly-period-view.png) | [TSX](jsx/08/08-6-trade-journal-weekly-period-view.tsx) |
| 08.7 · Trade Journal — Yearly 12-Month Matrix | [PNG](screens/08/08-7-trade-journal-yearly-12-month-matrix.png) | [TSX](jsx/08/08-7-trade-journal-yearly-12-month-matrix.tsx) |
| 08.8 · Trade Journal — Grouped by Broker | [PNG](screens/08/08-8-trade-journal-grouped-by-broker.png) | [TSX](jsx/08/08-8-trade-journal-grouped-by-broker.tsx) |
| 08.9 · Trade Journal — Grouped by Strategy | [PNG](screens/08/08-9-trade-journal-grouped-by-strategy.png) | [TSX](jsx/08/08-9-trade-journal-grouped-by-strategy.tsx) |
| 08.10 · Trade Journal — Grouped by Symbol | [PNG](screens/08/08-10-trade-journal-grouped-by-symbol.png) | [TSX](jsx/08/08-10-trade-journal-grouped-by-symbol.tsx) |
| 08.11 · Trade Journal — Per-Trade Deep Dive | [PNG](screens/08/08-11-trade-journal-per-trade-deep-dive.png) | [TSX](jsx/08/08-11-trade-journal-per-trade-deep-dive.tsx) |
| 08.12 · Trade Journal — Model vs Strategy | [PNG](screens/08/08-12-trade-journal-model-vs-strategy.png) | [TSX](jsx/08/08-12-trade-journal-model-vs-strategy.tsx) |
| 08.13 · Trade Journal — RL Evolution Timeline | [PNG](screens/08/08-13-trade-journal-rl-evolution-timeline.png) | [TSX](jsx/08/08-13-trade-journal-rl-evolution-timeline.tsx) |
| 08.14 · Trade Journal — Skipped & Replay | [PNG](screens/08/08-14-trade-journal-skipped-and-replay.png) | [TSX](jsx/08/08-14-trade-journal-skipped-and-replay.tsx) |
| 08.15 · Trade Journal — Mood, Hour & Tags | [PNG](screens/08/08-15-trade-journal-mood-hour-and-tags.png) | [TSX](jsx/08/08-15-trade-journal-mood-hour-and-tags.tsx) |
| 08.16 · Trade Journal — Mobile Scorecard | [PNG](screens/08/08-16-trade-journal-mobile-scorecard.png) | [TSX](jsx/08/08-16-trade-journal-mobile-scorecard.tsx) |
| 08.17 · Trade Journal — Tablet Deep-Dive Split | [PNG](screens/08/08-17-trade-journal-tablet-deep-dive-split.png) | [TSX](jsx/08/08-17-trade-journal-tablet-deep-dive-split.tsx) |

### 09 · AI & Market Mood (9 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 09.1 · AI & Market Mood — Full Page | [PNG](screens/09/09-1-ai-and-market-mood-full-page.png) | [TSX](jsx/09/09-1-ai-and-market-mood-full-page.tsx) |
| 09.2 · AI & Market Mood — Edge Fallbacks | [PNG](screens/09/09-2-ai-and-market-mood-edge-fallbacks.png) | [TSX](jsx/09/09-2-ai-and-market-mood-edge-fallbacks.tsx) |
| 09.3 · AI & Market Mood — Empty & Errors | [PNG](screens/09/09-3-ai-and-market-mood-empty-and-errors.png) | [TSX](jsx/09/09-3-ai-and-market-mood-empty-and-errors.tsx) |
| 09.4 · AI & Market Mood — Modals & Drawers | [PNG](screens/09/09-4-ai-and-market-mood-modals-and-drawers.png) | [TSX](jsx/09/09-4-ai-and-market-mood-modals-and-drawers.tsx) |
| 09.5 · AI & Market Mood — Market Structure | [PNG](screens/09/09-5-ai-and-market-mood-market-structure.png) | [TSX](jsx/09/09-5-ai-and-market-mood-market-structure.tsx) |
| 09.6 · AI & Market Mood — Training & RL Gate | [PNG](screens/09/09-6-ai-and-market-mood-training-and-rl-gate.png) | [TSX](jsx/09/09-6-ai-and-market-mood-training-and-rl-gate.tsx) |
| 09.7 · AI — Pause Discovery, Budgets & Reset | [PNG](screens/09/09-7-ai-pause-discovery-budgets-and-reset.png) | [TSX](jsx/09/09-7-ai-pause-discovery-budgets-and-reset.tsx) |
| 09.8 · AI — Mobile Mood & Practice Funnel | [PNG](screens/09/09-8-ai-mobile-mood-and-practice-funnel.png) | [TSX](jsx/09/09-8-ai-mobile-mood-and-practice-funnel.tsx) |
| 09.9 · AI — Tablet Radar & Budgets Split | [PNG](screens/09/09-9-ai-tablet-radar-and-budgets-split.png) | [TSX](jsx/09/09-9-ai-tablet-radar-and-budgets-split.tsx) |

### 10 · Live Promotions (9 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 10.1 · Live Promotions — Full Page (Funnel) | [PNG](screens/10/10-1-live-promotions-full-page-funnel.png) | [TSX](jsx/10/10-1-live-promotions-full-page-funnel.tsx) |
| 10.2 · Live Promotions — Winding Down States | [PNG](screens/10/10-2-live-promotions-winding-down-states.png) | [TSX](jsx/10/10-2-live-promotions-winding-down-states.tsx) |
| 10.3 · Live Promotions — Empty & Errors | [PNG](screens/10/10-3-live-promotions-empty-and-errors.png) | [TSX](jsx/10/10-3-live-promotions-empty-and-errors.tsx) |
| 10.4 · Live Promotions — Modals & Drawers | [PNG](screens/10/10-4-live-promotions-modals-and-drawers.png) | [TSX](jsx/10/10-4-live-promotions-modals-and-drawers.tsx) |
| 10.5 · Live Promotions — Active Live Board | [PNG](screens/10/10-5-live-promotions-active-live-board.png) | [TSX](jsx/10/10-5-live-promotions-active-live-board.tsx) |
| 10.6 · Live Promotions — Retired Archive | [PNG](screens/10/10-6-live-promotions-retired-archive.png) | [TSX](jsx/10/10-6-live-promotions-retired-archive.tsx) |
| 10.7 · Promotions — 11-Item Checklist & Retire | [PNG](screens/10/10-7-promotions-11-item-checklist-and-retire.png) | [TSX](jsx/10/10-7-promotions-11-item-checklist-and-retire.tsx) |
| 10.8 · Promotions — Mobile Funnel & Sheet | [PNG](screens/10/10-8-promotions-mobile-funnel-and-sheet.png) | [TSX](jsx/10/10-8-promotions-mobile-funnel-and-sheet.tsx) |
| 10.9 · Promotions — Tablet Ladder & Allocation | [PNG](screens/10/10-9-promotions-tablet-ladder-and-allocation.png) | [TSX](jsx/10/10-9-promotions-tablet-ladder-and-allocation.tsx) |

### 11 · Tax & ITR (9 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 11.1 · Tax & ITR — Full Page (FY & CA Pack) | [PNG](screens/11/11-1-tax-and-itr-full-page-fy-and-ca-pack.png) | [TSX](jsx/11/11-1-tax-and-itr-full-page-fy-and-ca-pack.tsx) |
| 11.2 · Tax & ITR — Edge Cases & Mismatches | [PNG](screens/11/11-2-tax-and-itr-edge-cases-and-mismatches.png) | [TSX](jsx/11/11-2-tax-and-itr-edge-cases-and-mismatches.tsx) |
| 11.3 · Tax & ITR — Empty, Loading & Errors | [PNG](screens/11/11-3-tax-and-itr-empty-loading-and-errors.png) | [TSX](jsx/11/11-3-tax-and-itr-empty-loading-and-errors.tsx) |
| 11.4 · Tax & ITR — Modals & Drawers | [PNG](screens/11/11-4-tax-and-itr-modals-and-drawers.png) | [TSX](jsx/11/11-4-tax-and-itr-modals-and-drawers.tsx) |
| 11.5 · Tax & ITR — Speculative vs F&O_MCX | [PNG](screens/11/11-5-tax-and-itr-speculative-vs-fando-mcx.png) | [TSX](jsx/11/11-5-tax-and-itr-speculative-vs-fando-mcx.tsx) |
| 11.6 · Tax & ITR — AIS_TIS & Family PAN | [PNG](screens/11/11-6-tax-and-itr-ais-tis-and-family-pan.png) | [TSX](jsx/11/11-6-tax-and-itr-ais-tis-and-family-pan.tsx) |
| 11.7 · Tax — CSV Upload, Diff & Lock FY | [PNG](screens/11/11-7-tax-csv-upload-diff-and-lock-fy.png) | [TSX](jsx/11/11-7-tax-csv-upload-diff-and-lock-fy.tsx) |
| 11.8 · Tax — Mobile Summary & CA Pack | [PNG](screens/11/11-8-tax-mobile-summary-and-ca-pack.png) | [TSX](jsx/11/11-8-tax-mobile-summary-and-ca-pack.tsx) |
| 11.9 · Tax — Tablet Gains & Reconciliation | [PNG](screens/11/11-9-tax-tablet-gains-and-reconciliation.png) | [TSX](jsx/11/11-9-tax-tablet-gains-and-reconciliation.tsx) |

### 12 · Symbol Picker (9 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 12.1 · Symbol Picker — Full Page (Top Picks) | [PNG](screens/12/12-1-symbol-picker-full-page-top-picks.png) | [TSX](jsx/12/12-1-symbol-picker-full-page-top-picks.tsx) |
| 12.2 · Symbol Picker — Edge Cases & Warnings | [PNG](screens/12/12-2-symbol-picker-edge-cases-and-warnings.png) | [TSX](jsx/12/12-2-symbol-picker-edge-cases-and-warnings.tsx) |
| 12.3 · Symbol Picker — Empty & Errors | [PNG](screens/12/12-3-symbol-picker-empty-and-errors.png) | [TSX](jsx/12/12-3-symbol-picker-empty-and-errors.tsx) |
| 12.4 · Symbol Picker — Modals & Drawers | [PNG](screens/12/12-4-symbol-picker-modals-and-drawers.png) | [TSX](jsx/12/12-4-symbol-picker-modals-and-drawers.tsx) |
| 12.5 · Symbol Picker — Excluded (PCA_T2T_Ban) | [PNG](screens/12/12-5-symbol-picker-excluded-pca-t2t-ban.png) | [TSX](jsx/12/12-5-symbol-picker-excluded-pca-t2t-ban.tsx) |
| 12.6 · Symbol Picker — 5-Yr F&O History | [PNG](screens/12/12-6-symbol-picker-5-yr-fando-history.png) | [TSX](jsx/12/12-6-symbol-picker-5-yr-fando-history.tsx) |
| 12.7 · Symbol Picker — Pin_Exclude & Disk | [PNG](screens/12/12-7-symbol-picker-pin-exclude-and-disk.png) | [TSX](jsx/12/12-7-symbol-picker-pin-exclude-and-disk.tsx) |
| 12.8 · Symbol Picker — Mobile Watchlist | [PNG](screens/12/12-8-symbol-picker-mobile-watchlist.png) | [TSX](jsx/12/12-8-symbol-picker-mobile-watchlist.tsx) |
| 12.9 · Symbol Picker — Tablet Ranks & Locks | [PNG](screens/12/12-9-symbol-picker-tablet-ranks-and-locks.png) | [TSX](jsx/12/12-9-symbol-picker-tablet-ranks-and-locks.tsx) |

### 13 · Data Analytics & Readiness (9 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 13.1 · Data Analytics — Full Page (Coverage, Gaps & 4-Stage Readiness) | [PNG](screens/13/13-1-data-analytics-full-page-coverage-gaps-and-4-stage-readiness.png) | [TSX](jsx/13/13-1-data-analytics-full-page-coverage-gaps-and-4-stage-readiness.tsx) |
| 13.2 · Data Analytics — Edge Cases & Blocked Readiness Alerts | [PNG](screens/13/13-2-data-analytics-edge-cases-and-blocked-readiness-alerts.png) | [TSX](jsx/13/13-2-data-analytics-edge-cases-and-blocked-readiness-alerts.tsx) |
| 13.3 · Data Analytics — Empty, First-Time, Loading & Error States | [PNG](screens/13/13-3-data-analytics-empty-first-time-loading-and-error-states.png) | [TSX](jsx/13/13-3-data-analytics-empty-first-time-loading-and-error-states.tsx) |
| 13.4 · Data Analytics — Popups, Hidden Drawers, Collapsed Rail & Interactions | [PNG](screens/13/13-4-data-analytics-popups-hidden-drawers-collapsed-rail-and-interact.png) | [TSX](jsx/13/13-4-data-analytics-popups-hidden-drawers-collapsed-rail-and-interact.tsx) |
| 13.5 · Data Analytics — 5-Year Historical Coverage Matrix (2021–2026) & Rules | [PNG](screens/13/13-5-data-analytics-5-year-historical-coverage-matrix-2021-2026-and-r.png) | [TSX](jsx/13/13-5-data-analytics-5-year-historical-coverage-matrix-2021-2026-and-r.tsx) |
| 13.6 · Data Analytics — 4-Lane WebSocket Health, Failover & Feed Quality | [PNG](screens/13/13-6-data-analytics-4-lane-websocket-health-failover-and-feed-quality.png) | [TSX](jsx/13/13-6-data-analytics-4-lane-websocket-health-failover-and-feed-quality.tsx) |
| 13.7 · Data — Gap Backfill & Strike Grid | [PNG](screens/13/13-7-data-gap-backfill-and-strike-grid.png) | [TSX](jsx/13/13-7-data-gap-backfill-and-strike-grid.tsx) |
| 13.8 · Data — Mobile Readiness & Gaps | [PNG](screens/13/13-8-data-mobile-readiness-and-gaps.png) | [TSX](jsx/13/13-8-data-mobile-readiness-and-gaps.tsx) |
| 13.9 · Data — Tablet Coverage & 4-Lane WS | [PNG](screens/13/13-9-data-tablet-coverage-and-4-lane-ws.png) | [TSX](jsx/13/13-9-data-tablet-coverage-and-4-lane-ws.tsx) |

### 14 · This Machine & Backup (10 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 14.1 · This Machine — Full Page (Single Host) | [PNG](screens/14/14-1-this-machine-full-page-single-host.png) | [TSX](jsx/14/14-1-this-machine-full-page-single-host.tsx) |
| 14.2 · This Machine — Edge & Backup Alerts | [PNG](screens/14/14-2-this-machine-edge-and-backup-alerts.png) | [TSX](jsx/14/14-2-this-machine-edge-and-backup-alerts.tsx) |
| 14.3 · This Machine — Empty, Loading & Errors | [PNG](screens/14/14-3-this-machine-empty-loading-and-errors.png) | [TSX](jsx/14/14-3-this-machine-empty-loading-and-errors.tsx) |
| 14.4 · This Machine — Modals & Drawers | [PNG](screens/14/14-4-this-machine-modals-and-drawers.png) | [TSX](jsx/14/14-4-this-machine-modals-and-drawers.tsx) |
| 14.5 · This Machine — Cloud Linux VM Mode | [PNG](screens/14/14-5-this-machine-cloud-linux-vm-mode.png) | [TSX](jsx/14/14-5-this-machine-cloud-linux-vm-mode.tsx) |
| 14.6 · This Machine — Encrypted Backup Vault | [PNG](screens/14/14-6-this-machine-encrypted-backup-vault.png) | [TSX](jsx/14/14-6-this-machine-encrypted-backup-vault.tsx) |
| 14.7 · Machine — 20-Drill Grid & Cloud Move | [PNG](screens/14/14-7-machine-20-drill-grid-and-cloud-move.png) | [TSX](jsx/14/14-7-machine-20-drill-grid-and-cloud-move.tsx) |
| 14.8 · Machine — Mobile Gauges & Backup | [PNG](screens/14/14-8-machine-mobile-gauges-and-backup.png) | [TSX](jsx/14/14-8-machine-mobile-gauges-and-backup.tsx) |
| 14.9 · Machine — Tablet Host & Drills | [PNG](screens/14/14-9-machine-tablet-host-and-drills.png) | [TSX](jsx/14/14-9-machine-tablet-host-and-drills.tsx) |
| 14.10 · This Machine — Local AI Engine (Splash / oMLX) | [PNG](screens/14/14-10-this-machine-local-ai-engine-splash-omlx.png) | [TSX](jsx/14/14-10-this-machine-local-ai-engine-splash-omlx.tsx) |

### 15 · Broker Hub (10 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 15.1 · Broker Hub — Full Page (3 Connected) | [PNG](screens/15/15-1-broker-hub-full-page-3-connected.png) | [TSX](jsx/15/15-1-broker-hub-full-page-3-connected.tsx) |
| 15.2 · Broker Hub — Setup & Rotate Wizard | [PNG](screens/15/15-2-broker-hub-setup-and-rotate-wizard.png) | [TSX](jsx/15/15-2-broker-hub-setup-and-rotate-wizard.tsx) |
| 15.3 · Broker Hub — Daily OAuth & CAPTCHA | [PNG](screens/15/15-3-broker-hub-daily-oauth-and-captcha.png) | [TSX](jsx/15/15-3-broker-hub-daily-oauth-and-captcha.tsx) |
| 15.4 · Broker Hub — Edge Cases & Warnings | [PNG](screens/15/15-4-broker-hub-edge-cases-and-warnings.png) | [TSX](jsx/15/15-4-broker-hub-edge-cases-and-warnings.tsx) |
| 15.5 · Broker Hub — Empty, Onboarding & Errors | [PNG](screens/15/15-5-broker-hub-empty-onboarding-and-errors.png) | [TSX](jsx/15/15-5-broker-hub-empty-onboarding-and-errors.tsx) |
| 15.6 · Broker Hub — Probe Drawer & Modals | [PNG](screens/15/15-6-broker-hub-probe-drawer-and-modals.png) | [TSX](jsx/15/15-6-broker-hub-probe-drawer-and-modals.tsx) |
| 15.7 · Broker Hub — Responsive Overview | [PNG](screens/15/15-7-broker-hub-responsive-overview.png) | [TSX](jsx/15/15-7-broker-hub-responsive-overview.tsx) |
| 15.8 · Broker Hub — Mode Switch & Wipe Guard | [PNG](screens/15/15-8-broker-hub-mode-switch-and-wipe-guard.png) | [TSX](jsx/15/15-8-broker-hub-mode-switch-and-wipe-guard.tsx) |
| 15.9 · Broker Hub — Mobile Quick Reconnect | [PNG](screens/15/15-9-broker-hub-mobile-quick-reconnect.png) | [TSX](jsx/15/15-9-broker-hub-mobile-quick-reconnect.tsx) |
| 15.10 · Broker Hub — Tablet 3-Broker Split | [PNG](screens/15/15-10-broker-hub-tablet-3-broker-split.png) | [TSX](jsx/15/15-10-broker-hub-tablet-3-broker-split.tsx) |

### 16 · Secret Vault (8 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 16.1 · Secret Vault — Full Page (Unlocked) | [PNG](screens/16/16-1-secret-vault-full-page-unlocked.png) | [TSX](jsx/16/16-1-secret-vault-full-page-unlocked.tsx) |
| 16.2 · Secret Vault — Unlock & First Setup | [PNG](screens/16/16-2-secret-vault-unlock-and-first-setup.png) | [TSX](jsx/16/16-2-secret-vault-unlock-and-first-setup.tsx) |
| 16.3 · Secret Vault — Editor, Rollback & Seal | [PNG](screens/16/16-3-secret-vault-editor-rollback-and-seal.png) | [TSX](jsx/16/16-3-secret-vault-editor-rollback-and-seal.tsx) |
| 16.4 · Secret Vault — Dev-Mode & Errors | [PNG](screens/16/16-4-secret-vault-dev-mode-and-errors.png) | [TSX](jsx/16/16-4-secret-vault-dev-mode-and-errors.tsx) |
| 16.5 · Secret Vault — Responsive Overview | [PNG](screens/16/16-5-secret-vault-responsive-overview.png) | [TSX](jsx/16/16-5-secret-vault-responsive-overview.tsx) |
| 16.6 · Secret Vault — Test All, USB & Drift P0 | [PNG](screens/16/16-6-secret-vault-test-all-usb-and-drift-p0.png) | [TSX](jsx/16/16-6-secret-vault-test-all-usb-and-drift-p0.tsx) |
| 16.7 · Secret Vault — Mobile Unlock & Status | [PNG](screens/16/16-7-secret-vault-mobile-unlock-and-status.png) | [TSX](jsx/16/16-7-secret-vault-mobile-unlock-and-status.tsx) |
| 16.8 · Secret Vault — Tablet Inventory & USB | [PNG](screens/16/16-8-secret-vault-tablet-inventory-and-usb.png) | [TSX](jsx/16/16-8-secret-vault-tablet-inventory-and-usb.tsx) |

### 17 · Logs & Monitor (9 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 17.1 · Logs & Monitor — Full Page (Health) | [PNG](screens/17/17-1-logs-and-monitor-full-page-health.png) | [TSX](jsx/17/17-1-logs-and-monitor-full-page-health.tsx) |
| 17.2 · Logs & Monitor — Live Log Stream | [PNG](screens/17/17-2-logs-and-monitor-live-log-stream.png) | [TSX](jsx/17/17-2-logs-and-monitor-live-log-stream.tsx) |
| 17.3 · Logs & Monitor — Order Trace Waterfall | [PNG](screens/17/17-3-logs-and-monitor-order-trace-waterfall.png) | [TSX](jsx/17/17-3-logs-and-monitor-order-trace-waterfall.tsx) |
| 17.4 · Logs & Monitor — Degraded & Empty | [PNG](screens/17/17-4-logs-and-monitor-degraded-and-empty.png) | [TSX](jsx/17/17-4-logs-and-monitor-degraded-and-empty.tsx) |
| 17.5 · Logs & Monitor — Responsive Overview | [PNG](screens/17/17-5-logs-and-monitor-responsive-overview.png) | [TSX](jsx/17/17-5-logs-and-monitor-responsive-overview.tsx) |
| 17.6 · Monitor — Alerts, Silence & Bundle | [PNG](screens/17/17-6-monitor-alerts-silence-and-bundle.png) | [TSX](jsx/17/17-6-monitor-alerts-silence-and-bundle.tsx) |
| 17.7 · Monitor — Grafana Link & 90% Auto-Trim | [PNG](screens/17/17-7-monitor-grafana-link-and-90-auto-trim.png) | [TSX](jsx/17/17-7-monitor-grafana-link-and-90-auto-trim.tsx) |
| 17.8 · Monitor — Mobile Health & Error Tail | [PNG](screens/17/17-8-monitor-mobile-health-and-error-tail.png) | [TSX](jsx/17/17-8-monitor-mobile-health-and-error-tail.tsx) |
| 17.9 · Monitor — Tablet Metrics & Log Split | [PNG](screens/17/17-9-monitor-tablet-metrics-and-log-split.png) | [TSX](jsx/17/17-9-monitor-tablet-metrics-and-log-split.tsx) |

### 18 · Safety Modals & Error States (7 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 18.1 · Emergency Stop & Resume Checklist | [PNG](screens/18/18-1-emergency-stop-and-resume-checklist.png) | [TSX](jsx/18/18-1-emergency-stop-and-resume-checklist.tsx) |
| 18.2 · Phone Code, Paper→Live & Search | [PNG](screens/18/18-2-phone-code-paper-to-live-and-search.png) | [TSX](jsx/18/18-2-phone-code-paper-to-live-and-search.tsx) |
| 18.3 · Error Screens, Offline & Recovery Bar | [PNG](screens/18/18-3-error-screens-offline-and-recovery-bar.png) | [TSX](jsx/18/18-3-error-screens-offline-and-recovery-bar.tsx) |
| 18.4 · Pre-Market, CAS & Close-Only Flatten | [PNG](screens/18/18-4-pre-market-cas-and-close-only-flatten.png) | [TSX](jsx/18/18-4-pre-market-cas-and-close-only-flatten.tsx) |
| 18.5 · Cmd+K (17 Views), Colorblind & Re-Auth | [PNG](screens/18/18-5-cmd-k-17-views-colorblind-and-re-auth.png) | [TSX](jsx/18/18-5-cmd-k-17-views-colorblind-and-re-auth.tsx) |
| 18.6 · Mobile — Safety Modals & Offline Bar | [PNG](screens/18/18-6-mobile-safety-modals-and-offline-bar.png) | [TSX](jsx/18/18-6-mobile-safety-modals-and-offline-bar.tsx) |
| 18.7 · Tablet — Resume Checklist & Errors | [PNG](screens/18/18-7-tablet-resume-checklist-and-errors.png) | [TSX](jsx/18/18-7-tablet-resume-checklist-and-errors.tsx) |

### 19 · Mobile & Tablet App Shell (10 Screens)

| Screen | Visual Export | JSX Module |
| :--- | :--- | :--- |
| 19.1 · Mobile Home — Live Money | [PNG](screens/19/19-1-mobile-home-live-money.png) | [TSX](jsx/19/19-1-mobile-home-live-money.tsx) |
| 19.2 · Mobile Approvals & Phone Code Sheet | [PNG](screens/19/19-2-mobile-approvals-and-phone-code-sheet.png) | [TSX](jsx/19/19-2-mobile-approvals-and-phone-code-sheet.tsx) |
| 19.3 · Mobile Option Chain, Paused & Drawer | [PNG](screens/19/19-3-mobile-option-chain-paused-and-drawer.png) | [TSX](jsx/19/19-3-mobile-option-chain-paused-and-drawer.tsx) |
| 19.4 · Mobile Emergency Stop & 17-View Menu | [PNG](screens/19/19-4-mobile-emergency-stop-and-17-view-menu.png) | [TSX](jsx/19/19-4-mobile-emergency-stop-and-17-view-menu.tsx) |
| 19.5 · Tablet Home — Side-by-Side & Rail | [PNG](screens/19/19-5-tablet-home-side-by-side-and-rail.png) | [TSX](jsx/19/19-5-tablet-home-side-by-side-and-rail.tsx) |
| 19.6 · Mobile — Trade Journal | [PNG](screens/19/19-6-mobile-trade-journal.png) | [TSX](jsx/19/19-6-mobile-trade-journal.tsx) |
| 19.7 · Mobile — Risk & Readiness | [PNG](screens/19/19-7-mobile-risk-and-readiness.png) | [TSX](jsx/19/19-7-mobile-risk-and-readiness.tsx) |
| 19.8 · Tablet — Journal & Top-20 Split | [PNG](screens/19/19-8-tablet-journal-and-top-20-split.png) | [TSX](jsx/19/19-8-tablet-journal-and-top-20-split.tsx) |
| 19.9 · Mobile — Complete 17-View Menu Drawer | [PNG](screens/19/19-9-mobile-complete-17-view-menu-drawer.png) | [TSX](jsx/19/19-9-mobile-complete-17-view-menu-drawer.tsx) |
| 19.10 · Tablet — 17-View Drawer & Paused Shell | [PNG](screens/19/19-10-tablet-17-view-drawer-and-paused-shell.png) | [TSX](jsx/19/19-10-tablet-17-view-drawer-and-paused-shell.tsx) |
