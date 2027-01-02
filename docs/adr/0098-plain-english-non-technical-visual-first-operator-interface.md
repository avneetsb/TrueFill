# ADR-0098: Plain-English Non-Technical Visual-First Operator Interface — Zero Internal Spec Identifiers & Bundled Paper Artifacts

- **Original ID:** `ADR-UI-04`
- **Status:** Proposed
- **Component:** [UI Cockpit](../spec/components/UI_operator_command_center.md)
- **Owning Spec Section:** [`ADR-UI-04` — Plain-English Non-Technical Visual-First Operator Interface — Zero Internal Spec Identifiers & Bundled Paper Artifacts](../spec/components/UI_operator_command_center.md#adr-ui-04--plain-english-non-technical-visual-first-operator-interface--zero-internal-spec-identifiers--bundled-paper-artifacts)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (Locked)
- **Context:** Exposing internal engineering identifiers (`C01..C23`, `RACE-*`, `ARCH-*`, `TFWL`, `BLAKE3`, `pgvector`, `HNSW`, `BOCPD`, `S_prb`, `CompactL5`, `Float16`, `m0021`, `m0022`, `Valkey`, `NATS`, or bare `MAE`/`MFE` without plain tooltips), multi-Mac LAN terminology, or retired brokers (`AngelOne`, `Upstox`) overwhelms a solo operator and invites misinterpretation under live market pressure.
- **Decision:**
  1. Every user-facing label, tab, header, tooltip, chart legend, alert message, and button uses **plain English only** — strictly **zero** internal spec codes or engineering jargon anywhere in rendered UI copy (enforced by CI lint `PRE-UI-07`).
  2. Rename all **13 views** to trader-friendly titles (`Home`, `Option Chain`, `Approvals & Alerts`, `Risk & Rules`, `Daily Tasks & Storage`, `Strategy Discovery`, `Trade Journal`, `AI & Market Mood`, `Live Promotions`, `Tax & ITR`, `Symbol Picker`, `This Machine & Backup`, `Data Analytics`).
  3. Display **3 segment-locked brokers ONLY** (`Zerodha · Stocks`, `Dhan · F&O`, `Fyers · Commodities`), feature the **Max 1 Active Symbol Per Broker + Live Capital & Conviction Scaling Card** on `Home`, render rich **SVG charts/donuts/gauges/waterfalls/heatmaps**, and show one **auto-detected single host** (Mac or unknown Cloud VM) with portable USB / optional Google Drive backup.
  4. Bundle the full visual design reference inside the repository at **[Bundled Paper UI Design Book](../design/paper/README.md)** (`design/paper/` ships PNGs, JSX, **`20` shared components**, **`93` semantic tokens**, and combined PDF directly inside the repo).
- **Consequences:** Immediate comprehension under stress, zero jargon drift, clean separation between operator UI copy and developer backend contracts, and self-contained offline design artifacts.
