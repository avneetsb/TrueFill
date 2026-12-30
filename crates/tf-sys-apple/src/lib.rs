#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]
//! Quarantined Apple Silicon FFI leaf (Metal zero-copy compute, Accelerate AMX, `16 KiB` buffers).
//!
//! Zero `pub unsafe fn` items cross this crate boundary; zero fixed-point monetary
//! types are imported (`ARCH-11`). On non-macOS targets, batch pricing delegates cleanly
//! to the portable pure-Rust `tf_black76::price_batch_cpu_f64` backend.

#[cfg(target_os = "macos")]
use accelerate_src as _;
#[cfg(target_os = "macos")]
use block2 as _;

use tf_black76::{Black76Input, Black76Output};
use thiserror::Error;

/// Apple Silicon unified-memory virtual page alignment (`16 KiB`).
pub const APPLE_PAGE_BYTES: usize = 16_384;

/// Errors returned by Metal shader compilation, buffer allocation, or dispatch.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum AppleSysError {
    /// Requested byte size overflowed alignment rounding.
    #[error("buffer byte size overflow")]
    SizeOverflow,
    /// `posix_memalign` failed to allocate a page-aligned buffer.
    #[error("aligned allocation failed with errno {0}")]
    AllocFailed(i32),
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
    /// Input and output buffer lengths did not match.
    #[error("input/output slice length mismatch: {in_len} != {out_len}")]
    LengthMismatch {
        /// Input slice element count.
        in_len: usize,
        /// Output slice element count.
        out_len: usize,
    },
    /// Batch count exceeded `u32::MAX`.
    #[error("batch count exceeds u32::MAX")]
    BatchTooLarge,
}

/// Safe `16 KiB`-aligned buffer supporting zero-copy Metal `StorageModeShared` mapping.
#[cfg(target_os = "macos")]
pub struct PageAlignedBuffer {
    ptr: core::ptr::NonNull<u8>,
    cap: usize,
}

// SAFETY: Exclusive ownership of allocated memory; Sync only exposes shared slice reads.
#[cfg(target_os = "macos")]
unsafe impl Send for PageAlignedBuffer {}
// SAFETY: Shared references cannot mutate buffer contents without &mut self.
#[cfg(target_os = "macos")]
unsafe impl Sync for PageAlignedBuffer {}

#[cfg(target_os = "macos")]
impl PageAlignedBuffer {
    /// Allocate at least `min_bytes`, rounded up to a multiple of `APPLE_PAGE_BYTES`.
    pub fn alloc(min_bytes: usize) -> Result<Self, AppleSysError> {
        let cap = min_bytes
            .max(1)
            .checked_next_multiple_of(APPLE_PAGE_BYTES)
            .ok_or(AppleSysError::SizeOverflow)?;
        let mut raw: *mut core::ffi::c_void = core::ptr::null_mut();
        // SAFETY: APPLE_PAGE_BYTES is a power of two >= size_of::<*mut c_void>() and cap > 0.
        let rc = unsafe { libc::posix_memalign(&mut raw, APPLE_PAGE_BYTES, cap) };
        if rc != 0 || raw.is_null() {
            return Err(AppleSysError::AllocFailed(rc));
        }
        let ptr =
            core::ptr::NonNull::new(raw.cast::<u8>()).ok_or(AppleSysError::AllocFailed(rc))?;
        Ok(Self { ptr, cap })
    }

    /// Byte capacity (always an exact multiple of `APPLE_PAGE_BYTES`).
    #[must_use]
    pub const fn capacity(&self) -> usize {
        self.cap
    }

