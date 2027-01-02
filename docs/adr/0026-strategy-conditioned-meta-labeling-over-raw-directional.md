# ADR-0026: Strategy-Conditioned Meta-Labeling Over Raw Directional Price Prediction

- **Original ID:** `ADR-C05-01`
- **Status:** Proposed
- **Component:** [C05 ML](../spec/components/C05_strategy_ml_runtime_management.md)
- **Owning Spec Section:** [`ADR-C05-01` — Strategy-Conditioned Meta-Labeling Over Raw Directional Price Prediction](../spec/components/C05_strategy_ml_runtime_management.md#adr-c05-01--strategy-conditioned-meta-labeling-over-raw-directional-price-prediction)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** End-to-end neural models trained to predict raw tick direction consistently overfit noisy Indian market microstructure and offer no clean safety fallback.
- **Decision:** Restrict C05 v1 exclusively to strategy-conditioned models (Meta-Labeling, Quantile MAE/MFE, Entry Timing, Survival/Hazard + CQL Offline RL) layered on top of explainable C04 base strategies.
- **Alternatives Considered:** Standalone Transformer/LSTM directional predictors (rejected: high variance, poor explainability, zero structural fallback).
- **Consequences:** Dramatically higher signal-to-noise ratio, built-in fallback to base C04 rules, and clear attribution between base strategy edge and ML lift.
