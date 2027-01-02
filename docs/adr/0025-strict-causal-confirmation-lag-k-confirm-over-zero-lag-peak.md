# ADR-0025: Strict Causal Confirmation Lag (`k_confirm`) Over Zero-Lag Peak Labeling

- **Original ID:** `ADR-C04-03`
- **Status:** Proposed
- **Component:** [C04 Strategy](../spec/components/C04_automated_strategy_discovery.md)
- **Owning Spec Section:** [`ADR-C04-03` — Strict Causal Confirmation Lag (`k_confirm`) Over Zero-Lag Peak Labeling](../spec/components/C04_automated_strategy_discovery.md#adr-c04-03--strict-causal-confirmation-lag-k_confirm-over-zero-lag-peak-labeling)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Classic ZigZag and chart-pattern libraries back-date swing highs/lows to the exact peak bar, silently leaking `k_confirm` future bars into backtests.
- **Decision:** Every swing pivot, RANSAC trendline, BOS/CHoCH, and double top/bottom emits *strictly* at confirmation bar `t = p + k_confirm`, never retroactively mutating history.
- **Alternatives Considered:** Post-hoc pivot labeling with manual offset rules in strategy code (rejected: fragile and prone to accidental leakage).
- **Consequences:** Signals fire `k_confirm` bars later than idealized hindsight charts, but backtest and live entries match `100%` identically.
