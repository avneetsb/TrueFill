# RFC-0014: Conformal Prediction Intervals for Quantile MAE/MFE Stops

- **Original ID:** `RFC-C05-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C05 ML](../spec/components/C05_strategy_ml_runtime_management.md)
- **Owning Spec Section:** [`RFC-C05-02` — Conformal Prediction Intervals for Quantile MAE/MFE Stops](../spec/components/C05_strategy_ml_runtime_management.md#rfc-c05-02--conformal-prediction-intervals-for-quantile-maemfe-stops)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Wrap Quantile MAE/MFE regressors with split-conformal calibration residuals computed on the most recent purged validation fold (`q_cal = quantile(|y_i - y_hat_i|, 1 - alpha)`), providing finite-sample coverage guarantees for dynamic stop placement when volatility shifts abruptly.
