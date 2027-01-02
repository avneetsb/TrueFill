#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f2-t5`: Verify ML Runtime Stage 5 OOS Sharpe ablation lift gate (`>= +0.10` Sharpe,
//! `enhanced_max_dd_bps <= raw_max_dd_bps`, `>= 50%` trade count, `ABLATION_REJECTED_BLOAT`).

use tf_ml::drift::{
    AblationInput, STATUS_ABLATION_PASSED, STATUS_ABLATION_REJECTED_BLOAT, evaluate_ablation_gate,
};

#[test]
fn oos_sharpe_ablation_gate_accepts_signal_and_rejects_bloat() {
    // 1. Positive planted high-signal fixture -> keeps ML overlay
    let pass = evaluate_ablation_gate(AblationInput {
        raw_oos_sharpe: 1.42,
        enhanced_oos_sharpe: 1.68,
        raw_max_dd_bps: 720,
        enhanced_max_dd_bps: 610,
        raw_trade_count: 120,
        enhanced_trade_count: 84,
        min_sharpe_lift: 0.10,
    });
    assert!(pass.keep_ml_overlay);
    assert_eq!(pass.status_tag, STATUS_ABLATION_PASSED);
    assert!(pass.reasons.is_empty());

    // 2. Negative fixture A: +0.09 Sharpe lift (< +0.10) -> ABLATION_REJECTED_BLOAT
    let low_lift = evaluate_ablation_gate(AblationInput {
        raw_oos_sharpe: 1.50,
        enhanced_oos_sharpe: 1.59,
        raw_max_dd_bps: 700,
        enhanced_max_dd_bps: 650,
        raw_trade_count: 100,
        enhanced_trade_count: 80,
        min_sharpe_lift: 0.10,
    });
    assert!(!low_lift.keep_ml_overlay);
    assert_eq!(low_lift.status_tag, STATUS_ABLATION_REJECTED_BLOAT);

    // 3. Negative fixture B: higher max drawdown (> raw_max_dd_bps) -> ABLATION_REJECTED_BLOAT
    let worse_dd = evaluate_ablation_gate(AblationInput {
        raw_oos_sharpe: 1.50,
        enhanced_oos_sharpe: 1.85,
        raw_max_dd_bps: 600,
        enhanced_max_dd_bps: 640,
        raw_trade_count: 100,
        enhanced_trade_count: 75,
        min_sharpe_lift: 0.10,
    });
    assert!(!worse_dd.keep_ml_overlay);
    assert_eq!(worse_dd.status_tag, STATUS_ABLATION_REJECTED_BLOAT);

    // 4. Negative fixture C: < 50% trade count -> ABLATION_REJECTED_BLOAT
    let starved = evaluate_ablation_gate(AblationInput {
        raw_oos_sharpe: 1.50,
        enhanced_oos_sharpe: 1.90,
        raw_max_dd_bps: 600,
        enhanced_max_dd_bps: 500,
        raw_trade_count: 100,
        enhanced_trade_count: 49,
        min_sharpe_lift: 0.10,
    });
    assert!(!starved.keep_ml_overlay);
    assert_eq!(starved.status_tag, STATUS_ABLATION_REJECTED_BLOAT);
}
