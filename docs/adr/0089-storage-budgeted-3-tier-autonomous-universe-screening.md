# ADR-0089: Storage-Budgeted 3-Tier Autonomous Universe Screening

- **Original ID:** `ADR-C22-01`
- **Status:** Proposed
- **Component:** [C22 Screener](../spec/components/C22_autonomous_instrument_screener.md)
- **Owning Spec Section:** [`ADR-C22-01` — Honest Top-20 Intraday Universe Screening (`ADR-C13-07`: `~15.0 GB/yr` Live / `~29.0 GB` 5-Yr / `<= 45 GB` Cap)](../spec/components/C22_autonomous_instrument_screener.md#adr-c22-01--honest-top-20-intraday-universe-screening-adr-c13-07-150-gbyr-live--290-gb-5-yr---45-gb-cap)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Full-market L5 tick capture for `2,000+` NSE/BSE/MCX symbols overwhelms `256 GB` / `512 GB` SSDs and wastes compute on illiquid, wide-spread, or surveillance-restricted symbols.
- **Decision:** Allocate symbols into Top-20 active intraday `MIS` candidates per broker (`<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX Non-Agri, permanent exclusion of `PCA`/`T2T`/`ASM`/`GSM` & MCX agri, 2021–2026 bitemporal F&O additions/removals & Aug 30, 2024 SEBI eligibility `MQSOS ₹75L`, `MWPL ₹1,500Cr`, `ADDV ₹35Cr`), `TIER_B_1S_L1`: `30` runner-ups, and `TIER_C_1M_BARS`: `<= 650`. Budget **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)** with on-the-fly Black-76 L5 synthesis for 2021–2024 cold archive *(prior `12` Tier-A / `~14 GB/yr` / `~20 GB/yr` / `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` superseded)*.
- **Alternatives Considered:** (1) Record full NSE/MCX L5 universe (rejected: overflows `256 GB` SSD in `< 6 weeks`). (2) Hardcode static list of 10 tickers forever (rejected: misses rotating liquid stock F&O and commodity regimes).
- **Consequences:** `~29.0 GB` 5-yr bootstrap (`~15.0 GB/yr` live + `~14.0 GB` cold `2021–2024` on-the-fly Black-76 L5 synthesis) stays inside the **`<= 45 GB` ceiling on a `256 GB` SSD** (`>= 211 GB` free headroom), with `0 GB` permanent Gold features and zero quality loss on the active Top-20 universe.
