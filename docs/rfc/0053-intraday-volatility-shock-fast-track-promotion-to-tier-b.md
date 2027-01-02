# RFC-0053: Intraday Volatility-Shock Fast-Track Promotion to Tier-B Watchlist

- **Original ID:** `RFC-C22-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C22 Screener](../spec/components/C22_autonomous_instrument_screener.md)
- **Owning Spec Section:** [`RFC-C22-01` — Intraday Volatility-Shock Fast-Track Promotion to Tier-B Watchlist](../spec/components/C22_autonomous_instrument_screener.md#rfc-c22-01--intraday-volatility-shock-fast-track-promotion-to-tier-b-watchlist)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** Sudden mid-session news catalysts (earnings shock, RBI surprise, crude geopolitics) can turn a Tier-C symbol explosively liquid before the `16:45 IST` EOD screener runs.
- **Proposal:** Allow `market-ingestor` to emit a rate-limited promotion request (max `3` symbols/day, non-ASM/MWPL-clean only, spare storage headroom required) into `TIER_B_1S_L1` (`1s` L1, `+~1.5 MB/day`), tagging `promoted_via = 'INTRADAY_VOL_SHOCK'`.
- **Target:** v1 Phase 4 (optional config flag, default off).
