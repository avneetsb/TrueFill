//! Sequential 6-stage Anti-Overfitting Gauntlet (`tf-p3-f4-t5`, `SUB-C04 §4`).

/// Stage 2: Combinatorial Purged Cross-Validation (`N = 6, k = 2`, `15` paths + `1%` embargo).
pub mod cpcv;
/// Stage 4: Exact Bailey–López de Prado DSR(`global_n`) & CSCV logit PBO.
pub mod dsr_pbo;
/// Stage 5a: `±10%/±20%` + `20` Latin-hypercube parameter plateau stability.
pub mod plateau;
/// Fail-fast 6-stage gauntlet runner emitting `GauntletReport` & `FailReason`.
pub mod runner;
/// Stage 5b `2×` cost/latency stress & Stage 6 Real-Only / Black-76 shocks / single-shot holdout.
pub mod stress;
/// Stage 3: Walk-Forward Optimization (`WFE >= 0.50`).
pub mod wfo;
