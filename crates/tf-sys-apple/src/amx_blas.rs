//! Safe bounds-checked Apple Accelerate AMX BLAS (`cblas_dsyrk`, `cblas_dgemm`) wrapper with
//! exact pure-Rust `faer` fallback on Linux CI (`tf-p3-f1-t3`, `EC-C15-14`).

use faer::Mat;

use crate::AppleSysError;

/// Minimum clamped diagonal variance guaranteeing strictly positive-definite covariance matrices
/// for downstream Cholesky/HMM solvers (`EC-C15-14`).
pub const MIN_DIAGONAL_VARIANCE: f64 = 1e-12;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[allow(dead_code)]
mod accelerate_ffi {
    use core::ffi::c_int;

    pub const CBLAS_ROW_MAJOR: c_int = 101;
    pub const CBLAS_NO_TRANS: c_int = 111;
    pub const CBLAS_TRANS: c_int = 112;
    pub const CBLAS_UPPER: c_int = 121;

    // Linked via `accelerate-src = "0.3.2"` (`-framework Accelerate`).
    unsafe extern "C" {
        pub fn cblas_dsyrk(
            order: c_int,
            uplo: c_int,
            trans: c_int,
            n: c_int,
            k: c_int,
            alpha: f64,
            a: *const f64,
            lda: c_int,
            beta: f64,
            c: *mut f64,
            ldc: c_int,
        );

        pub fn cblas_dgemm(
            order: c_int,
            transa: c_int,
            transb: c_int,
            m: c_int,
            n: c_int,
            k: c_int,
            alpha: f64,
            a: *const f64,
            lda: c_int,
            b: *const f64,
            ldb: c_int,
            beta: f64,
            c: *mut f64,
            ldc: c_int,
        );
    }
}

/// Safe facade for Apple Silicon AMX BLAS (`Accelerate.framework`) and `faer` CPU parity.
pub struct AmxBlas;

impl AmxBlas {
    /// Returns `true` when compiled for Apple Silicon macOS with Accelerate AMX available.
    #[must_use]
    pub const fn is_available() -> bool {
        cfg!(all(target_os = "macos", target_arch = "aarch64"))
    }

    /// Compute the exact `f64` symmetric sample covariance matrix `cols × cols` of a row-major
    /// `rows × cols` matrix `x`, mirroring upper -> lower triangle and clamping diagonal variance
    /// to `>= MIN_DIAGONAL_VARIANCE` (`1e-12`).
    pub fn dsyrk_cov(
        rows: usize,
        cols: usize,
        x: &[f64],
        out: &mut [f64],
    ) -> Result<(), AppleSysError> {
        if rows == 0 || cols == 0 {
            return Err(AppleSysError::InvalidMatrixDims { rows, cols });
        }
        let expected_x = rows.checked_mul(cols).ok_or(AppleSysError::SizeOverflow)?;
        let expected_out = cols.checked_mul(cols).ok_or(AppleSysError::SizeOverflow)?;
        if x.len() != expected_x || out.len() != expected_out {
            return Err(AppleSysError::LengthMismatch {
                in_len: x.len(),
                out_len: out.len(),
            });
        }

        // Center each column in f64 before computing X_c^T X_c / (rows - 1).
        let mut means = vec![0.0_f64; cols];
        for r in 0..rows {
            let row = &x[r * cols..(r + 1) * cols];
            for (m, &val) in means.iter_mut().zip(row.iter()) {
                *m += val;
            }
        }
        let inv_rows = 1.0 / (rows as f64);
        for m in &mut means {
            *m *= inv_rows;
        }
        let mut centered = vec![0.0_f64; expected_x];
        for r in 0..rows {
            let src = &x[r * cols..(r + 1) * cols];
            let dst = &mut centered[r * cols..(r + 1) * cols];
            for ((d, &s), &m) in dst.iter_mut().zip(src.iter()).zip(means.iter()) {
                *d = s - m;
            }
        }

        out.fill(0.0);
        let alpha = if rows > 1 {
            1.0 / ((rows - 1) as f64)
        } else {
            0.0
        };

        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            let n_i = core::ffi::c_int::try_from(cols).map_err(|_| AppleSysError::BatchTooLarge)?;
            let k_i = core::ffi::c_int::try_from(rows).map_err(|_| AppleSysError::BatchTooLarge)?;
            // SAFETY: `centered` has `rows * cols` elements (`lda = cols`) and `out` has `cols * cols`
            // elements (`ldc = cols`), verified above against checked multiplication.
            unsafe {
                accelerate_ffi::cblas_dsyrk(
                    accelerate_ffi::CBLAS_ROW_MAJOR,
                    accelerate_ffi::CBLAS_UPPER,
                    accelerate_ffi::CBLAS_TRANS,
                    n_i,
                    k_i,
                    alpha,
                    centered.as_ptr(),
                    n_i,
                    0.0,
                    out.as_mut_ptr(),
                    n_i,
                );
            }
        }

        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        {
            dsyrk_cov_faer(rows, cols, &centered, alpha, out);
        }