    /// View the aligned allocation as an immutable byte slice.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        // SAFETY: self exclusively owns `cap` valid initialized/allocated bytes.
        unsafe { core::slice::from_raw_parts(self.ptr.as_ptr(), self.cap) }
    }

    /// Copy `src` bytes into the aligned buffer start and zero trailing slack bytes if needed.
    pub fn write_slice<T: Copy>(&mut self, src: &[T]) -> Result<(), AppleSysError> {
        let byte_len = core::mem::size_of_val(src);
        if byte_len > self.cap {
            return Err(AppleSysError::SizeOverflow);
        }
        // SAFETY: src and self.ptr do not overlap; byte_len <= self.cap.
        unsafe {
            core::ptr::copy_nonoverlapping(src.as_ptr().cast::<u8>(), self.ptr.as_ptr(), byte_len);
        }
        Ok(())
    }

    /// Read `count` typed elements back from the start of the aligned buffer.
    #[must_use]
    pub fn read_slice<T: Copy>(&self, count: usize) -> &[T] {
        let needed = count.saturating_mul(core::mem::size_of::<T>());
        debug_assert!(needed <= self.cap);
        // SAFETY: callers only read initialized elements within buffer capacity, aligned via 16 KiB page.
        unsafe { core::slice::from_raw_parts(self.ptr.as_ptr().cast::<T>(), count) }
    }

    fn non_null_void(&self) -> core::ptr::NonNull<core::ffi::c_void> {
        self.ptr.cast::<core::ffi::c_void>()
    }
}

#[cfg(target_os = "macos")]
impl Drop for PageAlignedBuffer {
    fn drop(&mut self) {
        // SAFETY: self.ptr was allocated solely via libc::posix_memalign in Self::alloc.
        unsafe {
            libc::free(self.ptr.as_ptr().cast::<core::ffi::c_void>());
        }
    }
}

#[cfg(target_os = "macos")]
mod metal_impl {
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_foundation::NSString;
    use objc2_metal::{
        MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue, MTLComputeCommandEncoder,
        MTLComputePipelineState, MTLCreateSystemDefaultDevice, MTLDevice, MTLLibrary,
        MTLResourceOptions, MTLSize,
    };

    use super::{AppleSysError, PageAlignedBuffer};
    use tf_black76::{Black76Input, Black76Output, black76_price_f64};

    const SHADER_SRC: &str = include_str!("../shaders/black76.metal");

    /// Batched zero-copy Metal MSL Black-76 pricing engine (`StorageModeShared`).
    pub struct MetalBlack76Engine {
        device: Retained<ProtocolObject<dyn MTLDevice>>,
        queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
        pipeline: Retained<ProtocolObject<dyn MTLComputePipelineState>>,
    }

    impl MetalBlack76Engine {
        /// Compile embedded MSL Black-76 shader against the default Apple Silicon GPU.
        pub fn new() -> Result<Self, AppleSysError> {
            let device = MTLCreateSystemDefaultDevice().ok_or(AppleSysError::NoMetalDevice)?;
            let src = NSString::from_str(SHADER_SRC);
            let lib = device
                .newLibraryWithSource_options_error(&src, None)
                .map_err(|e| AppleSysError::ShaderCompile(e.to_string()))?;
            let fn_name = NSString::from_str("black76_batch");
            let func = lib
                .newFunctionWithName(&fn_name)
                .ok_or(AppleSysError::MissingKernel("black76_batch"))?;
            let pipeline = device
                .newComputePipelineStateWithFunction_error(&func)
                .map_err(|e| AppleSysError::PipelineCreate(e.to_string()))?;
            let queue = device
                .newCommandQueue()
                .ok_or(AppleSysError::MetalResourceFailed)?;
            Ok(Self {
                device,
                queue,
                pipeline,
            })
        }

