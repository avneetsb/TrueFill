//! Five-Kernel CPU <-> Metal Parity Integration Suite (`tf-p3-f2-t4`, Exit Gate `G3-3`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use tf_compute::{
    ActiveComputeBackend, MAX_AMX_COV_ABS_ERR, MAX_BLACK76_REL_ERR, MAX_INDICATOR_REL_ERR,
    MAX_INFER_ABS_ERR, MIN_BOOTSTRAP_KS_PVALUE, MetalBackend, run_five_kernel_parity_self_test,
};

#[test]
fn five_kernel_cpu_metal_parity_passes_all_tolerances_with_zero_unaligned_copies() {
    let metal = MetalBackend::new();
    let chip_id = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    let report = run_five_kernel_parity_self_test("parity-suite", &chip_id, &metal);

    assert!(report.passed, "parity report failed: {report:?}");
    assert!(report.black76_max_rel_err <= MAX_BLACK76_REL_ERR);
    assert!(report.indicator_max_rel_err <= MAX_INDICATOR_REL_ERR);
    assert!(report.bootstrap_ks_pvalue > MIN_BOOTSTRAP_KS_PVALUE);
    assert!(report.bootstrap_bit_identical);
    assert!(report.amx_cov_max_abs_err <= MAX_AMX_COV_ABS_ERR);
    assert!(report.infer_max_abs_err <= MAX_INFER_ABS_ERR);
    assert_eq!(report.unaligned_copy_total, 0);
    assert!(report.p1_alert_code.is_none());

    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    assert_eq!(report.backend_active, ActiveComputeBackend::CpuSimd);

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    assert_eq!(report.backend_active, ActiveComputeBackend::Metal);
}

#[test]
fn degraded_cpu_backend_also_passes_five_kernel_self_test_cleanly() {
    let metal = MetalBackend::new();
    metal.degrade_to_cpu();
    let report = run_five_kernel_parity_self_test("linux-ci-sim", "linux-x86_64", &metal);
    assert!(report.passed);
    assert_eq!(report.backend_active, ActiveComputeBackend::CpuSimd);
    assert_eq!(report.unaligned_copy_total, 0);
}
