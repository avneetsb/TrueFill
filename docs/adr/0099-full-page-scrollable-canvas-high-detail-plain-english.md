# ADR-0099: Full-Page Scrollable Canvas, High-Detail Plain-English Progressive Disclosure & 64-Artboard Exhaustive Coverage

- **Original ID:** `ADR-UI-05`
- **Status:** Proposed
- **Component:** [UI Cockpit](../spec/components/UI_operator_command_center.md)
- **Owning Spec Section:** [ADR-UI-05: Full-Page Scrollable Canvas, High-Detail Plain-English Progressive Disclosure & 64-Artboard Exhaustive Coverage](../spec/components/UI_operator_command_center.md#adr-ui-05-full-page-scrollable-canvas-high-detail-plain-english-progressive-disclosure--64-artboard-exhaustive-coverage)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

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