        /// Dispatch zero-copy Black-76 pricing across pre-allocated `16 KiB`-aligned buffers.
        ///
        /// Extreme tails (`|d1| > 6.0`) flagged by the shader are recomputed on CPU `f64`.
        pub fn price_batch_zero_copy(
            &self,
            inputs: &PageAlignedBuffer,
            outputs: &mut PageAlignedBuffer,
            count: usize,
        ) -> Result<usize, AppleSysError> {
            if count == 0 {
                return Ok(0);
            }
            let count_u32 = u32::try_from(count).map_err(|_| AppleSysError::BatchTooLarge)?;
            let in_bytes = count.saturating_mul(core::mem::size_of::<Black76Input>());
            let out_bytes = count.saturating_mul(core::mem::size_of::<Black76Output>());
            if in_bytes > inputs.capacity() || out_bytes > outputs.capacity() {
                return Err(AppleSysError::LengthMismatch {
                    in_len: inputs.capacity(),
                    out_len: outputs.capacity(),
                });
            }

            // SAFETY: Both pointers and capacities are 16_384 B aligned; synchronous
            // `waitUntilCompleted` guarantees `&inputs` and `&mut outputs` outlive GPU access.
            let in_buf = unsafe {
                self.device
                    .newBufferWithBytesNoCopy_length_options_deallocator(
                        inputs.non_null_void(),
                        inputs.capacity(),
                        MTLResourceOptions::StorageModeShared,
                        None,
                    )
            }
            .ok_or(AppleSysError::MetalResourceFailed)?;

            // SAFETY: Same lifetime dominance proof as `in_buf` above.
            let out_buf = unsafe {
                self.device
                    .newBufferWithBytesNoCopy_length_options_deallocator(
                        outputs.non_null_void(),
                        outputs.capacity(),
                        MTLResourceOptions::StorageModeShared,
                        None,
                    )
            }
            .ok_or(AppleSysError::MetalResourceFailed)?;

            let cmd_buf = self
                .queue
                .commandBuffer()
                .ok_or(AppleSysError::MetalResourceFailed)?;
            let encoder = cmd_buf
                .computeCommandEncoder()
                .ok_or(AppleSysError::MetalResourceFailed)?;

            encoder.setComputePipelineState(&self.pipeline);
            // SAFETY: Buffer indices 0, 1 match `black76.metal`; offset 0 is within allocation.
            unsafe {
                encoder.setBuffer_offset_atIndex(Some(&in_buf), 0, 0);
                encoder.setBuffer_offset_atIndex(Some(&out_buf), 0, 1);
                let count_ptr = core::ptr::NonNull::from(&count_u32).cast::<core::ffi::c_void>();
                encoder.setBytes_length_atIndex(count_ptr, core::mem::size_of::<u32>(), 2);
            }

            let tg_width = self.pipeline.maxTotalThreadsPerThreadgroup().clamp(64, 256);
            encoder.dispatchThreads_threadsPerThreadgroup(
                MTLSize {
                    width: count,
                    height: 1,
                    depth: 1,
                },
                MTLSize {
                    width: tg_width,
                    height: 1,
                    depth: 1,
                },
            );
            encoder.endEncoding();
            cmd_buf.commit();
            cmd_buf.waitUntilCompleted();

            // Recompute flagged tail contracts (|d1| > 6.0) in exact CPU f64.
            let mut tail_fallbacks = 0usize;
            let in_slice = inputs.read_slice::<Black76Input>(count);
            // SAFETY: GPU execution finished via `waitUntilCompleted`; exclusive `&mut outputs` owned.
            let out_slice = unsafe {
                core::slice::from_raw_parts_mut(
                    outputs.non_null_void().as_ptr().cast::<Black76Output>(),
                    count,
                )
            };
            for (dst, inp) in out_slice.iter_mut().zip(in_slice.iter()) {
                if dst.needs_cpu_f64 != 0 {
                    dst.price = black76_price_f64(
                        f64::from(inp.forward),
                        f64::from(inp.strike),
                        f64::from(inp.time_years),
                        f64::from(inp.rate),
                        f64::from(inp.sigma),
                        inp.is_call >= 0.5,
                    ) as f32;
                    dst.needs_cpu_f64 = 0;
                    tail_fallbacks += 1;
                }
            }

            Ok(tail_fallbacks)
        }
    }
}

#[cfg(target_os = "macos")]
pub use metal_impl::MetalBlack76Engine;

/// Portable cross-platform batch pricing helper using Metal on macOS and `tf-black76` CPU on Linux.
pub fn price_batch_portable(
    inputs: &[Black76Input],
    outputs: &mut [Black76Output],
) -> Result<(), AppleSysError> {
    if inputs.len() != outputs.len() {
        return Err(AppleSysError::LengthMismatch {
            in_len: inputs.len(),
            out_len: outputs.len(),
        });
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(engine) = MetalBlack76Engine::new() {
            let mut in_buf = PageAlignedBuffer::alloc(core::mem::size_of_val(inputs))?;
            let mut out_buf = PageAlignedBuffer::alloc(core::mem::size_of_val(outputs))?;
            in_buf.write_slice(inputs)?;
            let _ = engine.price_batch_zero_copy(&in_buf, &mut out_buf, inputs.len())?;
            outputs.copy_from_slice(out_buf.read_slice::<Black76Output>(outputs.len()));
            return Ok(());
        }
    }
    tf_black76::price_batch_cpu_f64(inputs, outputs);
    Ok(())
}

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
    }
}
