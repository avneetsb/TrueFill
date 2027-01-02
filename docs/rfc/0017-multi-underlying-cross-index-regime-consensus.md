# RFC-0017: Multi-Underlying Cross-Index Regime Consensus

- **Original ID:** `RFC-C06-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C06 Regime](../spec/components/C06_market_regime_engine.md)
- **Owning Spec Section:** [`RFC-C06-02` — Multi-Underlying Cross-Index Regime Consensus](../spec/components/C06_market_regime_engine.md#rfc-c06-02--multi-underlying-cross-index-regime-consensus)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Combine independent `NIFTY`, `BANKNIFTY`, and `SENSEX` intraday `RegimeVector` estimates via liquidity-weighted consensus (`0.50 * NIFTY + 0.35 * BANKNIFTY + 0.15 * SENSEX`) so a single-index constituent spike (for example, one bank earnings gap) does not falsely trigger portfolio-wide `CRASH_PANIC` for equity or MCX strategies.
