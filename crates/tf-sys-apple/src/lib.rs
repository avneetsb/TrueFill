#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]
//! Quarantined Apple Silicon FFI leaf (`ARCH-02` & `ARCH-11`):
//! - `page_alloc`: `16 KiB` (`APPLE_SILICON_PAGE_SIZE`) aligned RAII Unified Memory buffer
//! - `metal`: zero-copy `objc2-metal` Black-76 pricing + 4 Greeks with Dekker-Knuth tail guard
//! - `amx_blas`: Accelerate AMX `cblas_dsyrk` / `cblas_dgemm` with `faer` Linux CI parity
//! - `qos`: `pthread_set_qos_class_self_np` P-core / E-core thread pinning
//! - `memory_pressure`: GCD `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE` + Linux cgroup/meminfo watcher
//!
//! Zero `pub unsafe fn` items cross this crate boundary; zero fixed-point monetary types are imported.

#[cfg(target_os = "macos")]
use accelerate_src as _;
#[cfg(target_os = "macos")]
use block2 as _;

use thiserror::Error;

/// Apple Silicon Accelerate AMX `cblas_dsyrk` / `cblas_dgemm` wrapper (`tf-p3-f1-t3`).
pub mod amx_blas;
/// GCD `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE` + Linux `/proc/meminfo` watcher (`tf-p3-f1-t5`).
pub mod memory_pressure;
/// Metal MSL Black-76 batched pricing + 4 Greeks (`tf-p3-f1-t2`).
pub mod metal;
/// `16 KiB` page-aligned RAII Unified Memory allocator (`tf-p3-f1-t1`).
pub mod page_alloc;
/// macOS QoS P-core / E-core thread pinning (`tf-p3-f1-t4`).
pub mod qos;

pub use amx_blas::{AmxBlas, MIN_DIAGONAL_VARIANCE};
pub use memory_pressure::{
    MemoryPressureWatcher, PRESSURE_CRITICAL, PRESSURE_NORMAL, PRESSURE_WARN,
    classify_pressure_ratio,
};
#[cfg(target_os = "macos")]
pub use metal::MetalBlack76Engine;
pub use metal::{
    Black76GreeksOutput, TF_NATIVE_SIMD_ENABLED, compute_greeks_cpu_f64, price_batch_portable,
    price_greeks_batch_cpu, price_greeks_batch_portable,
};
pub use page_alloc::{APPLE_PAGE_BYTES, APPLE_SILICON_PAGE_SIZE, PageAlignedBuffer};
pub use qos::{
    MACOS_QOS_CLASS_USER_INITIATED, MACOS_QOS_CLASS_USER_INTERACTIVE, MACOS_QOS_CLASS_UTILITY,
    QOS_ROLE_USER_INITIATED, QOS_ROLE_USER_INTERACTIVE, QOS_ROLE_UTILITY, map_role_to_macos_qos,
    pin_current_thread_qos,
};

/// Errors returned by Apple Silicon FFI wrappers (Metal, Accelerate AMX, page allocator, QoS, GCD).
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum AppleSysError {
    /// Requested zero-length allocation.
    #[error("buffer byte size must be > 0")]
    ZeroLength,
    /// Requested byte size overflowed alignment rounding.
    #[error("buffer byte size overflow")]
    SizeOverflow,
    /// `posix_memalign` failed to allocate a `16 KiB` page-aligned buffer.
    #[error("aligned allocation failed with errno {0}")]
    AllocFailed(i32),
    /// Buffer did not satisfy `16 KiB` alignment invariant required by `newBufferWithBytesNoCopy`.
    #[error("buffer is not 16 KiB page-aligned")]
    UnalignedBuffer,
    /// System does not expose a default Metal device.
    #[error("no Metal GPU device available")]
    NoMetalDevice,
    /// Runtime MSL shader compilation failed.
    #[error("Metal shader compile failed: {0}")]
    ShaderCompile(String),
    /// Required kernel entry function was missing from compiled library.
    #[error("Metal kernel function not found: {0}")]
    MissingKernel(&'static str),
    /// Metal compute pipeline creation failed.
    #[error("Metal pipeline creation failed: {0}")]
    PipelineCreate(String),
    /// Metal command queue or buffer creation failed.
    #[error("Metal command queue or buffer creation failed")]
    MetalResourceFailed,
    /// Input and output slice lengths did not match.
    #[error("input/output slice length mismatch: {in_len} != {out_len}")]
    LengthMismatch {
        /// Input slice element count.
        in_len: usize,
        /// Output slice element count.
        out_len: usize,
    },
    /// Invalid matrix dimensions (`rows == 0` or `cols == 0`).
    #[error("invalid matrix dimensions: {rows}x{cols}")]
    InvalidMatrixDims {
        /// Matrix rows.
        rows: usize,
        /// Matrix columns.
        cols: usize,
    },
    /// Batch count exceeded `u32::MAX` / `c_int::MAX`.
    #[error("batch count exceeds FFI integer limit")]
    BatchTooLarge,
    /// Unknown QoS role code (expected `1`, `2`, or `3`).
    #[error("invalid QoS role code: {0}")]
    InvalidQosRole(u8),
    /// `pthread_set_qos_class_self_np` failed with OS return code.
    #[error("QoS pinning failed with code {0}")]
    QosPinFailed(i32),
    /// GCD memory pressure dispatch source failed to initialize.
    #[error("failed to initialize memory pressure watcher")]
    MemoryPressureInitFailed,
}

/// Alias matching compute engine spec naming (`SysAppleError`).
pub type SysAppleError = AppleSysError;

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-sys-apple"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-sys-apple");
        assert_eq!(APPLE_PAGE_BYTES, 16_384);
        assert_eq!(APPLE_SILICON_PAGE_SIZE, 16_384);
    }
}
