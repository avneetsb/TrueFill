# UI — Plain-English Operator Command Center (React 19 Visual Cockpit)

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md) | [Bundled Paper UI Design Book](../design/paper/README.md)

| Metadata | Value |
|---|---|
| **Component ID** | `UI` |
| **Build Phase** | Progressive across Phases 1–4 (`UI v1` -> `UI v2` -> `UI v3` -> `UI v4`) |
| **Design Artifact Book** | [Bundled Paper UI Design Book](../design/paper/README.md) (`design/paper/` ships exported PNGs, JSX layouts, reusable components, design tokens, and the combined PDF directly inside the repo) |
| **Primary App** | `ui/` (React 19 + TypeScript 5 + Vite 6 + Tailwind v4 + shadcn/ui + TanStack Virtual + PWA v2 shell from `rust-app-scaffold v1.2.3`) |
| **Governance & Spec Counts** | `13` plain-English views · `102` Paper screens (`16` pages) · `93` semantic tokens · `20` shared components · `106` total `.md` docs · `24` components (`C01..C23 + UI`) · `22` `crates/tf-*` · `18` migrations (`m0007..m0024`, `120` tables) · `93` ADRs / `58` RFCs · `26` races (`RACE-01..RACE-26`) · `14` `ARCH-*` (`ARCH-01..ARCH-14`) · `20` chaos drills (`D01..D20`) · `18` external updaters · `370` beads (`298` atomic `< 5 min` tasks) · `~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap) |
| **13 Plain-English Views** | `Home` (`/`), `Option Chain` (`/chain`), `Approvals & Alerts` (`/action-center`), `Risk & Rules` (`/rms`), `Daily Tasks & Storage` (`/jobs`), `Strategy Discovery` (`/strategy-lab`), `Trade Journal` (`/journal`), `AI & Market Mood` (`/ml-autofactory`), `Live Promotions` (`/lifecycle`), `Tax & ITR` (`/tax`), `Symbol Picker` (`/screener`), `This Machine & Backup` (`/fleet`), `Data Analytics` (`/data-analytics`) |
| **Helper Modules (Developer)** | `SafetyHeader`, `ErrorBoundaries` (`SafetyHeaderErrorBoundary`, `RouteErrorBoundary`, `WidgetErrorBoundary`), `WsConflatedClient`, `HomeView`, `OptionChainView`, `ApprovalsAlertsView`, `RiskRulesView`, `DailyTasksStorageView`, `StrategyDiscoveryView`, `TradeJournalView`, `AiMarketMoodView`, `LivePromotionsView`, `TaxItrView`, `SymbolPickerView`, `MachineBackupView`, `DataAnalyticsView`, `ServiceWorkerV2` (`src/sw.ts`); backend `api_gateway::{ws_proxy, routes::oob_kill, openapi}` |
| **Service Binaries** | `tf-api-gateway` (`services/api-gateway`: OpenAPI 3.1 REST, `150 ms` conflated WS proxy, isolated `/oob-kill/trip`) + `tf-cli` (`bins/tf-cli`, symlink `truefill`: independent CLI fallback) |
| **Docker Containers** | `truefill-ui` (`alpine:3.23` + patched unprivileged `nginx:8080`), `truefill-ingress` (`caddy:2.11.9-alpine`, `:80/:443` via `compose.prod.yaml --profile tailnet`), `truefill-api-gateway` (`:3000`) |
| **SeaORM Migration ID(s)** | `m0020_tf_c20_chaos_ui_and_sql_roles.rs` (`ui_operator_preferences`, `ui_push_subscriptions`, `ui_saved_views`) + reads `m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` (`8` tables) + reads `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs` (`historical_rule_change_events`, `autonomous_rule_updater_runs`, `contiguous_trading_windows`, `premarket_broker_risk_plans`, `broker_conviction_rankings`, `short_margin_audit_logs`, `rate_limit_simulation_profiles`, `rate_limit_audit_snapshots`) |
| **Lint Policy** | Frontend: strict TypeScript (`strict: true`, `noUncheckedIndexedAccess`, zero `any`) + ESLint + Vitest (`make ui-check`) + Playwright visual/FPS/responsive QA (`make visual-qa`) + `make contracts` (`0` drift); Backend (`services/api-gateway`): `#![forbid(unsafe_code)]`, zero `.unwrap()`/`.expect()`/`panic!`/`await_holding_lock` |
| **Profitability Pillar** | Primary: **(D) Solo-Ops Automation**; Secondary: **(C) Capital Survival & Tail Protection** ([PRD_SOLO_PROFITABILITY_MISSION.md](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Upstream Deps** | Backend services `C01`–`C23` (strict read + authenticated command plane; **zero trading math in browser**) |
| **Downstream Users** | Solo Operator (Desktop browser, iPad, Mobile PWA via local HTTPS or private VPN HTTPS on a single auto-detected Mac or Cloud VM) |

---

## 1. PRD — Plain-English Purpose & Visual-First User Outcomes

### 1.1 Plain-English Problem Statement & Core Promise
A systematic trading desk fails when a solo operator has to decode internal engineering acronyms, raw JSON dumps, or cryptic code labels just to answer four everyday questions: *Am I in real-money or practice mode? How much money is at risk right now? Which single symbol is each broker allowed to trade? And can I stop everything in one tap?*

**The TrueFill Command Center (`UI`) is a calm, plain-English, visual-first trading desk.** Every label, tab, button, tooltip, and status badge is written for a human trader—**never exposing internal spec identifiers, database codes, or systems jargon**. Instead of walls of text, each of the **13 views** leads with crisp custom **SVG visual charts** (radial gauges, donut breakdowns, profit-and-loss waterfalls, probability area bands, heatmaps, and step funnels) backed by a dedicated **[Bundled Paper UI Design Book](../design/paper/README.md)** containing PNG mockups, JSX layouts, component specs, design tokens, and a combined printable PDF.

Behind the scenes, the browser performs **zero trading, option-pricing, margin, or tax math**. Every number arrives pre-computed and formatted from the Rust backend over typed OpenAPI contracts and a throttled live stream so scrolling stays smooth at `60 fps` even during busy expiry days.

### 1.2 Hard Plain-English Display Rule (`ADR-UI-04`)
> **ZERO Internal Engineering Jargon on Any Visible Screen:** User-facing UI labels, tabs, headers, charts, tooltips, notifications, and buttons MUST contain **NONE** of the following:
> - Component codes (`C01`..`C23`)
> - Architecture, race, or migration IDs (`RACE-*`, `ARCH-*`, `m0021`, `m0022`, etc.)
> - Protocol, storage, or algorithm acronyms (`TFWL`, `BLAKE3`, `pgvector`, `HNSW`, `BOCPD`, `S_prb`, `CompactL5`, `Float16`, `Valkey`, `NATS`) or bare `MAE/MFE` without a plain-English tooltip
>
> All technical IDs and backend contracts live strictly in **Developer / Backend Contract** sections (Section 6.3–6.6 below) and API schemas—never rendered verbatim to the operator.

| Forbidden Internal Term (Never Show in UI) | Required Plain-English Display Label |
|---|---|
| `C01..C23` / `C18 Promotion Dossier` / `C21 Tax Desk` / `C23 Analytics` | `Live Promotions` / `Tax & ITR` / `Strategy Discovery` / `Risk & Rules` / `Data Analytics` |
| `RACE-*` / `ARCH-*` / `m0021` / `m0022` | Plain explanation (e.g., *"Waiting for open trade to close before removing"*) |
| `TFWL` / `BLAKE3` | *"Verified safety log"* / *"Tamper check passed"* |
| `pgvector` / `HNSW` | *"Similar past trades"* |
| `BOCPD` / `changepoint_prob` | *"Sudden shift alert"* / *"Market mood shift meter"* |
| `S_prb` / `CompactL5` / `Float16` | *"Signal quality score"* / *"5-level market depth"* / *"Compact stored summaries"* |
| bare `MAE` / `MFE` (without plain tooltip) | *"Worst Dip (tooltip: deepest unrealized loss during trade)"* / *"Best Peak (tooltip: highest unrealized profit during trade)"* |
| `Valkey` / `NATS` | *"Live feed"* / *"Fast cache"* |
| `AIR_24G` / `PRO_24G` / `MAX_128G` / `3-Mac Fleet` | *"This Machine"* (auto-detected Mac or Cloud Server) |
| `AngelOne` / `Upstox` | **Removed permanently** — only 3 segment-locked brokers exist |

### 1.3 Target User Stories & Operational Scenarios
- **Clear Mode & Emergency Stop on Every Screen:** An unmissable sticky top bar shows **`REAL MONEY`** (crimson `#be123c`) vs **`PRACTICE MODE`** (blue `#1d4ed8`) vs **`TRADING PAUSED — STOP ACTIVE`** (pulsing crimson lock), today's profit/loss in `₹`, risk sensitivity (`Direction / Speed / Volatility`), cash cushion `%`, current **Market Mood**, **3 broker health dots** (`Zerodha · Stocks`, `Dhan · F&O`, `Fyers · Commodities`), alert bell, and a permanent red **`EMERGENCY STOP`** button that keeps working even if a chart fails.
- **Top-20 Ranked Conviction Queue Per Broker + Live Capital Scaling Card:** On **`Home` (`/`)**, a dedicated **Active Broker Slots & Scaling Card** shows all **3 segment-locked brokers**, confirming **Top-20 ranked intraday MIS ideas per broker (`ADR-C16-05`)**, displaying live broker cash balance & free margin, whether live funds meet the strategy's minimum lot + safety cushion, AI & Market Mood conviction gauge, and safe profit-funded scale-in progress.
- **Visual-First Analytics Without Jargon:** Review option chains with color-coded support/resistance bars, see why every trade made or lost money via a crisp **Profit & Loss Waterfall SVG**, check live strategy promotions via a **step-by-step approval card**, and watch overnight discovery through a **funnel chart**.
- **One-Screen Indian Tax Summary:** Manage equity short-term/long-term gains, F&O turnover vs audit limit, advance tax dates, broker statement mismatches, and one-click CA download packs in **`Tax & ITR` (`/tax`)**.

### 1.4 Measurable Operational Outcomes
| Outcome | Target |
|---|---|
| Sustained browser frame rate during `200,000 ticks/sec` expiry burst | `>= 60 fps` (via server-side `150 ms` coalescing + virtualized lists) |
| Emergency Stop click-to-server dispatch latency | `< 100 ms` p99 (bypasses route tree and normal render queues) |
| Silent frozen-number exposure on connection drop | `0` seconds past `3,000 ms` (`DATA PAUSED` overlay active) |
| Jargon / internal-ID leakage in UI copy CI audit | `0` occurrences across `ui/src/**` rendered strings |
| API-to-UI TypeScript contract drift | `0` (enforced by CI `make contracts`) |

### 1.5 Solo-Maintainer & Consistent-Profitability Alignment
Designed for a single trader supervising **3 segment-locked brokers** (`Zerodha · Stocks`, `Dhan · F&O`, `Fyers · Commodities`), **Top-20 ranked intraday MIS ideas per broker (`ADR-C16-05`)**, overnight strategy discovery, and Indian tax readiness inside **`<= 15 min/day`** weekday checks and **`<= 60 min/week`** weekend reviews:
- **Fast Morning Scan (`<= 10 min`):** Top sticky bar plus the **3-Broker Single-Symbol & Live Capital Card** tell you instantly whether each broker is logged in, funded above its safety cushion, and locked to at most one active symbol.
- **Zero Mode Confusion or Stale-Quote Mistakes:** Crimson `#be123c` (`REAL MONEY`) vs cobalt `#1d4ed8` (`PRACTICE MODE`) borders, automatic `DATA PAUSED` dimming after 3 seconds of silence, and no single-key order shortcuts prevent costly clicks.
- **Fast Weekend Review (`<= 60 min/week`):** Visual approval cards in **`Live Promotions`**, waterfall replays in **`Trade Journal`**, the independent **`Pause Overnight Discovery`** toggle in **`AI & Market Mood`**, and one-click CA downloads in **`Tax & ITR`** keep maintenance effortless.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-UI-*`)
- **`FR-UI-01` — Persistent Sticky Safety Bar (Plain English):** Mounted above every view error boundary, showing:
  - Mode pill: **`REAL MONEY`** (`#be123c` crimson + `2px` crimson top border), **`PRACTICE MODE`** (`#1d4ed8` blue + `2px` blue top border), or **`TRADING PAUSED — STOP ACTIVE`** (pulsing crimson lock disabling all new-order buttons).
  - Live snapshot: Today's Net Profit/Loss (`₹`), Portfolio Risk Tilt (`Direction`, `Gamma`, `Volatility`), Margin Used `%`, Cash Cushion `%` (turns crimson below `52%`), **Market Mood** pill (e.g., *Calm Range*, *Strong Trend*, *High Volatility*).
  - **3 Segment-Locked Broker Dots ONLY:** `Zerodha · Stocks`, `Dhan · F&O`, `Fyers · Commodities` (green/amber/red dot + hover response time in `ms`).
  - Alert bell count, connection age / **`DATA PAUSED`** pill when delayed, and permanent red **`EMERGENCY STOP`** button.
- **`FR-UI-02` — All 13 Plain-English Visual-First Views:** Deliver `Home`, `Option Chain`, `Approvals & Alerts`, `Risk & Rules`, `Daily Tasks & Storage`, `Strategy Discovery`, `Trade Journal`, `AI & Market Mood`, `Live Promotions`, `Tax & ITR`, `Symbol Picker`, `This Machine & Backup`, and `Data Analytics` with custom SVG visualizations (Section 6.2).
- **`FR-UI-03` — Zero Browser-Side Financial, Risk, or Tax Math:** Browser strictly formats integer paise/price fields received from the server (`en-IN` lakh/crore grouping) and sends typed user actions. All pricing, margin, scaling, and tax calculations stay in Rust.
- **`FR-UI-04` — Smooth Live Stream & Stale-Data Safety Banner:** Single live WebSocket connection with `150 ms` server coalescing (`[50..1000] ms`), `1,000 ms` heartbeats, and automatic **`DATA PAUSED — RECONNECTING`** amber banner after `>= 3,000 ms` of silence (grey-striking live prices/PnL and disabling order actions).
- **`FR-UI-05` — Isolated Crash Boundaries & Backup Emergency Stop:** Every view and chart sits inside its own error boundary below the Sticky Safety Bar. Even if the header itself hits a display bug, an ultra-minimal raw HTML fallback renders a red **`EMERGENCY STOP`** button wired directly to `POST /oob-kill/trip` -> `127.0.0.1:9199/oob-kill/trip`.
- **`FR-UI-06` — Safe Offline Shell Rules (PWA):** Cache only versioned static design assets (`/assets/*`, `/icons/*`, `/manifest.webmanifest`). Never cache live data, WebSockets, emergency stop, or login endpoints (`NetworkOnly`).
- **`FR-UI-07` — Responsive Multi-Device Layout & Safe Shortcuts:** Desktop (`>= 1280px`), Tablet (`768px–1279px`), and Mobile (`< 768px`) with `>= 44×44 px` touch targets on stop and approval buttons. Route shortcuts `g 1`..`g 9`, `g 0`, `g s`, `g m`, `g d` and read-only `Cmd+K` search never submit trades.
- **`FR-UI-08` — 6-Digit Phone Code (Authenticator App) Confirmation & Duplicate-Click Safety:** Require a **"6-Digit Phone Code (Authenticator App)"** modal — an offline 30-second rolling TOTP code (Apple Passwords / Google Authenticator / 1Password / Authy), **never** an SMS OTP — plus a unique idempotency header (disabling buttons during submit) **only** for risk-increasing or final actions: going live, resuming after Emergency Stop, loosening risk limits, manually approving live orders, manually closing a live position, resetting a paused AI helper, and locking a tax year. **Never** required for Emergency Stop or tightening risk limits.
- **`FR-UI-09` — Bundled Paper UI Design Book (102 Full-Page Scrollable Artboards Across 16 Pages):** Maintain the complete visual reference inside [`design/paper/`](../design/paper/README.md) synced with the 13 plain-English views, strict no-jargon rule, **Zero Manual Custom Trade UI** rule (`ADR-UI-06`), full-page scrollable canvas contract (`height: fit-content`, zero clipped sections), and the **102-screen coverage map** (`64` baseline + `38` deep permutation screens) documented in `ADR-UI-05` and `ADR-UI-06` below.

### 2.2 Non-Functional Requirements (`NFR-UI-*`)
| Requirement ID | Metric | Exact Target | Verification Method |
|---|---|---|---|
| `NFR-UI-01` | UI frame rate under `500` subscribed symbols at `10 Hz` coalesced updates | `>= 60 fps` (`< 16.6 ms`/frame) | Playwright + Chromium trace benchmark |
| `NFR-UI-02` | Emergency Stop click-to-request dispatch | `< 100 ms` p99 | Automated performance probe |
| `NFR-UI-03` | `DATA PAUSED` visual trigger | `<= 3,000 ms` after last message | Mock stream freeze Vitest/Playwright test |
| `NFR-UI-04` | Initial cold bundle size (gzipped JS+CSS) | `< 350 KiB` (route code-splitting) | Vite build size CI gate |
| `NFR-UI-05` | Secret tokens in browser JS storage | `0` (HttpOnly `SameSite=Strict` cookies only) | Automated storage audit |
| `NFR-UI-06` | OpenAPI 3.1 -> TypeScript DTO drift | `0` diff lines on `make contracts` | CI blocking check |
| `NFR-UI-07` | Internal spec-ID / jargon tokens in rendered UI text | `0` matches (`C01..C23`, `RACE-*`, `ARCH-*`, `TFWL`, `BLAKE3`, `pgvector`, `HNSW`, `BOCPD`, `S_prb`, `CompactL5`, `Float16`, `m0021`, `m0022`, `Valkey`, `NATS`, or bare `MAE`/`MFE` without plain tooltip) | Automated UI copy lint test (`ui/src/**`) |

### 2.3 Complete Configuration Parameter Contract (Developer Reference)
| Parameter Key | Type | Default | Unit | Valid Range `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `ui.ws.conflation_bucket_ms` | `u32` | `150` | ms | `[50..1000]` | Server merges updates per topic inside each `N ms` bucket (`150 ms = ~6.7 Hz` default). |
| `ui.ws.heartbeat_interval_ms` | `u32` | `1000` | ms | `[500..3000]` | Idle heartbeat; `stale_warning_ms >= 3 * heartbeat_interval_ms`. |
| `ui.ws.stale_warning_ms` | `u32` | `3000` | ms | `[1500..10000]` | Raises amber `DATA PAUSED` banner and dims live numbers. |
| `ui.ws.reconnect_base_ms` | `u32` | `500` | ms | `[200..5000]` | Exponential backoff `min(max, base * 2^attempt) + rand(0..300ms)`. |
| `ui.ws.reconnect_max_ms` | `u32` | `15000` | ms | `[2000..60000]` | Upper bound on reconnect interval. |
| `ui.ws.max_topics_per_client` | `u16` | `500` | topics | `[50..2000]` | Rejects excess subscriptions with `WS_ERR_TOPIC_LIMIT`. |
| `ui.table.virtual_overscan_rows` | `u16` | `12` | rows | `[4..40]` | TanStack Virtual overscan for large tables. |
| `ui.totp.modal_timeout_secs` | `u32` | `60` | s | `[30..180]` | Auto-closes authenticator modal and clears digits. |
| `ui.audio.p0_siren_enabled` | `bool` | `true` | flag | `[false..true]` | Plays urgent repeating sound on unacknowledged critical alerts. |
| `ui.pwa.sw_update_prompt_delay_ms` | `u32` | `2000` | ms | `[0..10000]` | Delays update toast if stop/authenticator dialog is open. |

---

## 3. Out of Scope

- **Trading Math, Pricing, Margin, or Tax Calculation in Browser:** Permanently forbidden; owned exclusively by Rust backend services.
- **Manual Custom Trade Entry / Order Tickets (`ADR-UI-06`, `ARCH-14`):** Permanently forbidden. NO `Buy Call`, NO `Sell Call`, NO `Place Order`, NO custom strike/qty/limit order ticket anywhere in the UI or REST API. Only **governance** controls (approve/reject/pause/retire/promote auto-generated strategy dossiers) and **close-only flatten** controls (`Close Position`, `Cancel Working Order`, `EMERGENCY STOP`) exist.
- **Sole Emergency Stop Path:** Browser Emergency Stop complements Telegram `/kill` and terminal CLI `truefill kill`.
- **Multi-User SaaS Permissions or Multi-Mac LAN Cluster Management:** Out of scope. TrueFill runs on **one auto-detected host** (any Mac or unknown Linux/macOS Cloud VM) for a single operator.

---

## 4. Assumptions & Verified Preconditions

| Precondition ID | Precondition | Verification Check | Failure Action |
|---|---|---|---|
| `PRE-UI-01` | Loopback (`127.0.0.1`) or TLS 1.3 private VPN HTTPS only | Caddy enforces TLS 1.3 + HSTS; PWA push checks `isSecureContext` | Block push registration; show insecure-connection warning |
| `PRE-UI-02` | Generated `ui/src/api/schema.d.ts` matches backend OpenAPI | `make contracts && git diff --exit-code ui/src/api/` | Fail CI build immediately |
| `PRE-UI-03` | Isolated non-rate-limited `/oob-kill/trip` proxy reaches `127.0.0.1:9199` | Startup + `30 s` smoke check (`< 20 ms`) | Show amber *"Backup Stop Check Delayed"* pill |
| `PRE-UI-04` | Service Worker enforces `NetworkOnly` on `/api/*`, `/ws/*`, `/oob-kill/*`, `/auth/*` | Vitest/Workbox route-matcher CI test | Fail frontend build |
| `PRE-UI-05` | `HttpOnly`, `Secure`, `SameSite=Strict` cookies + CSRF header | Gateway validates `X-CSRF-Token` on all mutations | Return `HTTP 403`; prompt clean sign-in |
| `PRE-UI-06` | All monetary fields are integer `*_paise` / `*_1e4` (no float INR) | OpenAPI schema lint | Fail schema CI check |
| `PRE-UI-07` | Zero internal spec codes/jargon inside rendered UI copy (`ADR-UI-04`) | Automated regex CI scan across `ui/src/views/**` & `ui/src/shell/**` | Fail frontend build on any match |
| `PRE-UI-08` | Zero manual custom trade buttons/tickets (`ADR-UI-06`, `ARCH-14`): zero `Buy Call`, `Sell Call`, `Place Order`, or custom order ticket elements | Automated AST/copy CI test + OpenAPI contract test forbidding `POST /api/v1/orders/manual` & `POST /api/v1/orders/custom` | Fail CI build immediately |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All 13 plain-English views, the Persistent Sticky Safety Bar, the **3 segment-locked brokers** (`Zerodha · Stocks`, `Dhan · F&O`, `Fyers · Commodities`), the **Max 1 Active Symbol Per Broker + Live Capital & Conviction Scaling Card**, the upgraded **Complete Trade Journal**, the new **Data Analytics & Readiness** view, the rich **SVG visualization catalog**, single-host auto-detection + portable USB/optional Google Drive backup, `ADR-UI-04`, `ADR-UI-05` (`64` full-page scrollable artboards), and the [Bundled Paper UI Design Book](../design/paper/README.md) link are fully specified.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **Browser-Side Financial, Margin, Pricing, or Tax Math:** Permanently excluded (`ADR-UI-01`).
- **Plain-English Rule Cards & Synced Multi-Tab Windows (Included in v1):** Clean plain-English rule cards, synced multi-tab `BroadcastChannel` windows, and high-contrast crimson/cobalt dark mode (`ADR-UI-04`) ship complete in **v1** with zero v2+ deferrals.

---

## 6. Architecture, Plain-English Visual Spec & Developer Backend Contract

> **Separation Note:** Sections **6.1** and **6.2** define **exact user-facing plain-English UI labels, layouts, and SVG visuals** (zero internal codes). Sections **6.3–6.6** define **Developer / Backend Contracts** (routes, DTOs, tables, NATS/Valkey mappings, migrations, scaffold reuse, and the `13/13` coverage verification matrix).

### 6.1 Persistent Sticky Safety Bar (Visible on Every Screen)
- **Visual Mode Grammar:**
  - **`REAL MONEY`**: `2px` solid crimson `#be123c` top bar border + solid crimson pill **`REAL MONEY`**.
  - **`PRACTICE MODE`**: `2px` solid blue `#1d4ed8` top bar border + solid blue pill **`PRACTICE MODE`**.
  - **`TRADING PAUSED — STOP ACTIVE`**: Pulsing `#be123c` lock banner disabling every order button, with `[Open Resume Checklist]`.
- **Left-to-Right Elements:** Mode switcher (`REAL MONEY` / `PRACTICE MODE`, asks confirmation before entering real money) · **Today's Net P&L (`₹`)** · **Risk Tilt (`Δ / Speed / Vol`)** · **Margin Used `%` Ring** · **Cash Cushion `%` Pill** (amber `< 55%`, crimson `< 52%`) · **Market Mood Pill** (*Calm Range*, *Steady Trend*, *High Volatility*, *Shock Pause*) · **3 Broker Dots ONLY** (`Zerodha · Stocks`, `Dhan · F&O`, `Fyers · Commodities` with hover response time) · **Alerts Bell** · **`DATA PAUSED`** age pill (hidden when healthy) · permanent crimson **`EMERGENCY STOP`** button (`Shift+Escape` opens confirmation modal).

#### Featured Hero Card on `Home` (`/`) — *Active Broker Slots & Capital Scaling*
Displays **3 side-by-side broker cards** (`Zerodha · Stocks`, `Dhan · F&O`, `Fyers · Commodities`), visually enforcing **Top-20 Ranked Intraday MIS Ideas Per Broker (`ADR-C16-05`, decreasing conviction)**:
- **Single-Symbol Lock Badge:** Shows either the **1 active symbol** currently allowed to trade (e.g., `NIFTY`, `RELIANCE`, `CRUDEOIL`) or **`Slot Open — Ready`** — plus a subtle lock icon tooltip: *"Each broker focuses on one active symbol at a time to keep risk concentrated on the best setup."*
- **Live Broker Balance & Cushion Bar (SVG):** Live fetched **Available Margin**, **Cash Balance**, and **Required Minimum** (minimum lot margin + `2.5×` safety drawdown buffer). Green check when funded, amber when close, crimson *"Insufficient Live Funds — Blocked"* when short, or *"Balance Outdated — Refreshing"* if stale.
- **Conviction & Profit-Funded Scaling Meter (SVG Arc Gauge):** Shows AI confidence + Market Mood alignment (`0–100%`), current lot step (`1×`, `1.5×`, `1.75×`), and a visual lock badge showing **"Worst-case risk capped at 1× initial stop"** (new add-ons unlock only after prior profit locks break-even).

### 6.2 All 13 Plain-English Views & Rich SVG Visualizations (Zero Jargon!)
Every view ships crisp, lightweight, data-driven **inline SVG visualizations** (zero heavy charting bloat) matching the [Bundled Paper UI Design Book](../design/paper/README.md):

| # | Plain-English Tab & Route | Shortcut | Rich SVG Charts & Visual Widgets | What the Operator Sees & Can Do (Plain English Only) |
|---|---|---|---|---|
| 1 | **`Home`** (`/`) | `g 1` | **3-Broker Single-Symbol & Capital Scaling Cards** (SVG cushion bars + conviction arc gauges); **Capital Split Donut SVG** (Stocks / F&O / Commodities / Cash); **30-Day Balance History & Intraday Equity Sparkline SVG**; **Machine Pulse Strip** | Live connection status for `Zerodha · Stocks`, `Dhan · F&O`, `Fyers · Commodities`, live rupee breakdowns with collateral/haircut/free-margin columns, **30-day balance trend**, expandable multi-leg position rows (**both collapsed and expanded inline drawers**), working orders with lifecycle timelines (`Created → Sent → Ack → Partial → Filled`), plain-English *"What this means"* explainers, **one-tap manual login fallback**, refresh balances, cancel order, close single position (**6-digit phone code** from Authenticator App in Real Money mode). |
| 2 | **`Option Chain`** (`/chain`) | `g 2` | **Strike Ladder Depth Bars SVG** (Calls vs Puts bid/ask bars); **Volatility Smile Curve SVG**; **Dealer Hedging Pressure Bar Chart SVG**; **Strategy Payoff Preview Curve SVG**; **Data Completeness Strip SVG** | Pick underlying & expiry, browse the **full 15-strike option chain** with 5-level buy/sell prices, exact IST timestamps, real vs estimated-quote tag, *"What this means"* notes, **preview multi-leg payoff curve before ordering**, and trigger missing-data backfill. |
| 3 | **`Approvals & Alerts`** (`/action-center`) | `g 3` | **Pending Approval Countdown Rings SVG**; **Alert Severity Donut SVG** (Critical / Action Needed / Heads-Up / Daily Summary); **Broker Difference Bar SVG** | Approve orders waiting for sign-off (**6-digit phone code** from Authenticator App in Real Money mode), reject with note, reduce quantity (never increase), inspect exact IST timestamps & slippage estimates (₹ & bps), acknowledge alerts, view incoming signal webhook log. |
| 4 | **`Risk & Rules`** (`/rms`) | `g 4` | **Stress-Test Matrix Heatmap SVG** (Spot `-10%..+10%` × Volatility `-20%..+20%`); **Margin Breakdown Donut SVG** (Exposure / Volatility / Cash Cushion); **Expiry & Ban Countdown Timeline SVG** | Check worst-case loss grid, live collateral/haircut/free-margin columns, test "what-if" trade margin, **browse recent rule & limit change history**, tighten risk limits instantly (no phone code), loosen limits with **6-digit phone code** from Authenticator App (locked during active cooldown), preview market holidays & new exchange rule notices. |
| 5 | **`Daily Tasks & Storage`** (`/jobs`) | `g 5` | **Morning & Nightly Checklist Flow SVG** (green check / amber warn / red stop); **Task Progress Radial Rings SVG**; **Storage Space Stacked Bar SVG** (Price History / Summaries / Cache / Free Headroom); **Memory & Speed Gauge SVG** | Watch pre-market & post-close tasks run, **open live tail logs drawer for any task**, pause/resume/retry failed tasks, inspect **Segregated Broker Feed Lanes** card, inspect **Honest `~15 GB/yr` Live / `~29 GB` 5-Yr Storage Breakdown** (`<= 45 GB` cap on `256 GB` SSD, `< 120 MB/yr` permanent PG, `< 25 MB` 5-yr rules, `0 GB` permanent Gold, incl. cold `>180d` `ZSTD(19)` & `>90d` `ATM ± 6` outer-wing aging), run a quick hardware speed self-test. |
| 6 | **`Strategy Discovery`** (`/strategy-lab`) | `g 6` | **Plain-English Rule Flow Tree SVG**; **Quality Scorecard Gauges SVG** (Anti-Overfit Score, Worst-Case Stress, Cost Survival); **Search Coverage Heatmap SVG** (Unexplored / Testing / Winner / Dead End / Retired); **Minimum Capital Bar SVG** | Inspect discovered strategies in readable plain English with *"What this means"* explainers, see exact minimum broker balance & safety cushion required per strategy, start a discovery run, approve weekly fill-realism calibration, send winner to Practice Tracking. |
| 7 | **`Trade Journal`** (`/journal`) | `g 7` | **Monthly Calendar P&L Heatmap SVG** (`Financial Year` / `Calendar Year` toggle); **Profit & Loss Waterfall SVG** + **Itemized Fees & Slippages Waterfall SVG** (Brokerage, STT/CTT, Exchange, SEBI, Stamp, IPFT, GST, Decision→Arrival, Market Impact, exact to the paisa); **Entry Earlier vs Later Counterfactual Chart SVG** (`-15m .. Actual .. +15m`, marks shifted entries that stopped out); **Risk-Bounded Exit Earlier vs Later Chart SVG** (`-15m .. Actual .. +60m .. Close`); **Execution Efficiency Quadrant SVG**; **Post-Exit "What Happened Next" Ghost Curve SVG** (`5m`, `15m`, `1h`, `Close`, `Next Day`, `Expiry`); **Learning & Evolution Timeline SVG** (`v1 → v2 → v3 → v4`: Accuracy, Profit Factor, Win Rate, Entry/Exit Efficiency, Slippage improvements); **Model Comparison & Strategy Comparison Statistics Matrices**; **Similar Past Trades Scatter SVG** | **Period Switcher:** `Daily \| Weekly \| Monthly \| Yearly` + **`Financial Year / Calendar Year`** toggle. **Grouping Selector:** `Broker \| Strategy \| Symbol \| Market Mood \| Day of Week \| Hour \| Playbook Tag \| Mistake Tag`. Browse taken *and* skipped trades (with plain reasons like *"Broker Single-Symbol Limit"*, *"Balance Outdated"*, or *"Insufficient Live Funds"*). **Expanded Per-Trade Deep-Dive Drawer:** **Was Entry Perfect?** (`0–100` score + shifted-entry counterfactual chart showing stopped-out shifts), **Was Exit Perfect?** (`0–100` score, Edge Ratio, Giveback %, Price & Position **Worst Dip / Best Peak** with plain tooltips explaining maximum adverse/favorable excursion + risk-bounded shifted-exit chart), **Execution Efficiency Quadrant**, **Itemized Fees & Slippages Waterfall**, **Structured Entry & Exit Reasons**, **Playbook + Mistake Tags & Notes editor**, exact IST lifecycle timelines (`Created → Sent → Ack → Partial → Filled`), tick-by-tick replay (`Space`, `←`, `→`), **Model A vs Model B vs Simple Rules** and **Strategy vs Strategy** comparison matrices, verified daily/weekly summary, and CSV export. |
| 8 | **`AI & Market Mood`** (`/ml-autofactory`) | `g 8` | **Market Mood Stacked Area SVG** (Calm Range / Trend / High Volatility / Event / Shock); **Sudden Shift Alert Meter SVG**; **AI Accuracy & Drift Gauges SVG**; **Overnight Discovery Funnel SVG** (Explored → Filtered → Tested → Passed → Improved → Practice Tracking → Ready for Review); **Active Practice Slots Bar SVG** (`max 10`); **Host Local AI Engine Status Callout** (Paper `09.7`) | Toggle **`Pause Overnight Discovery`** independently of live trading, see active host local AI engine (`Splash (:8000/v1) · Qwen3.6-35B-A3B-6bit · ~224 tok/s · $0/day · oMLX compatible` with one-click link to `This Machine`), monitor whether AI helpers are adding real value above simpler rules, reset paused AI helper (**6-digit phone code** from Authenticator App), adjust nightly trial/time/cost budgets. |
| 9 | **`Live Promotions`** (`/lifecycle`) | `g 9` | **9-Stage Promotion Step-Ladder Matrix SVG** (Practice Tracking → Ready for Review → Small Live → Medium Live → Full Live → Watchlist → Winding Down → Back to Practice → Retired); **Approval Readiness Checklist Radial SVG** | Slide-over review drawer showing the **complete 11-item safety checklist** in plain English (practice days, trade count, live vs practice gap, correlation with existing trades, broker cash cushion, stress test, and required minimum capital). Approve live launch or broker switch with **6-digit phone code** from Authenticator App; one-click move to Winding Down / Retired (no phone code). |
| 10 | **`Tax & ITR`** (`/tax`) | `g 0` | **Capital Gains Split Donut SVG** (Short-Term / Long-Term / Speculative / F&O Business); **Tax Audit Turnover Gauge SVG**; **Advance Tax Quarterly Progress Bars SVG** (`Jun / Sep / Dec / Mar`); **Tax-Loss Harvesting Opportunity Bar SVG** | Switch Financial Year, review full tax worksheets (**Section 43(5)**, **44AB**, advance tax calculator, **8-file CA Pack manifest**), upload broker contract-note CSVs, **run one-click statement mismatch reconciliation & view line-by-line diff**, record deductible expenses, resolve statement mismatches (`> ₹1`), lock completed Financial Year (**6-digit phone code** from Authenticator App), download ready-to-share **8-file CA Pack**. |
| 11 | **`Symbol Picker`** (`/screener`) | `g s` | **Top-20 Per-Broker Watchlist Ranking Bar SVG** (`Dhan · F&O` · `Zerodha · Stocks` · `Fyers · Commodities`, `<= 52` active); **7-Factor Score Radar SVG**; **Active Lock Badges & Storage Footprint Gauge SVG** | View the focused Top-20-per-broker watchlist plus secondary tracked symbols, inspect per-symbol **`~15 GB/yr` live / `~29 GB` 5-yr storage footprint** (`<= 45 GB` cap, `ADR-C13-07`), understand why each symbol qualifies, pin/exclude symbols (shows clear lock notice when an open trade or active approval holds a symbol), run on-demand refresh. |
| 12 | **`This Machine & Backup`** (`/fleet`) | `g m` | **Single-Host Resource Gauges SVG** (Processor, Memory, Graphics Acceleration, Free Disk Space); **Local AI Engine Setup Panel** (Paper `14.10`: Preset selector `Splash / oMLX / Custom OpenAI / Off`, `/v1/models` dropdown, 3-tier shared MLX checkpoints, guardrailed job rows, fallback callouts); **Backup Health Ring SVG** (Portable USB Drive / Optional Google Drive encrypted backup); **Restore Drill History Bar SVG**; **Safety Test Scorecard Pill Grid SVG** | Shows auto-detected single machine specs (e.g., *MacBook Air*, *MacBook Pro*, *Mac Studio/Max*, or *Cloud Linux Server*), whether graphics acceleration or fast CPU mode is active, **configure host-native Splash or oMLX (`127.0.0.1:8000/v1`, auto-bridged for Docker via `host.docker.internal`, zero Docker Ollama required, zero Gemini key UI, deterministic `<think>` strip + strict JSON Schema + pure-Rust fallback)**, **Honest `~15 GB/yr` Live / `~29 GB` 5-Yr Storage Breakdown** (`<= 45 GB` cap on `256 GB` SSD, `< 120 MB/yr` permanent PG, `< 25 MB` 5-yr rules, `0 GB` permanent Gold), automatic cache sizing (`3%` of free disk, **`2–16 GB`**), **export portable backup bundle**, **safely move backups off optional cloud storage**, **review past restore-drill test results**, portable USB Vault / optional Google Drive encrypted backup telemetry, and 20-drill safety scorecard. |
| 13 | **`Data Analytics`** (`/data-analytics`) | `g d` | **4-Stage Pipeline Readiness Gate Cards SVG** (*Backtesting*, *Model Training*, *Paper Trading*, *Live Trading* — `Ready / Warning / Blocked` badges); **Per-Symbol Multi-Year Coverage Calendar Heatmap SVG**; **Data Provenance Mix Bars SVG** (*Live Real / Historical Real / Estimated / Missing*); **Option Chain Strike Completeness Grid SVG** (`ATM ± 10`); **Feed Quality & Cross-Broker Check Panel SVG**; **Storage Health Strip SVG** (`~15 GB/yr` live / `~29 GB` 5-yr + `< 120 MB/yr` permanent PG) | Check at a glance whether market history is ready for *Backtesting*, *Model Training*, *Paper Trading*, and *Live Trading* (plus one-click **Recheck Readiness**), inspect per-symbol coverage across multiple years, verify how much data is *Live Real* vs *Historical Real* vs *Estimated* vs *Missing*, spot missing strikes on the `ATM ± 10` option chain grid, open the **Missing Data & Gaps Table** (expanded row with plain reason + one-click **Fill Missing Data Now**), inspect **Segregated Broker Feed Lanes** & cross-broker parity across `Zerodha · Stocks`, `Dhan · F&O`, and `Fyers · Commodities`, inspect **Honest `~15 GB/yr` Storage Breakdown**, and **Download Readiness Report** (JSON/CSV). |

#### Bundled Paper UI Design Book (`design/paper/`)
All visual layouts, SVG chart geometry, spacing scales, typography tokens, dark-mode color palette (`#be123c` crimson Real Money, `#1d4ed8` cobalt Practice Mode, emerald/amber/slate status ramps), JSX reference screens, and the printable design review PDF are versioned inside the repository at:
- **[Bundled Paper UI Design Book](../design/paper/README.md)** — `design/paper/` ships the `102`-screen baseline export offline inside the repo; the **live Paper design file (`TrueFill — Operator Command Center`, 20 pages `00`–`19`, 187 screens)** adds Phase 5 Control Plane screens plus **`14.10 · This Machine — Local AI Engine (Splash / oMLX)`** and refreshed `14.1` / `09.7` (tracked for repo PNG/JSX export in `tf-p5-f5-t02`).

#### Keyboard Navigation & Safe Shortcut Contract
| Key Chord | Scope | Exact Behavior | Safety Invariant |
|---|---|---|---|
| `g 1`..`g 9`, `g 0`, `g s`, `g m`, `g d` | Global (outside text inputs) | Jump straight to any of the 13 views (`g d` opens `Data Analytics`) | Ignored while typing inside inputs/textareas |
| `Cmd+K` / `Ctrl+K` | Global | Read-only quick search (symbols, trades, strategies, notices) | Never places or modifies orders |
| `Shift+Escape` | Global | Open **`EMERGENCY STOP`** scope confirmation dialog | Always active even during chart errors |
| `Space` / `←` / `→` | `Trade Journal` replay | Play/pause & step replay | Scoped to replay focus |
| *Single-key order shortcuts* | **PROHIBITED** | Intentionally unmapped | Zero accidental trades from stray keys |

---

### 6.3 Developer / Backend Contract — Crates, DTOs & Module Map
*(Backend identifiers below are strictly for engineers and API contracts; never rendered verbatim in UI labels per `ADR-UI-04`.)*

| Package / Service | Path | Exact Responsibility |
|---|---|---|
| `services/api-gateway` | `src/ws_proxy.rs` | Reference-counted NATS-to-WS conflator (`150 ms`), `Heartbeat` (`1000 ms`), `StaleWarning`, `<= 500` topics/client |
| `services/api-gateway` | `src/routes/oob_kill.rs` | Isolated non-rate-limited `POST /oob-kill/trip` -> `127.0.0.1:9199/oob-kill/trip` (`C19`) |
| `services/api-gateway` | `src/openapi.rs` | `utoipa 6.0` OpenAPI 3.1 emitter -> `make contracts` -> `ui/src/api/schema.d.ts` |
| `ui/` | `src/shell/SafetyHeader.tsx` | Sticky global safety bar (`REAL MONEY` / `PRACTICE MODE` / `TRADING PAUSED`) |
| `ui/` | `src/shell/ErrorBoundaries.tsx` | `SafetyHeaderErrorBoundary` (raw HTML `/oob-kill/trip` fallback), `RouteErrorBoundary`, `WidgetErrorBoundary` |
| `ui/` | `src/ws/ConflatedStreamClient.ts` | Multiplexed `/ws/v1/stream` client, `3000 ms` stale watchdog, exponential backoff |
| `ui/` | `src/components/charts/*` | Pure SVG visual components (gauges, donuts, waterfalls, heatmaps, sparklines, funnels, radar) |
| `ui/` | `src/views/*` | 13 lazy-loaded code-split route components matching plain-English labels above (incl. `DataAnalyticsView`) |
| `ui/` | `src/sw.ts` | PWA v2 Service Worker (`CacheFirst` `/assets/*` only; `NetworkOnly` `/api/*`, `/ws/*`, `/oob-kill/*`, `/auth/*`) |

#### Canonical Gateway DTOs (`services/api-gateway/src/dto/ui.rs`)
```rust
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(transparent)]
pub struct InstrumentKey(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(transparent)]
pub struct Price(pub i64); // Scaled by 10_000 (₹1.0000 = 10_000)

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(transparent)]
pub struct Paise(pub i64); // Monetary total (₹1.00 = 100)

/// Exactly 3 segment-locked live brokers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum BrokerId {
    Dhan = 1,    // F&O segment ("Dhan · F&O")
    Zerodha = 2, // EQ segment ("Zerodha · Stocks")
    Fyers = 3,   // MCX segment ("Fyers · Commodities")
    Sim = 255,   // Practice simulator only (excluded from tax feed)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisualSafetyState { Live, Paper, Killed }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrokerSlotScalingDto {
    pub broker_id: BrokerId,
    pub display_label: String,                 // "Dhan · F&O" | "Zerodha · Stocks" | "Fyers · Commodities"
    pub status: String,                        // "OK" | "DEGRADED" | "OFFLINE"
    pub ws_rtt_ms: u32,
    pub last_tick_age_ms: u32,
    pub active_symbols: Vec<String>,           // Top-20 decreasing-conviction MIS per broker (ADR-C16-05; supersedes ADR-C16-04)
    pub free_margin_paise: Paise,              // From LiveBrokerAccountState
    pub cash_balance_paise: Paise,
    pub capital_stale: bool,                   // Maps BlockReason::StaleBrokerCapital
    pub min_required_capital_paise: Paise,     // From StrategyCapitalSpec
    pub scaling_step_margin_paise: Paise,
    pub conviction_pct: u8,                    // 0..=100 combined C05/C06 conviction
    pub current_scale_step: String,            // e.g., "1.0x", "1.5x", "1.75x"
    pub house_money_locked: bool,              // True when combined worst-case risk <= 1.0R
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeaderSnapshotDto {
    pub safety_state: VisualSafetyState,
    pub kill_scope_label: Option<String>,
    pub net_mtm_paise: Paise,
    pub realized_pnl_paise: Paise,
    pub net_delta_1e4: i64,
    pub net_gamma_1e4: i64,
    pub net_vega_paise: Paise,
    pub margin_used_bps: u32,
    pub cash_collateral_ratio_bps: u32,        // Floor 5000 (50.00%)
    pub market_mood_label: String,             // Plain-English label (e.g., "Calm Range", "Steady Trend")
    pub regime_prob_bps: u32,
    pub brokers: Vec<BrokerSlotScalingDto>,    // Strictly 3 live brokers
    pub unacked_p0_count: u16,
    pub unacked_p1_count: u16,
    pub server_ts_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KillTripRequestDto { pub scope: String, pub mode: String, pub reason: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KillTripResponseDto {
    pub kill_event_id: Uuid, pub latch_seq: u64, pub cancelling_orders: u32, pub tripped_at_ms: i64,
}
// Optional additive v1 detail fields synced via API_DESIGN_AND_CONTRACTS.md §2.5:
// - Row expansion: order_lifecycle_events, slippage_bps, slippage_paise, plain_explainer
// - Storage summary: storage_summary { total_gb_yr: 20, silver_gb_yr, gold_gb_yr, tier_b_aged_partitions, c14_memo_cap_gib }
// - Authenticator UX: totp_prompt_meta { app_name_hint: "Authenticator App (offline 30s code)" }
```

### 6.4 Developer Mapping — 13 Views to Backend APIs, NATS & Valkey
*(Internal mapping strictly for backend/frontend integration engineers.)*

| # | UI Route | Internal Backend Components | REST Endpoints | Live Topics / Cache |
|---|---|---|---|---|
| 1 | `/` (`Home`) | C01, C02, C03, C07, C09, C15 | `GET /api/v1/system/header-snapshot`, `GET /api/v1/brokers/health`, `POST /api/v1/brokers/{broker_id}/manual-login`, `GET /api/v1/brokers/balance-history?days=30`, `GET /api/v1/rms/accounts/{broker_account_id}/margin`, `GET /api/v1/portfolio/pnl`, `GET /api/v1/portfolio/positions`, `GET /api/v1/oms/{mode}/orders`, `GET /api/v1/positions/{id}/tranches`, `GET /api/v1/kernel/{mode}/shards/{id}/status` | `tf.ticks.l5.*`, `tf.oms.events.*`, `tf.broker.health.*`, `tf.kill.latch` (`0 ms`) |
| 2 | `/chain` (`Option Chain`) | C01, C13, C23 | `GET /api/v1/instruments/chain`, `POST /api/v1/instruments/chain/payoff-preview`, `GET /api/v1/lakehouse/quality`, `GET /api/v1/lakehouse/snapshots/{hash}/verify`, `POST /api/v1/analytics/gaps/{gap_id}/backfill` | `tf.ticks.l5.*`, `tf.greeks.*`, `tf.bars.*` |
| 3 | `/action-center` (`Approvals & Alerts`) | C01, C02, C12 | `GET /api/v1/oms/{mode}/approvals`, `POST /api/v1/oms/{mode}/approvals/{order_id}/decide`, `GET /api/v1/brokers/reconciliation/diffs`, `POST /api/v1/brokers/reconciliation/diffs/{diff_id}/resolve`, `GET /api/v1/notifications`, `POST /api/v1/action-center/{id}/approve`, `POST /api/v1/action-center/{req_id}/reject`, `POST /api/v1/notifications/{id}/ack` | `tf.oms.events.*`, `tf.alerts.emit.*`, `tf.alerts.ack` (`0 ms`) |
| 4 | `/rms` (`Risk & Rules`) | C03, C10, C16 | `GET /api/v1/rms/accounts/{id}/{margin,stress}`, `POST /api/v1/rms/what-if/margin`, `PUT /api/v1/rms/profiles/{level}/{target_key}`, `GET /api/v1/policies/{active,runtime-state}`, `POST /api/v1/policies/dry-run`, `PUT /api/v1/policies/activate`, `GET /api/v1/rules/{as-of,session,upcoming}`, `GET /api/v1/rules/history?limit=50`, `POST /api/v1/rules/overrides` | `tf.risk.events`, `tf.risk.span.updated`, `tf.policy.updated`, `tf.rules.circular.radar` |
| 5 | `/jobs` (`Daily Tasks & Storage`) | C11, C13, C15 | `GET /api/v1/jobs`, `GET /api/v1/jobs/{job_id}/logs?tail=200`, `/api/v1/jobs/dags/{id}`, `POST /api/v1/jobs/dags/{dag_run_id}/cancel`, `POST /api/v1/jobs/{id}/{pause,resume,cancel}`, `POST /api/v1/jobs/dlq/{id}/replay`, `GET /api/v1/system/compute/status`, `POST /api/v1/system/compute/self-test`, `GET /api/v1/analytics/storage-health` | `tf.jobs.events`, `tf.lakehouse.partition.sealed`, `tf.compute.telemetry` |
| 6 | `/strategy-lab` (`Strategy Discovery`) | C02, C04, C07, C14 | `GET /api/v1/strategies/{id}/{ir,gauntlet}`, `POST /api/v1/discovery/campaigns`, `GET /api/v1/registry/{coverage,counters,memo/stats}`, `GET /api/v1/registry/trials/{trial_id}`, `POST /api/v1/registry/invalidate`, `GET /api/v1/positions/{id}/attribution`, `POST /api/v1/oms/calibration/{ver}/approve` | `tf.strategy.campaign.event`, `tf.registry.events` |
| 7 | `/journal` (`Trade Journal`) | C08, C09 | `GET /api/v1/journal/rollups`, `GET /api/v1/journal/calendar`, `GET /api/v1/journal/trades/{decision_id}/timing-counterfactual`, `GET /api/v1/journal/comparisons/models`, `GET /api/v1/journal/comparisons/strategies`, `GET /api/v1/journal/rl-evolution`, `PATCH /api/v1/journal/trades/{decision_id}/tags`, `GET /api/v1/ledger/decisions`, `/api/v1/ledger/decisions/{id}/replay?include_ghost_ticks=true`, `POST /api/v1/ledger/decisions/{id}/similar`, `PATCH /api/v1/ledger/decisions/{id}/tags`, `GET /api/v1/ledger/postmortems/latest`, `POST /api/v1/ledger/exports`, `POST /api/v1/kernel/replay/verify` | `tf.ledger.events`, `tf.journal.rollups.updated` |
| 8 | `/ml-autofactory` (`AI & Market Mood`) | C05, C06, C17 | `GET /api/v1/ml/models/{id}`, `/api/v1/ml/drift/{hash}`, `POST /api/v1/ml/models/{hash}/clear-fallback`, `GET /api/v1/regime/{current,affinity-matrix,allocations}`, `GET /api/v1/autofactory/{status,shadow-slots}`, `/api/v1/autofactory/campaigns/{id}/funnel`, `POST /api/v1/autofactory/toggle`, `PATCH /api/v1/autofactory/config` | `tf.regime.state`, `tf.ml.drift.alert`, `tf.autofactory.events`, Valkey `tf:c17:autonomy_enabled` |
| 9 | `/lifecycle` (`Live Promotions`) | C18, C20 | `GET /api/v1/governance/matrix`, `POST /api/v1/governance/dossiers`, `POST /api/v1/governance/dossiers/{id}/approve`, `.../reject`, `POST /api/v1/governance/deployments/transition`, `POST /api/v1/governance/migrations` | `tf.certs.updated` |
| 10 | `/tax` (`Tax & ITR`) | C21 | `GET /api/v1/tax/fy/{fy}/{summary,tlh-radar,export-pack}`, `POST /api/v1/tax/fy/{fy}/{import-csv,expenses,lock}`, `POST /api/v1/tax/fy/{fy}/reconcile-diff` | `tf.tax.fy_recomputed` |
| 11 | `/screener` (`Symbol Picker`) | C22 | `GET /api/v1/screener/{universe,scores,tier-budgets}`, `POST /api/v1/screener/{pin,exclude,run}` | `tf.screener.snapshot.updated` |
| 12 | `/fleet` (`This Machine & Backup`) | C15, C20, C22 | `GET /api/v1/host/profile`, `POST /api/v1/host/detect`, `GET /api/v1/host/storage-profiles`, `POST /api/v1/storage/portable/export`, `POST /api/v1/host/portable/import`, `POST /api/v1/storage/remotes/{remote_id}/migrate-off`, `GET /api/v1/storage/restore-drills?limit=20`, `GET /api/v1/chaos/scorecards` | `1 s` host telemetry heartbeat |
| 13 | `/data-analytics` (`Data Analytics`) | C23 (`crates/tf-analytics`), C13, C01, C10 | `GET /api/v1/analytics/coverage/summary`, `GET /api/v1/analytics/coverage/symbol/{instrument_key}`, `GET /api/v1/analytics/gaps`, `POST /api/v1/analytics/gaps/{gap_id}/backfill`, `GET /api/v1/analytics/option-chain-health`, `GET /api/v1/analytics/readiness`, `POST /api/v1/analytics/readiness/recompute`, `GET /api/v1/analytics/feed-quality`, `GET /api/v1/analytics/storage-health`, `POST /api/v1/analytics/export-report` | `tf.analytics.readiness.updated`, `tf.analytics.gap.detected`, Valkey `tf:c23:readiness:{stage}` |

### 6.4.1 Explicit `13/13` Frontend-to-Backend Coverage Verification Matrix (Zero Dead Buttons)
Every single view, expanded drawer, popup, modal, and interactive button across all **13 views** maps to a concrete backend REST, WebSocket, Valkey, or PostgreSQL contract in [`API_DESIGN_AND_CONTRACTS.md`](../pillars/API_DESIGN_AND_CONTRACTS.md):

| View # | View & Route | Key Interactive Controls, Drawers, Popups & Modals | Concrete Backend Endpoint / Stream / Key | Status |
|---|---|---|---|---|
| **Global** | Sticky Safety Bar + `Cmd+K` + Stop Modal | Mode pill, P&L/Greeks/Cushion, 3 broker dots, alert bell, quick search, **`EMERGENCY STOP`**, Resume Checklist modal, 6-Digit Phone Code (Authenticator App) modal, UI prefs/saved views | `GET /api/v1/system/header-snapshot`, `GET /api/v1/search`, `POST /oob-kill/trip` -> `:9199/oob-kill/trip`, `POST /api/v1/kill/rearm/{preflight,confirm}`, `GET/PUT /api/v1/ui/preferences`, `GET/POST /api/v1/ui/saved-views`, `WS /ws/v1/stream`, `tf.kill.latch` | **100% Backed** |
| **01** | `Home` (`/`) | 3-Broker Single-Symbol & Scaling Cards, 30-day balance chart, manual login popup, position row expansion drawer, working orders drawer, close single position modal (TOTP in LIVE), cancel order, shard pulse | `GET /api/v1/brokers/health`, `POST /api/v1/brokers/{broker_id}/manual-login`, `GET /api/v1/brokers/balance-history?days=30`, `GET /api/v1/rms/accounts/{broker_account_id}/margin`, `GET /api/v1/portfolio/{pnl,positions}`, `GET /api/v1/oms/{mode}/orders`, `GET /api/v1/positions/{id}/tranches`, `GET /api/v1/kernel/{mode}/shards/{id}/status`, `tf.ticks.l5.*`, `tf.oms.events.*`, `tf.broker.health.*` | **100% Backed** |
| **02** | `Option Chain` (`/chain`) | Underlying/expiry selector, 15-strike ladder + smile/hedging SVGs, payoff preview drawer/modal, data completeness strip, verify snapshot popup, one-click missing-data backfill button | `GET /api/v1/instruments/chain`, `POST /api/v1/instruments/chain/payoff-preview`, `GET /api/v1/lakehouse/quality`, `GET /api/v1/lakehouse/snapshots/{hash}/verify`, `POST /api/v1/analytics/gaps/{gap_id}/backfill`, `tf.ticks.l5.*`, `tf.greeks.*`, `tf.bars.*` | **100% Backed** |
| **03** | `Approvals & Alerts` (`/action-center`) | Pending approval card + reduce qty + Approve (TOTP in LIVE) / Reject popup, broker diff drawer + Resolve modal, alert list + Acknowledge button, Web Push opt-in, failover probe button | `GET /api/v1/oms/{mode}/approvals`, `POST /api/v1/action-center/{req_id}/{approve,reject}`, `POST /api/v1/oms/{mode}/approvals/{order_id}/decide`, `GET /api/v1/brokers/reconciliation/diffs`, `POST /api/v1/brokers/reconciliation/diffs/{diff_id}/resolve`, `GET /api/v1/notifications`, `POST /api/v1/notifications/{notif_id}/ack`, `POST /api/v1/notifications/{push-subscriptions,test-failover}`, `tf.alerts.emit.*`, `tf.alerts.ack` | **100% Backed** |
| **04** | `Risk & Rules` (`/rms`) | Stress matrix heatmap, margin donut, what-if margin simulator drawer, tighten/loosen limits modal (TOTP when loosening), rule change history drawer, upcoming circulars, override modal | `GET /api/v1/rms/accounts/{id}/{margin,stress}`, `POST /api/v1/rms/what-if/margin`, `PUT /api/v1/rms/profiles/{level}/{target_key}`, `GET /api/v1/policies/{active,runtime-state}`, `POST /api/v1/policies/dry-run`, `PUT /api/v1/policies/activate`, `GET /api/v1/rules/{as-of,session,upcoming,history}`, `POST /api/v1/rules/overrides`, `tf.risk.span.updated`, `tf.policy.updated`, `tf.rules.circular.radar` | **100% Backed** |
| **05** | `Daily Tasks & Storage` (`/jobs`) | DAG checklist graph, radial progress rings, task row expand -> **live tail log drawer**, pause/resume/cancel buttons, failed-task DLQ replay button, **Segregated Broker Feed Lanes** card + rebalance button, storage bar + **`~15 GB/yr` live / `~29 GB` 5-yr tiering breakdown**, speed self-test button | `GET /api/v1/jobs`, `GET /api/v1/jobs/{job_id}/logs?tail=200`, `GET /api/v1/jobs/dags/{id}`, `POST /api/v1/jobs/dags/{id}/cancel`, `POST /api/v1/jobs/{id}/{pause,resume,cancel}`, `POST /api/v1/jobs/dlq/{id}/replay`, `GET /api/v1/brokers/ws-lanes`, `POST /api/v1/brokers/ws-lanes/rebalance`, `GET /api/v1/storage/tiering-breakdown`, `GET /api/v1/system/compute/status`, `POST /api/v1/system/compute/self-test`, `GET /api/v1/analytics/storage-health`, `tf.jobs.events`, `tf.compute.telemetry` | **100% Backed** |
| **06** | `Strategy Discovery` (`/strategy-lab`) | Rule tree SVG, gauntlet scorecard gauges, coverage heatmap + trial detail drawer, minimum capital bar, start discovery modal, approve fill calibration (TOTP), stale invalidation modal, attribution panel | `POST /api/v1/discovery/campaigns`, `GET /api/v1/strategies/{id}/{ir,gauntlet}`, `GET /api/v1/registry/{coverage,counters,memo/stats}`, `GET /api/v1/registry/trials/{trial_id}`, `POST /api/v1/registry/invalidate`, `GET /api/v1/positions/{id}/attribution`, `POST /api/v1/oms/calibration/{ver}/approve`, `tf.strategy.campaign.event`, `tf.registry.events` | **100% Backed** |
| **07** | `Trade Journal` (`/journal`) | `Daily\|Weekly\|Monthly\|Yearly` + `FY/Cal` switcher, 8-axis grouping selector, monthly P&L calendar heatmap, expanded per-trade deep-dive (*Was Entry Perfect?*, *Was Exit Perfect?*, Edge Ratio, Giveback %, Worst-Dip/Best-Peak, Efficiency Quadrant, Itemized Fees & Slippages Waterfall, structured reasons), playbook/mistake tag & note editor, tick replay scrubber, similar-trades popup, RL/adaptive learning evolution timeline, Model & Strategy comparison matrices, postmortem card, CSV/Parquet export | `GET /api/v1/journal/rollups`, `GET /api/v1/journal/calendar`, `GET /api/v1/journal/trades/{decision_id}/timing-counterfactual`, `GET /api/v1/journal/comparisons/{models,strategies}`, `GET /api/v1/journal/rl-evolution`, `PATCH /api/v1/journal/trades/{decision_id}/tags`, `GET /api/v1/ledger/decisions`, `GET /api/v1/ledger/decisions/{id}/replay?include_ghost_ticks=true`, `POST /api/v1/ledger/decisions/{id}/similar`, `GET /api/v1/ledger/postmortems/latest`, `POST /api/v1/ledger/exports`, `POST /api/v1/kernel/replay/verify`, `tf.ledger.events`, `tf.journal.rollups.updated` | **100% Backed** |
| **08** | `AI & Market Mood` (`/ml-autofactory`) | Market mood area chart, shift meter, accuracy/drift gauges, clear-fallback modal (TOTP), funnel SVG, shadow slots drawer (`<= 10`), `Pause Overnight Discovery` toggle, budget config drawer | `GET /api/v1/ml/models/{id}`, `GET /api/v1/ml/drift/{hash}`, `POST /api/v1/ml/models/{hash}/clear-fallback`, `GET /api/v1/regime/{current,affinity-matrix,allocations}`, `GET /api/v1/autofactory/{status,shadow-slots}`, `GET /api/v1/autofactory/campaigns/{id}/funnel`, `POST /api/v1/autofactory/toggle`, `PATCH /api/v1/autofactory/config`, `tf.regime.state`, `tf.ml.drift.alert`, `tf.autofactory.events`, Valkey `tf:c17:autonomy_enabled` | **100% Backed** |
| **09** | `Live Promotions` (`/lifecycle`) | 9-stage step-ladder matrix, slide-over 11-item readiness dossier drawer, compile dossier button, Approve (TOTP) / Reject modal, Winding Down / Retired brake button (no TOTP), broker switch modal (TOTP) | `GET /api/v1/governance/matrix`, `POST /api/v1/governance/dossiers`, `POST /api/v1/governance/dossiers/{id}/{approve,reject}`, `POST /api/v1/governance/deployments/transition`, `POST /api/v1/governance/migrations`, `tf.certs.updated` | **100% Backed** |
| **10** | `Tax & ITR` (`/tax`) | FY selector, gains donut, audit gauge, advance tax bars, TLH radar, CSV import modal (`<= 50 MiB`), **reconcile statement diff button + diff drawer**, add expense form, Lock FY modal (TOTP), Download 8-file CA Pack button | `GET /api/v1/tax/fy/{fy}/{summary,tlh-radar,export-pack}`, `POST /api/v1/tax/fy/{fy}/{import-csv,expenses,lock}`, `POST /api/v1/tax/fy/{fy}/reconcile-diff`, `tf.tax.fy_recomputed` | **100% Backed** |
| **11** | `Symbol Picker` (`/screener`) | 12 core symbols ranking bar, 7-factor radar, tier budget + storage gauge, pin/exclude actions with active-risk lock modal, on-demand refresh button | `GET /api/v1/screener/{universe,scores,tier-budgets}`, `POST /api/v1/screener/{pin,exclude,run}`, `tf.screener.snapshot.updated` | **100% Backed** |
| **12** | `This Machine & Backup` (`/fleet`) | Auto-detected host gauges, re-detect host button, storage profile cards, **Export Portable Backup modal (TOTP)**, Import Portable Backup modal (TOTP), **Move Off Cloud Remote modal (TOTP)**, **Restore Drill History drawer**, 20-drill safety scorecard pills | `GET /api/v1/host/profile`, `POST /api/v1/host/detect`, `GET /api/v1/host/storage-profiles`, `POST /api/v1/storage/portable/export`, `POST /api/v1/host/portable/import`, `POST /api/v1/storage/remotes/{remote_id}/migrate-off`, `GET /api/v1/storage/restore-drills?limit=20`, `GET /api/v1/chaos/scorecards` | **100% Backed** |
| **13** | `Data Analytics` (`/data-analytics`) | 4-stage pipeline readiness gate cards (*Backtesting / Model Training / Paper Trading / Live Trading*) + **Recheck Readiness** button, multi-year coverage calendar heatmap + symbol drill-down drawer, provenance mix bars, `ATM ± 10` option chain completeness grid, open missing data & gaps table + expanded row **Fill Missing Data Now** button, **Segregated Broker Feed Lanes** & cross-broker quality panel, **`~15 GB/yr` live / `~29 GB` 5-yr tiering breakdown** + `< 120 MB/yr` permanent PG strip, **Download Readiness Report** button | `GET /api/v1/analytics/readiness`, `POST /api/v1/analytics/readiness/recompute`, `GET /api/v1/analytics/coverage/summary`, `GET /api/v1/analytics/coverage/symbol/{instrument_key}`, `GET /api/v1/analytics/option-chain-health`, `GET /api/v1/analytics/gaps`, `POST /api/v1/analytics/gaps/{gap_id}/backfill`, `GET /api/v1/analytics/feed-quality`, `GET /api/v1/analytics/ws-lane-health`, `GET /api/v1/analytics/storage-health`, `GET /api/v1/storage/tiering-breakdown`, `POST /api/v1/analytics/export-report`, `tf.analytics.readiness.updated`, `tf.analytics.gap.detected`, Valkey `tf:c23:readiness:{stage}` | **100% Backed** |

#### 6.4.2 Extended Operational Cards (`m0023` / `m0024` — 100% Backend-Backed, Plain-English Copy)
| Plain-English UI Card Title | Views | What the Operator Sees (Zero Jargon!) | Exact Backend Endpoints & Backing Tables |
|---|---|---|---|
| **Segregated Broker Feed Lanes** | Views **`05`** (`/jobs`) & **`13`** (`/data-analytics`) | Live lane split per broker showing Fast Order Lane vs Core Price Lane vs Background Option Lane, latency dot, failover count, and one-click **Rebalance Lanes** button | `GET /api/v1/brokers/ws-lanes`, `POST /api/v1/brokers/ws-lanes/rebalance`, `GET /api/v1/analytics/ws-lane-health` (`ws_lane_assignments`, `ws_lane_failover_events`) |
| **Execution Protection & Trade Safety** | Views **`03`** (`/action-center`) & **`04`** (`/rms`) | Broker-held Emergency Stop-Loss link status (resized automatically on partial fills), Exchange Order-to-Trade gauge (`28:1` amber warn / `35:1` crimson brake), Market Price Protection collar badge, Slippage Circuit status, and Execution Incident Log drawer | `GET /api/v1/oms/execution-protection`, `GET /api/v1/oms/incidents` (`oms_disaster_sl_links`, `oms_otr_and_slippage_guards`, `oms_execution_incident_log`) |
| **Autonomous Self-Learning Loop** | Views **`07`** (`/journal`) & **`08`** (`/ml-autofactory`) | 3-Loop status strip (Fill Realism Calibrator, Offline Learning + 95% Safety Floor, Journal Discovery Hints), 5-Mood Retention Matrix (`max -5%` drop), 20-Day Practice Probation timer, Weekly Learning Brief cards, and one-click **Roll Back Helper** button (no phone code required for safety rollback) | `GET /api/v1/rl/closed-loop/status`, `GET /api/v1/rl/ope-evaluations`, `GET /api/v1/rl/feedback-directives`, `POST /api/v1/rl/rollback/{policy_id}` (`rl_replay_manifests`, `rl_ope_evaluations`, `rl_feedback_directives`) |
| **Honest `~15 GB/yr` Live / `~29 GB` 5-Yr Tiering Breakdown** | Views **`05`** (`/jobs`), **`12`** (`/fleet`) & **`13`** (`/data-analytics`) | Stacked disk gauge proving **`~15 GB/yr` live capture** (`~42–60 MB/trading day`, zero CAS/overnight ticks) + **`~14 GB` cold 2021–2024 1m OHLCV = `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)**, `< 120 MB/yr` permanent PG, `< 25 MB` 5-yr rules, and `0 GB` permanent Gold (`ADR-C13-07`) | `GET /api/v1/storage/tiering-breakdown` (`ADR-C13-07`) |

> **Audit Verdict:** `13/13` views verified · `0` unbacked screens · `0` dead buttons · `0` browser-side financial math.

### 6.5 PostgreSQL 17 DDL, WebSocket Protocol & Service Worker Rules
```sql
CREATE TABLE ui_operator_preferences (
    operator_id            UUID PRIMARY KEY,
    default_mode           TEXT NOT NULL DEFAULT 'PAPER' CHECK (default_mode IN ('PAPER', 'LIVE')),
    ws_conflation_ms       INT NOT NULL DEFAULT 150 CHECK (ws_conflation_ms BETWEEN 50 AND 1000),
    p0_audio_siren_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    colorblind_palette     BOOLEAN NOT NULL DEFAULT FALSE,
    pinned_underlyings     TEXT[] NOT NULL DEFAULT ARRAY['NIFTY', 'BANKNIFTY', 'FINNIFTY'],
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE ui_push_subscriptions (
    subscription_id        UUID PRIMARY KEY,
    operator_id            UUID NOT NULL REFERENCES ui_operator_preferences(operator_id) ON DELETE CASCADE,
    device_label           TEXT NOT NULL,
    endpoint_url           TEXT NOT NULL UNIQUE,
    p256dh_key             TEXT NOT NULL,
    auth_secret_enc        BYTEA NOT NULL,
    active                 BOOLEAN NOT NULL DEFAULT TRUE,
    last_success_at        TIMESTAMPTZ,
    created_at             TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE ui_saved_views (
    view_id                UUID PRIMARY KEY,
    operator_id            UUID NOT NULL REFERENCES ui_operator_preferences(operator_id) ON DELETE CASCADE,
    route_path             TEXT NOT NULL,
    view_name              TEXT NOT NULL,
    filter_json            JSONB NOT NULL,
    created_at             TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (operator_id, route_path, view_name)
);
```

```typescript
export type WsClientFrame =
  | { type: "Subscribe"; topics: string[]; conflation_ms?: number }
  | { type: "Unsubscribe"; topics: string[] }
  | { type: "Ping"; client_ts_ms: number };

export type WsServerFrame =
  | { type: "Snapshot"; topic: string; seq: number; server_ts_ms: number; payload: unknown }
  | { type: "Delta"; topic: string; seq: number; dropped_in_bucket: number; server_ts_ms: number; payload: unknown }
  | { type: "Heartbeat"; server_ts_ms: number; active_topics: number }
  | { type: "StaleWarning"; topic: string; last_real_tick_age_ms: number; reason: string }
  | { type: "Error"; code: "WS_ERR_TOPIC_LIMIT" | "WS_ERR_UNAUTHORIZED" | "WS_ERR_BAD_TOPIC"; message: string };
```

| Service Worker URL Pattern | Cache Strategy | Rationale |
|---|---|---|
| `/assets/*` | `CacheFirst` (immutable) | Instant load for content-hashed static files |
| `/icons/*`, `/manifest.webmanifest` | `StaleWhileRevalidate` | PWA icons & installability |
| `/api/*`, `/ws/*`, `/oob-kill/*`, `/auth/*` | **`NetworkOnly` (NEVER cached)** | Fresh live balances, positions, emergency stop & session checks |

#### Responsive Breakpoint Matrix
| Breakpoint | Viewport | Sticky Safety Bar Layout | Navigation | Table / Chart Adaptation | Emergency Stop |
|---|---|---|---|---|---|
| **Desktop** | `>= 1280px` | Single `56px` row: Mode + P&L + Tilt + Margin + Cushion + Mood + 3 Broker Dots + Bell + **`EMERGENCY STOP`** | Left collapsible sidebar (`220px` / `64px`) | Multi-column tables + side-by-side SVG charts | Permanent right-pinned (`>= 140×36 px`) |
| **Tablet** | `768–1279px` | Compact `56px` row: Mode + P&L + Margin + Cushion + Mood + `3/3 OK` pill + Bell + **`STOP`** | Icon rail (`64px`) | Secondary columns expand in drawer | Permanent right-pinned (`>= 88×44 px`) |
| **Mobile PWA** | `< 768px` | `52px` top bar: Mode pill + Net P&L + dot + **`STOP`** (`>= 44×44 px`) | Bottom 4-tab bar (`Home`, `Approvals`, `Alerts`, `More`) | Stacked single-symbol cards & tabbed Call/Put view | Always 1 tap away at top-right |

### 6.6 Scaffold v1.2.3 Reuse, Ingress & `ErrorBody` Contract
- **Migrations Anchor:** `crates/app-migrations/src/lib.rs` registers `m0020_tf_c20_chaos_ui_and_sql_roles.rs` (checked by `make check-migrations`).
- **Ingress & Tailnet (`infra/ingress/Caddyfile`, `ui/nginx.conf`):** `truefill-ingress` (`caddy:2.11.9-alpine`, `:80/:443`) routes `/oob-kill/trip` (`no-store`, zero rate limit -> `truefill-api-gateway:3000` -> `host.docker.internal:9199/oob-kill/trip`), `/ws/v1/stream`, `/api/v1/*`, `/webhooks/v1/*`, and static `truefill-ui:8080` (`alpine:3.23` unprivileged `nginx:8080`, `/tmp/*` temp dirs, immutable `/assets/`, `no-cache` `index.html|sw.js|manifest.webmanifest`).
- **Unified `ErrorBody`:** Gateway returns RFC 7807 `ErrorBody` mapped in `ui/src/lib/api.ts` to friendly plain-English messages (never raw internal codes). Global `2 MiB` body cap (with `50 MiB` route override for tax CSV imports).
- **Cross-Tab Sync:** `BroadcastChannel("truefill_safety_state")` keeps mode and stop status identical across tabs in `< 20 ms`.

---

## 7. Detailed Flows & Isolation Diagrams

### 7.1 Cockpit, Live Stream Proxy & Emergency Stop Architecture
```mermaid
flowchart TB
  subgraph BROWSER["Plain-English React 19 Cockpit (Desktop / Tablet / Mobile)"]
    HDR["Sticky Safety Bar\n(REAL MONEY / PRACTICE MODE / STOP ACTIVE\n3 Brokers: Zerodha | Dhan | Fyers)"]
    VIEWS["13 Visual-First Views\n(Home | Option Chain | Approvals | Risk |\nTasks | Discovery | Journal | AI Mood |\nPromotions | Tax | Symbols | Machine | Analytics)"]
    SW["Offline Asset Cache\n(Static Assets ONLY; Live Paths NetworkOnly)"]
  end

  GW["Secure API Gateway (TLS 1.3)\nREST DTOs + 150 ms Coalesced Stream"]
  OOB["Isolated Emergency Stop Route\n(No Rate Limit -> Local Watchdog :9199)"]
  BE["Rust Backend Services\n(Live Engine | Feeds | Discovery | Tax)"]

  HDR -->|"One-Tap Stop (< 100 ms)"| OOB
  VIEWS <-->|"Plain-English DTOs +\nCoalesced Stream (~6.7 Hz)"| GW
  HDR <-->|"1 s Snapshot & Heartbeat"| GW
  SW -. "Static Bundle Only" .-> VIEWS
  OOB --> LATCH["Hard Stop Latch & Flatten"]
  GW <--> BE

  classDef hdr fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef ui fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gw fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef be fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef sw fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class HDR,OOB,LATCH hdr
  class VIEWS ui
  class GW gw
  class BE be
  class SW sw
```

### 7.2 Crash-Isolation Error Boundary Tree
```mermaid
flowchart TB
  ROOT["AppRoot + SessionProvider + StreamProvider"] --> SHB["SafetyHeaderErrorBoundary\n(Raw HTML Fallback -> POST /oob-kill/trip)"]
  SHB --> HDR["Sticky Safety Bar + Stop Dialog + Data Paused Banner"]
  ROOT --> MAIN["Main Navigation Shell"]
  MAIN --> RB["RouteErrorBoundary (Per View)\n(Reload View + Friendly Support ID)"]
  RB --> WB1["WidgetErrorBoundary A (Active Broker Cards)"]
  RB --> WB2["WidgetErrorBoundary B (SVG Waterfall / Charts)"]
  RB --> WB3["WidgetErrorBoundary C (Heatmaps / Tables)"]

  classDef safe fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef root fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef iso fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef wid fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a

  class SHB,HDR safe
  class ROOT,MAIN root
  class RB iso
  class WB1,WB2,WB3 wid
```

### 7.3 State Transition Guard Table (Connection & Safety Framing)
| From State | Event | Guard Condition | Target State | Visual Outcome |
|---|---|---|---|---|
| `CONNECTING` | Initial snapshot | `stop_active == false`, `mode == PAPER` | `PRACTICE_LIVE` | Blue `#1d4ed8` top border + `PRACTICE MODE` |
| `CONNECTING` | Initial snapshot | `stop_active == false`, `mode == LIVE` | `REAL_LIVE` | Crimson `#be123c` top border + `REAL MONEY` |
| `*_LIVE` | Silence `>= 3,000 ms` | Watchdog fires | `DATA_PAUSED` | Amber `DATA PAUSED` banner; prices dimmed; trade buttons disabled |
| `DATA_PAUSED` | Fresh snapshot | Reconnect succeeds | `*_LIVE` | Clear banner; restore live contrast |
| `ANY` | Stop triggered | Backend confirms latch | `STOP_LOCKED` | Pulsing crimson banner; all order actions locked |
| `STOP_LOCKED` | Resume complete | Clean recon + authenticator code + reason (`>= 12` chars) | `*_LIVE` | Clear lock; restore framing |

---

## 8. Edge Cases & Safety Guarantees

| ID | Scenario | Detection | Deterministic Behavior |
|---|---|---|---|
| `EC-UI-01` | Stream drops silently leaving frozen P&L | `>= 3,000 ms` silence watchdog | Show amber **`DATA PAUSED — RECONNECTING`**, dim prices, disable trade buttons, reconnect with jittered backoff |
| `EC-UI-02` | Expiry-day tick burst freezes browser | Server `150 ms` coalescing + virtualized rows | Holds `>= 60 fps` (`p95 < 16.6 ms`) |
| `EC-UI-03` | Confusing practice vs real money | Color-coded top bar & framing | `#be123c` crimson `REAL MONEY` vs `#1d4ed8` blue `PRACTICE MODE` + confirm modal |
| `EC-UI-04` | Chart widget throws JS error | `WidgetErrorBoundary` | Isolates crash inside that card; Sticky Safety Bar stays 100% live |
| `EC-UI-05` | Sticky Safety Bar itself crashes | `SafetyHeaderErrorBoundary` | Raw HTML red **`EMERGENCY STOP`** button directly calls `POST /oob-kill/trip` |
| `EC-UI-06` | Cached stale API response | SW `NetworkOnly` policy | Live/stop/auth endpoints never enter Cache Storage |
| `EC-UI-07` | Double-click on Approve button | Disabled state + `X-Idempotency-Key` | Backend processes strictly once |
| `EC-UI-08` | Mobile hides Emergency Stop in menu | Responsive invariant | Pinned top-right `>= 44×44 px` on every mobile screen |
| `EC-UI-09` | Broker capital snapshot outdated | `capital_stale == true` | Broker card shows amber *"Balance Outdated — New Entries Paused"* |
| `EC-UI-10` | Candidate ranked below conviction floor or margin exhausted | Top-20 decreasing-conviction allocator (`ADR-C16-05`) | Card shows *"Queued / Skipped — Conviction < 75% or Live Margin Reserve Full"* |
| `EC-UI-11` | Insufficient live funds for min lot + buffer | `free_margin < min_required` | Card shows crimson shortfall bar + *"Add Funds or Lower Risk Before Going Live"* |
| `EC-UI-12` | Unresolved tax mismatch on FY lock | Backend returns `409` | UI keeps Lock button disabled and highlights exact scrip rows |
| `EC-UI-13` | Jargon accidentally added in PR | CI regex audit (`PRE-UI-07`) | Build fails immediately listing offending file & line |

---

## 9. ADRs & RFCs

### `ADR-UI-01` — Server-Coalesced Live Stream (`150 ms`) & Zero Browser Trading Math
- **Status:** Accepted
- **Decision:** Keep the browser strictly a visual display and authenticated command shell driven by OpenAPI 3.1 DTOs and a `150 ms` server-coalesced stream. Zero pricing, margin, scaling, or tax math runs in TypeScript.

### `ADR-UI-02` — Isolated Sticky Safety Bar Above All Error Boundaries
- **Status:** Accepted
- **Decision:** Mount `SafetyHeader` outside all route/widget error boundaries inside `SafetyHeaderErrorBoundary`, whose raw-HTML fallback calls `POST /oob-kill/trip` directly.

### `ADR-UI-03` — Strict `NetworkOnly` PWA Rules for Live & Safety Paths
- **Status:** Accepted
- **Decision:** Cache only content-hashed `/assets/*` files; enforce `NetworkOnly` for `/api/*`, `/ws/*`, `/oob-kill/*`, and `/auth/*`.

### `ADR-UI-04` — Plain-English Non-Technical Visual-First Operator Interface — Zero Internal Spec Identifiers & Bundled Paper Artifacts
- **Status:** Accepted (Locked)
- **Context:** Exposing internal engineering identifiers (`C01..C23`, `RACE-*`, `ARCH-*`, `TFWL`, `BLAKE3`, `pgvector`, `HNSW`, `BOCPD`, `S_prb`, `CompactL5`, `Float16`, `m0021`, `m0022`, `Valkey`, `NATS`, or bare `MAE`/`MFE` without plain tooltips), multi-Mac LAN terminology, or retired brokers (`AngelOne`, `Upstox`) overwhelms a solo operator and invites misinterpretation under live market pressure.
- **Decision:**
  1. Every user-facing label, tab, header, tooltip, chart legend, alert message, and button uses **plain English only** — strictly **zero** internal spec codes or engineering jargon anywhere in rendered UI copy (enforced by CI lint `PRE-UI-07`).
  2. Rename all **13 views** to trader-friendly titles (`Home`, `Option Chain`, `Approvals & Alerts`, `Risk & Rules`, `Daily Tasks & Storage`, `Strategy Discovery`, `Trade Journal`, `AI & Market Mood`, `Live Promotions`, `Tax & ITR`, `Symbol Picker`, `This Machine & Backup`, `Data Analytics`).
  3. Display **3 segment-locked brokers ONLY** (`Zerodha · Stocks`, `Dhan · F&O`, `Fyers · Commodities`), feature the **Max 1 Active Symbol Per Broker + Live Capital & Conviction Scaling Card** on `Home`, render rich **SVG charts/donuts/gauges/waterfalls/heatmaps**, and show one **auto-detected single host** (Mac or unknown Cloud VM) with portable USB / optional Google Drive backup.
  4. Bundle the full visual design reference inside the repository at **[Bundled Paper UI Design Book](../design/paper/README.md)** (`design/paper/` ships PNGs, JSX, **`20` shared components**, **`93` semantic tokens**, and combined PDF directly inside the repo).
- **Consequences:** Immediate comprehension under stress, zero jargon drift, clean separation between operator UI copy and developer backend contracts, and self-contained offline design artifacts.

### ADR-UI-05: Full-Page Scrollable Canvas, High-Detail Plain-English Progressive Disclosure & 64-Artboard Exhaustive Coverage
- **Status:** Accepted (Locked)
- **Context:** Compact preview frames clip operational details (lower option strikes, multi-leg risk breakdowns, tax worksheets, backup telemetry, timing counterfactuals, data-readiness gates, and empty/error states), while vague *"phone code"* labels confuse traders into expecting SMS OTPs instead of an offline authenticator app. Across TrueFill's **`93` ADRs / `58` RFCs**, the cockpit must remain **simplified in language yet exhaustive in operational detail** so a solo operator never has to leave a page to verify rupees, risk, slippage, timing quality, data readiness, storage, or tax state.
- **Decision:**
  1. **Simplified Language, Full Operational Depth:** Keep every visible word in plain trader English (`ADR-UI-04`) while rendering complete live operational detail via progressive disclosure:
     - Live rupee breakdowns with collateral, haircut, and free-margin columns.
     - Expandable multi-leg position rows showing **both collapsed and expanded inline drawers**.
     - Plain-English *"What this means"* explainers alongside every metric, warning, and decision check.
     - Exact IST timestamps and order lifecycle timelines (`Created → Sent → Ack → Partial → Filled`) with **slippage in rupees & bps**.
     - Multi-chart inline SVG dashboards, **full 15-strike option chains**, and complete **11-item SEBI checklists**.
     - Complete **Trade Journal** deep-dives (*Was Entry Perfect?*, *Was Exit Perfect?*, Edge Ratio, Giveback %, Worst-Dip/Best-Peak with plain tooltips, Efficiency Quadrant, itemized fees & slippages waterfall, playbook/mistake tags, adaptive learning evolution timeline, model/strategy comparison matrices, and `FY/Cal` monthly heatmap).
     - Complete **Data Analytics** readiness screen (4-stage readiness gates, multi-year coverage calendar, provenance mix bars, `ATM ± 10` strike completeness grid, gap backfill drawer, cross-broker feed quality, and `< 120 MB/yr` permanent PG + `~15 GB/yr` live / `~29 GB` 5-yr storage strip).
     - Full tax worksheets (**Section 43(5)**, **44AB**, advance tax calculator, **8-file CA Pack manifest**).
     - Per-symbol **`~15 GB/yr` live / `~29 GB` 5-yr storage tables** (`<= 45 GB` cap on `256 GB` SSD, `< 120 MB/yr` permanent records, `< 25 MB` 5-yr rules, `0 GB` permanent Gold, automatic cache `2–16 GB`) and hardware / USB Vault / optional cloud backup telemetry.
  2. **Full-Page Scrollable Design Contract:** Paper design artboards ALWAYS show the **complete scrollable page top-to-bottom (`height: fit-content`, zero clipped sections)** regardless of desktop, tablet, or mobile viewport height. Responsive scrolling occurs at runtime inside the browser — never by truncating design artboards.
  3. **Plain-English Authenticator Clarification (`6-Digit Phone Code (Authenticator App)`):** Every confirmation prompt labels TOTP explicitly as **"6-Digit Phone Code (Authenticator App)"** — an **offline 30-second rolling TOTP code** from Apple Passwords, Google Authenticator, 1Password, or Authy. It is **never** an SMS OTP, **never** required for Emergency Stop or tightening risk limits, and required **only** for risk-increasing or final actions:
     - Going live (`PRACTICE MODE` → `REAL MONEY`)
     - Resuming after Emergency Stop
     - Loosening risk limits
     - Manually approving a live order
     - Manually closing a live position
     - Resetting a paused AI helper
     - Locking a tax year
  4. **Exact 64-Artboard Full-Page Coverage Map (`16` Pages):**

| Page / Section | Artboard Count | ID Range | Exact Full-Page Coverage |
|---|---|---|---|
| `00 · Design System & Components` | `4` | `00.1`–`00.4` | Tokens, colors & safety states, reusable components, empty/loading/error patterns, motion & accessibility |
| `01 · Home` through `13 · Data Analytics & Readiness` (`13` pages) | `52` (`4`/page) | `01.1`–`13.4` | For **each** of the 13 pages: **`XX.1`** Full Page (Live/Filled) · **`XX.2`** Edge Cases / Warnings / Degraded States · **`XX.3`** Empty / Onboarding / Loading Skeleton / Error States · **`XX.4`** Popups, Hidden Drawers, Collapsed `64px` Rail, Hover/Focus/Active/Disabled Interactions & Animations |
| `14 · Safety Modals & Error States` | `3` | `14.1`–`14.3` | Emergency Stop & Resume Checklist, 6-Digit Phone Code (Authenticator App) Confirm & Quick Search, Error Screens & Recovery Bar |
| `15 · Mobile App & Tablet` | `5` | `15.1`–`15.5` | Full-scrollable mobile & tablet views (Mobile Home, Mobile Approvals Phone-Code Sheet, Mobile Option Chain Feed Paused, Mobile Emergency Stop Halted, Tablet Side-by-Side Home) |
| **Total** | **`64`** | **`16` pages** | `100%` unclipped top-to-bottom (`height: fit-content`) |

- **Consequences:** Designers and engineers verify every collapsed/expanded row, hidden drawer, degraded warning, empty/error state, and mobile/tablet layout in full without clipped screenshots or ambiguous SMS-vs-TOTP prompts.

### `ADR-UI-06` — Zero Manual Custom Trade UI & Exhaustive 102-Screen Full-Page Permutation Spec
- **Status:** Accepted (Locked)
- **Context:** TrueFill is a 100% autonomous **intraday MIS** systematic desk governed by `ARCH-14` (`IntradayMisOrder` typestate), `08:45 IST` per-broker pre-market risk derivation ([C03/C16 Sub-Spec](subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md)), Top-20 decreasing-conviction allocation, strict CAS (Closing Auction Session) lockout, and bi-temporal historical rule tracking (`2021–2026`, [C10 Sub-Spec](subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md)). Exposing manual `Buy Call`, `Sell Call`, `Place Order`, or ad-hoc order-ticket widgets invites impulsive discretionary risk that undermines high-conviction selectivity and breaks `IntradayMisOrder` governance. Meanwhile, expanding the `64`-screen Paper baseline by `38` full-page scrollable permutation screens (`102` total across `16` pages) ensures every single period switcher, grouping axis, counterfactual drawer, rule-history timeline, CAS lockout window, Top-20 conviction queue, short-margin audit, and rate-limit simulation profile is visually verified before frontend implementation.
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

### `RFC-UI-01` — Read-Only `Cmd+K` Quick Jump & Keyboard Replay Scrubber
- **Proposal:** Fuzzy jump across symbols, trades, strategies, and notices (`Cmd+K`) plus `Space`/`←`/`→` frame stepping on `Trade Journal` replay.

### `RFC-UI-02` — Colorblind-Safe High-Contrast Palette Toggle
- **Proposal:** Optional blue/orange (`#2563eb`/`#ea580c`) profit/loss palette toggle with explicit `+`/`-` icons while keeping crimson hazard striping on the Emergency Stop lock banner.

### `RFC-UI-03` — OpenAPI-Backed Journal/Risk/Top-20/Rules Permutation Contract
- **Proposal:** Bind all `38` new Paper permutation screens (`01.5..15.8`) directly to typed OpenAPI 3.1 endpoints documented in [`API_DESIGN_AND_CONTRACTS.md`](../pillars/API_DESIGN_AND_CONTRACTS.md) and backed by `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs` (`8` tables):
  - **Rules & Windows:** `/api/v1/rules/history`, `/api/v1/rules/updater-runs`, `/api/v1/rules/contiguous-windows`
  - **Risk & Top-20:** `/api/v1/risk/premarket-plan`, `/api/v1/risk/short-margins`, `/api/v1/risk/rate-limits`, `/api/v1/conviction/top20`
  - **Journal Permutations:** `/api/v1/journal/periods/{period}`, `/api/v1/journal/group-by/{axis}`, `/api/v1/journal/trades/{id}/counterfactuals`, `/api/v1/journal/model-vs-strategy`, `/api/v1/journal/rl-learnings`
  - **Screener & Analytics:** `/api/v1/screener/excluded`, `/api/v1/screener/fno-history`, `/api/v1/analytics/coverage-5yr`, `/api/v1/analytics/ws-lanes`
  - **CI Contract Enforcement:** Fail `make contracts` if any manual custom order endpoint (`POST /api/v1/orders/manual`, `POST /api/v1/orders/custom`, or ad-hoc order creation route) appears in `openapi.json`, or if any UI view fails `PRE-UI-08`.

---

## 10. Verification & Acceptance Criteria

- [ ] **Plain-English Copy Audit (`PRE-UI-07`):** Automated CI scan over rendered UI strings (`ui/src/views/**`, `ui/src/shell/**`, `ui/src/components/**`) reports **`0`** matches for `C01..C23`, `RACE-*`, `ARCH-*`, `TFWL`, `BLAKE3`, `pgvector`, `HNSW`, `BOCPD`, `S_prb`, `CompactL5`, `Float16`, `m0021`, `m0022`, `Valkey`, `NATS`, `AngelOne`, `Upstox`, `AIR_24G`, `PRO_24G`, `MAX_128G`, `3-Mac`, or bare `MAE`/`MFE` without plain tooltip.
- [ ] **13-View & 3-Broker Visual QA (`make visual-qa`):** Playwright screenshots across Desktop (`1280px+`), Tablet (`768×1024`), and Mobile (`390×844`) confirm all 13 plain-English views (incl. upgraded `Trade Journal` and `Data Analytics`), all inline SVG visualizations, the **3-Broker Single-Symbol & Live Capital Scaling Card**, and pinned mobile **`STOP`** button (`>= 44×44 px`) render cleanly with zero overflow.
- [ ] **13/13 Backend Coverage Gate:** Every view, drawer, popup, modal, and button in Section 6.4.1 resolves to a live OpenAPI 3.1 route in `API_DESIGN_AND_CONTRACTS.md` (`0` dead buttons, `0` unbacked screens).
- [ ] **Zero-Manual-Trade UI & API Gate (`PRE-UI-08`, `ADR-UI-06`, `ARCH-14`):** CI scan proves `0` `Buy Call`, `Sell Call`, `Place Order`, or custom order-ticket controls anywhere in `ui/src/**` and `0` manual custom order-creation routes in `openapi.json` (governance & close-only flatten controls only).
- [ ] **Design Artifact Parity:** Verify [Bundled Paper UI Design Book](../design/paper/README.md) stays synced with the 13 views, **102 full-page scrollable artboards (`16` pages: `64` baseline + `38` new permutations `01.5..15.8`)**, **`93` semantic tokens**, and **`20` shared components** (new Pass 3 PNG exports pending; zero broken image embeds).
- [ ] **Safety Isolation & Performance Tests:** `SafetyHeaderErrorBoundary` raw HTML stop fallback test passes; `3,100 ms` `DATA PAUSED` test passes; `500`-symbol `10 Hz` stream sustains `>= 60 fps` (`p95 < 16.6 ms`); bundle `< 350 KiB` gzipped; `0` secrets in browser JS storage; `make contracts` shows `0` OpenAPI drift; `make ui-check` and `make check-migrations` pass `100%`.

### 10.1 Design System, Safety Modals & Mobile/Tablet Paper UI Reference Screens (`64` Artboards / `16` Pages)
Rendered full-page scrollable references bundled in [`design/paper/screens/`](../design/paper/screens/):

#### `00 · Design System & Reusable Components`
![Design System — Colors, Fonts & Safety States](../design/paper/screens/00-design-system/00-1-colors-fonts-safety-states.png)
![Design System — Reusable UI Parts](../design/paper/screens/00-design-system/00-2-reusable-ui-parts.png)
![Design System — Empty, Loading & Error States](../design/paper/screens/00-design-system/00-3-empty-loading-error-states.png)
![Design System — Motion & Accessibility Guide](../design/paper/screens/00-design-system/00-4-motion-accessibility-guide.png)

#### `14 · Safety Modals & Error States`
![Safety Modals — Emergency Stop & Resume Checklist](../design/paper/screens/14-safety-modals-and-error-states/14-1-emergency-stop-resume-checklist.png)
![Safety Modals — Phone Code, Paper/Live & Quick Search](../design/paper/screens/14-safety-modals-and-error-states/14-2-phone-code-paper-live-quick-search.png)
![Safety Modals — Error Screens & Offline Recovery Bar](../design/paper/screens/14-safety-modals-and-error-states/14-3-error-screens-offline-recovery-bar.png)

#### `15 · Mobile App & Tablet Layouts`
![Mobile — Home Full Scroll Live Money](../design/paper/screens/15-mobile-and-tablet/15-1-mobile-home-full-scroll-live-money.png)
![Mobile — Approvals Phone-Code Sheet](../design/paper/screens/15-mobile-and-tablet/15-2-mobile-approvals-phone-code-sheet.png)
![Mobile — Option Chain Paused Strike Drawer](../design/paper/screens/15-mobile-and-tablet/15-3-mobile-option-chain-paused-strike-drawer.png)
![Mobile — Emergency Stop & 13-View Menu](../design/paper/screens/15-mobile-and-tablet/15-4-mobile-emergency-stop-13-view-menu.png)
![Tablet — Home Side-by-Side Collapsible Rail](../design/paper/screens/15-mobile-and-tablet/15-5-tablet-home-side-by-side-collapsible-rail.png)

---

## 11. Traversal

- **Design Book:** [Bundled Paper UI Design Book](../design/paper/README.md)
- **Previous:** [C21 — Indian ITR Tax & Accounting](C21_indian_itr_tax_accounting.md) | **Next:** [ADR & RFC Master Index](../ADR_RFC_INDEX.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Connected Backend Specs:** [C01 Brokers](C01_broker_gateway_market_data.md) | [C02 OMS](C02_oms_l5_simulator.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C04 Strategy](C04_automated_strategy_discovery.md) | [C05 ML](C05_strategy_ml_runtime_management.md) | [C06 Regime](C06_market_regime_engine.md) | [C07 Position](C07_position_management.md) | [C08 Ledger](C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C10 Rules](C10_bitemporal_market_rules_ledger.md) | [C11 Jobs](C11_resumable_job_workflow_engine.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C13 Lakehouse](C13_medallion_data_pipeline.md) | [C14 Registry](C14_permutation_search_registry.md) | [C15 Compute](C15_apple_silicon_compute_engine.md) | [C16 Policy](C16_user_constraints_policy_engine.md) | [C17 AutoFactory](C17_autonomous_alpha_loop.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](C19_failsafe_kill_switch.md) | [C20 Chaos](C20_chaos_verification_harness.md) | [C21 Tax](C21_indian_itr_tax_accounting.md) | [C22 Screener](C22_autonomous_instrument_screener.md) | `C23` Data Analytics (`crates/tf-analytics`)

---

## Paper UI Permutation Design Captures

### 01.5 · Home — Paper Mode (Virtual Money Simulation)

![01.5 · Home — Paper Mode (Virtual Money Simulation)](../design/paper/screens/01-home/01-5-home-paper-mode-simulation.png)

### 01.6 · Home — Pre-Market Risk Ready & CAS Lockout (08:45–09:19 / 15:30–15:45)

![01.6 · Home — Pre-Market Risk Ready & CAS Lockout (08:45–09:19 / 15:30–15:45)](../design/paper/screens/01-home/01-6-home-premarket-risk-and-cas-lockout.png)

### 01.7 · Home — Live Top-20 Conviction Allocation Matrix (3 Brokers)

![01.7 · Home — Live Top-20 Conviction Allocation Matrix (3 Brokers)](../design/paper/screens/01-home/01-7-home-live-top20-conviction-matrix.png)

### 15.6 · Mobile — Trade Journal (Periods, Grouping & Timing Scorecard)

![15.6 · Mobile — Trade Journal (Periods, Grouping & Timing Scorecard)](../design/paper/screens/15-mobile-and-tablet/15-6-mobile-trade-journal-periods-timing.png)

### 15.7 · Mobile — Pre-Market Risk, Contiguous Windows & Data Readiness

![15.7 · Mobile — Pre-Market Risk, Contiguous Windows & Data Readiness](../design/paper/screens/15-mobile-and-tablet/15-7-mobile-premarket-risk-windows-readiness.png)

### 15.8 · Tablet — Trade Journal & Live Top-20 Conviction Split View

![15.8 · Tablet — Trade Journal & Live Top-20 Conviction Split View](../design/paper/screens/15-mobile-and-tablet/15-8-tablet-journal-top20-split-view.png)

## Hierarchical 17-View Control Plane Expansion (`00`–`19`, 187 Screens)

The operator command center spans 20 hierarchically ordered pages (`00 · Design System & Components` through `19 · Mobile & Tablet App Shell`) delivering all 17 operator views — adding `01 · Login, Auth & Security` (`g k`), `15 · Broker Hub` (`g b`), `16 · Secret Vault` (`g v`), `17 · Logs & Monitor` (`g l`), and `14.10 · Local AI Engine` — with Okabe-Ito colorblind tokens (`00.5`), Step-Up 6-Digit Phone Code confirmation (`18.5`), and full `390px` Mobile / `768px` Tablet responsive drawers (`19.9`–`19.10`). See [CP_04 187-Screen Paper-to-Backend Parity Matrix](subspecs/CP_04_186_screen_paper_to_backend_parity_matrix.md).
