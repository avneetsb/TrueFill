# ADR-0094: Separate Coverage Thresholds & Provenance Rules Across Backtest, ML Training, Paper & Live Stages

- **Original ID:** `ADR-C23-03`
- **Status:** Proposed
- **Component:** [C23 Analytics](../spec/components/C23_data_analytics_and_readiness.md)
- **Owning Spec Section:** [`ADR-C23-03` — Separate Coverage Thresholds & Provenance Rules Across Backtest, ML Training, Paper & Live Stages](../spec/components/C23_data_analytics_and_readiness.md#adr-c23-03--separate-coverage-thresholds--provenance-rules-across-backtest-ml-training-paper--live-stages)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Applying live-trading strictness (`>= 99%` prior-day real, `0` P0 gaps, all 3 brokers live) to exploratory backtesting blocks legitimate research; applying relaxed backtest rules (`85%` real provenance) to ML training or live trading invites overfitting and outages.
- **Decision:** Enforce **4 distinct stage-specific boolean equations** (`BACKTESTING`, `MODEL_TRAINING`, `PAPER_TRADING`, `LIVE_TRADING`) with independent thresholds for coverage, `LIVE_REAL + HIST_REAL` provenance share, history depth, regime count, `Float16` saturation, RL skipped fraction, and live broker health.
- **Alternatives Considered:** (1) One global "data healthy" boolean (rejected: either too lax for live capital or too strict for research).
- **Consequences:** Precise, explainable stage verdicts consumed fail-closed by C04, C05, C17, C18, and C19.
