# RFC-0054: Sector-Concentration Cap & Factor-Neutral Stock F&O Diversification

- **Original ID:** `RFC-C22-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C22 Screener](../spec/components/C22_autonomous_instrument_screener.md)
- **Owning Spec Section:** [`RFC-C22-02` — Sector-Concentration Cap & Factor-Neutral Stock F&O Diversification](../spec/components/C22_autonomous_instrument_screener.md#rfc-c22-02--sector-concentration-cap--factor-neutral-stock-fo-diversification)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** In banking or IT rallies, pure liquidity + vol scoring can pack `10+` of the `16` NSE Stock F&O Tier-A slots with correlated private banks, reducing portfolio diversification for [C06](../spec/components/C06_market_regime_engine.md).
- **Proposal:** Add an optional soft sector cap (`max_stocks_per_sector = 3`) using the already-populated `screener_scores.sector_code` column once 90 days of live multi-stock attribution data exists.
- **Target:** v1 Phase 4 (optional config flag, default off).