        // Mirror upper triangle to lower triangle and enforce EC-C15-14 positive-definite diagonal clamp.
        for i in 0..cols {
            let diag_idx = i * cols + i;
            if !out[diag_idx].is_finite() || out[diag_idx] < MIN_DIAGONAL_VARIANCE {
                out[diag_idx] = MIN_DIAGONAL_VARIANCE;
            }
            for j in (i + 1)..cols {
                let v = out[i * cols + j];
                out[j * cols + i] = v;
            }
        }
        Ok(())
    }

    /// Compute row-major `f64` matrix product `C = A (m×k) * B (k×n)` using Accelerate AMX on
    /// Apple Silicon and `faer` on Linux CI.
    pub fn dgemm(
        m: usize,
        n: usize,
        k: usize,
        a: &[f64],
        b: &[f64],
        c: &mut [f64],
    ) -> Result<(), AppleSysError> {
        if m == 0 || n == 0 || k == 0 {
            return Err(AppleSysError::InvalidMatrixDims { rows: m, cols: n });
        }
        let exp_a = m.checked_mul(k).ok_or(AppleSysError::SizeOverflow)?;
        let exp_b = k.checked_mul(n).ok_or(AppleSysError::SizeOverflow)?;
        let exp_c = m.checked_mul(n).ok_or(AppleSysError::SizeOverflow)?;
        if a.len() != exp_a || b.len() != exp_b || c.len() != exp_c {
            return Err(AppleSysError::LengthMismatch {
                in_len: a.len(),
                out_len: c.len(),
            });
        }

        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            let m_i = core::ffi::c_int::try_from(m).map_err(|_| AppleSysError::BatchTooLarge)?;
            let n_i = core::ffi::c_int::try_from(n).map_err(|_| AppleSysError::BatchTooLarge)?;
            let k_i = core::ffi::c_int::try_from(k).map_err(|_| AppleSysError::BatchTooLarge)?;
            // SAFETY: Slice lengths verified against exact `m*k`, `k*n`, and `m*n` row-major bounds.
            unsafe {
                accelerate_ffi::cblas_dgemm(
                    accelerate_ffi::CBLAS_ROW_MAJOR,
                    accelerate_ffi::CBLAS_NO_TRANS,
                    accelerate_ffi::CBLAS_NO_TRANS,
                    m_i,
                    n_i,
                    k_i,
                    1.0,
                    a.as_ptr(),
                    k_i,
                    b.as_ptr(),
                    n_i,
                    0.0,
                    c.as_mut_ptr(),
                    n_i,
                );
            }
            Ok(())
        }

        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        {
            dgemm_faer(m, n, k, a, b, c);
            Ok(())
        }
    }
}

