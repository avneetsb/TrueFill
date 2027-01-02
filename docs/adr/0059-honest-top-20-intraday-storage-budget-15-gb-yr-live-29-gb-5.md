# ADR-0059: Honest Top-20 Intraday Storage Budget (`~15 GB/yr` live / `~29 GB` 5-yr bootstrap / `<= 45 GB` cap)

- **Original ID:** `ADR-C13-07`
- **Status:** Accepted
- **Component:** [C13 Lakehouse](../spec/components/C13_medallion_data_pipeline.md) · [SUB-C10-HIST](../spec/subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md)
- **Owning Spec Section:** [`ADR-C13-07` — Honest Top-20 Intraday Storage Budget (`~15 GB/yr` Live / `~29 GB` 5-Yr Bootstrap / `<= 45 GB` Cap on `256 GB` SSD)](../spec/components/C13_medallion_data_pipeline.md#adr-c13-07--honest-top-20-intraday-storage-budget-15-gbyr-live--29-gb-5-yr-bootstrap---45-gb-cap-on-256-gb-ssd)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Replacing the historical single-symbol-per-broker / `12 Tier-A` model with **Top-20 conviction intraday MIS per broker (`<= 52` active symbols)** plus a full 5-year historical backtest bootstrap (`2021–2024` cold + `2025+` live) requires an honest, bottom-up storage budget anchored to a single `256 GB` NVMe SSD with zero CAS/overnight tick bloat and zero vendor lock-in.
- **Decision:** Lock the canonical C13 storage budget to:
  1. **Live Intraday Capture (`~15.0 GB/yr` = `~42–60 MB/trading day`, zero CAS/overnight ticks stored):**
     - `20` Zerodha EQ MIS underlyings: **`~3.2 GB/yr`**
     - `4` Dhan Index Option Chains (`ATM ± 6` full L5 permanent, outer wings `>90d` aged to `1m CompactL1Summary`): **`~7.0 GB/yr`**
     - `16` Dhan Stock F&O underlyings: **`~2.4 GB/yr`**
     - `12` Fyers MCX COM underlyings: **`~2.4 GB/yr`**
  2. **`2021–2024` Cold Bootstrap (`~14.0 GB`):** 1m OHLCV + Bhavcopy + EOD OI at `~3.5 GB/yr × 4 = ~14.0 GB` with **on-the-fly Black-76 L5 synthesis = `0 GB` pre-expanded synthetic ticks on disk**.
  3. **Fixed & Metadata Footprints:** **`< 25 MB`** permanent 5-yr C10 rules corpus; **`< 120 MB/yr`** permanent PG 17 metadata (`C21` tax + rollups; terminal telemetry offloaded after `90d`); **virtualized Gold rolling features = `0 GB` permanent**.
  4. **Combined Bootstrap & Hard Ceiling:** `~15.0 GB/yr` live + `~14.0 GB` 2021–2024 cold = **`~29 GB` 5-year bootstrap**, strictly bounded by a **`<= 45 GB` local active cap on `256 GB` SSD** (preserving `>= 211 GB` free for OS, Docker, PostgreSQL WAL, and research scratch).
- **Alternatives Considered:** (1) Retaining `~14 GB/yr` estimate from the smaller `12 Tier-A` model — rejected (understates `<= 52` active Top-20 live capture); (2) Pre-materializing 2021–2024 synthetic L5 ticks — rejected (wastes hundreds of GB with zero added information over deterministic Black-76 + SVI reconstruction).
- **Quantified Consequences:** Exact honest `~15.0 GB/yr` live / `~29 GB` 5-yr bootstrap math, zero CAS/overnight tick pollution, `<= 45 GB` cap leaving ample headroom on `256 GB` SSD, and bit-exact replay parity.
- **Reversibility:** High — retention horizons and `active_disk_cap_gb` remain config-driven via `host_probe`.
