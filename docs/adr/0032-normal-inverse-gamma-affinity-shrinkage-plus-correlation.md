# ADR-0032: Normal-Inverse-Gamma Affinity Shrinkage + Correlation-Capped Vol Targeting

- **Original ID:** `ADR-C06-03`
- **Status:** Proposed
- **Component:** [C06 Regime](../spec/components/C06_market_regime_engine.md)
- **Owning Spec Section:** [`ADR-C06-03` — Normal-Inverse-Gamma Affinity Shrinkage + Correlation-Capped Vol Targeting](../spec/components/C06_market_regime_engine.md#adr-c06-03--normal-inverse-gamma-affinity-shrinkage--correlation-capped-vol-targeting)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Naive Markowitz optimization over small-sample strategy cells over-allocates to noisy lucky backtests and stacks correlated directional bets.
- **Decision:** Shrink every `(Strategy x ML x Regime)` cell toward a `0.0` prior via Normal-Inverse-Gamma LCB scoring, cap correlated clusters (`Corr > max_portfolio_corr = 0.65` -> `<= 0.35` weight) using C15 `matmul_cov_amx` (`cblas_dsyrk`), and cap portfolio vol at `12%` annualized (`k_vol <= 1.0`).
- **Alternatives Considered:** Unconstrained Markowitz MVO or equal-weight top-N selection (rejected: unstable weights and hidden correlation concentration).
- **Consequences:** Robust out-of-sample portfolio Sharpe and controlled drawdown under regime shifts.