/// Pure-Rust `faer` reference sample covariance (`X_c^T * X_c * alpha`) used on Linux CI and parity tests.
#[allow(dead_code)]
pub(crate) fn dsyrk_cov_faer(
    rows: usize,
    cols: usize,
    centered: &[f64],
    alpha: f64,
    out: &mut [f64],
) {
    let mat = Mat::<f64>::from_fn(rows, cols, |r, c| centered[r * cols + c]);
    let prod = mat.transpose() * &mat;
    for i in 0..cols {
        for j in i..cols {
            out[i * cols + j] = prod[(i, j)] * alpha;
        }
    }
}

/// Pure-Rust `faer` reference `dgemm` (`A * B`).
#[allow(dead_code)]
pub(crate) fn dgemm_faer(m: usize, n: usize, k: usize, a: &[f64], b: &[f64], c: &mut [f64]) {
    let ma = Mat::<f64>::from_fn(m, k, |r, col| a[r * k + col]);
    let mb = Mat::<f64>::from_fn(k, n, |r, col| b[r * n + col]);
    let prod = &ma * &mb;
    for r in 0..m {
        for col in 0..n {
            c[r * n + col] = prod[(r, col)];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amx_blas_dsyrk_cov_and_dgemm_match_faer_within_1e12_and_clamp_diagonal() {
        let rows = 64_usize;
        let cols = 16_usize;
        let mut x = vec![0.0_f64; rows * cols];
        for r in 0..rows {
            for c in 0..cols {
                // Leave column 0 constant to test EC-C15-14 >= 1e-12 diagonal clamp!
                x[r * cols + c] = if c == 0 {
                    42.0
                } else {
                    (((r * 17 + c * 31) % 97) as f64 - 48.0) * 0.01
                };
            }
        }

        let mut cov = vec![0.0_f64; cols * cols];
        AmxBlas::dsyrk_cov(rows, cols, &x, &mut cov).expect("dsyrk_cov");

        // Compute independent pure-Rust reference covariance directly.
        let mut means = vec![0.0_f64; cols];
        for r in 0..rows {
            for c in 0..cols {
                means[c] += x[r * cols + c] / (rows as f64);
            }
        }
        let mut centered = vec![0.0_f64; rows * cols];
        for r in 0..rows {
            for c in 0..cols {
                centered[r * cols + c] = x[r * cols + c] - means[c];
            }
        }
        let mut ref_cov = vec![0.0_f64; cols * cols];
        dsyrk_cov_faer(
            rows,
            cols,
            &centered,
            1.0 / ((rows - 1) as f64),
            &mut ref_cov,
        );
        for i in 0..cols {
            ref_cov[i * cols + i] = ref_cov[i * cols + i].max(MIN_DIAGONAL_VARIANCE);
            for j in (i + 1)..cols {
                ref_cov[j * cols + i] = ref_cov[i * cols + j];
            }
        }

        assert!(cov[0] >= MIN_DIAGONAL_VARIANCE);
        let mut max_abs_err = 0.0_f64;
        for (a, b) in cov.iter().zip(ref_cov.iter()) {
            max_abs_err = max_abs_err.max((a - b).abs());
        }
        assert!(
            max_abs_err <= 1e-12,
            "AMX vs faer cov max_abs_err {max_abs_err:.3e} > 1e-12"
        );

        // Verify dgemm parity too.
        let a = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]; // 2x3
        let b = vec![7.0, 8.0, 9.0, 10.0, 11.0, 12.0]; // 3x2
        let mut c = vec![0.0_f64; 4];
        AmxBlas::dgemm(2, 2, 3, &a, &b, &mut c).expect("dgemm");
        assert!((c[0] - 58.0).abs() <= 1e-12);
        assert!((c[1] - 64.0).abs() <= 1e-12);
        assert!((c[2] - 139.0).abs() <= 1e-12);
        assert!((c[3] - 154.0).abs() <= 1e-12);
    }
}
