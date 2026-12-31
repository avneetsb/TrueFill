//! `make parity` / `tf-p4-f9-t1`: Five-kernel CPU <-> Apple Metal parity verification.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use tf_compute::{
    MAX_AMX_COV_ABS_ERR, MAX_BLACK76_REL_ERR, MAX_INDICATOR_REL_ERR, MAX_INFER_ABS_ERR,
    MIN_BOOTSTRAP_KS_PVALUE, MetalBackend, run_five_kernel_parity_self_test,
};

#[test]
fn metal_cpu_parity_release_gate() {
    let metal = MetalBackend::new();
    let chip_id = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    let report = run_five_kernel_parity_self_test("release-gate-parity", &chip_id, &metal);

    assert!(report.passed, "metal_cpu_parity failed: {report:?}");
    assert!(report.black76_max_rel_err <= MAX_BLACK76_REL_ERR);
    assert!(report.indicator_max_rel_err <= MAX_INDICATOR_REL_ERR);
    assert!(report.bootstrap_ks_pvalue > MIN_BOOTSTRAP_KS_PVALUE);
    assert!(report.bootstrap_bit_identical);
    assert!(report.amx_cov_max_abs_err <= MAX_AMX_COV_ABS_ERR);
    assert!(report.infer_max_abs_err <= MAX_INFER_ABS_ERR);
    assert_eq!(report.unaligned_copy_total, 0);
}
