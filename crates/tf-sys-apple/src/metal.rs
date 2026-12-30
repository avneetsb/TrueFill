//! Batched Black-76 pricing + 4 analytical Greeks (`Delta`, `Gamma`, `Vega`, `Theta`) over
//! Apple Silicon Metal (`objc2-metal` + `block2` `Arc<PageAlignedBuffer>` pinning) with
//! Dekker-Knuth double-float + `f64` tail guard (`|d1| > 6.0`) and portable pure-Rust CPU
//! `f64` implementation on Linux CI (`tf-p3-f1-t2`).

use tf_black76::{Black76Input, Black76Output, black76_greeks, black76_price_f64};

use crate::AppleSysError;
#[cfg(target_os = "macos")]
use crate::page_alloc::PageAlignedBuffer;

/// Compile-time flag emitted by `build.rs` (`"true"` on `aarch64-apple-darwin`).
pub const TF_NATIVE_SIMD_ENABLED: &str = env!("TF_NATIVE_SIMD_ENABLED");

/// Batched Black-76 price + 4 first/second-order Greeks output (`24 B` GPU-coalesced layout).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Black76GreeksOutput {
    /// Theoretical option price.
    pub price: f32,
    /// Forward delta (`dV/dF`).
    pub delta: f32,
    /// Forward gamma (`d2V/dF2`).
    pub gamma: f32,
    /// Forward vega (`dV/dsigma`).
    pub vega: f32,
    /// Annualized theta (`dV/dt`).
    pub theta: f32,
    /// Non-zero when extreme tail (`|d1| > 4.5` / `|d1| > 6.0`) requests CPU `f64` recompute.
    pub needs_cpu_f64: u32,
}

const _: () = {
    assert!(core::mem::size_of::<Black76GreeksOutput>() == 24);
};

/// Compute exact pure-Rust `f64` Black-76 price + 4 Greeks with intrinsic clamps (`T <= 0`, `sigma <= 0`).
#[must_use]
pub fn compute_greeks_cpu_f64(inp: &Black76Input) -> Black76GreeksOutput {
    let f = f64::from(inp.forward);
    let k = f64::from(inp.strike);
    let t = f64::from(inp.time_years);
    let r = f64::from(inp.rate);
    let sig = f64::from(inp.sigma);
    let is_call = inp.is_call >= 0.5;

    if t <= 0.0 || sig <= 0.0 || f <= 0.0 || k <= 0.0 {
        let df = (-r * t.max(0.0)).exp();
        let intr = if is_call {
            (f - k).max(0.0)
        } else {
            (k - f).max(0.0)
        };
        let delta = if f > k && is_call {
            df
        } else if k > f && !is_call {
            -df
        } else {
            0.0
        };
        return Black76GreeksOutput {
            price: (df * intr) as f32,
            delta: delta as f32,
            gamma: 0.0,
            vega: 0.0,
            theta: 0.0,
            needs_cpu_f64: 0,
        };
    }

    match black76_greeks(f, k, t * tf_black76::SECONDS_PER_YEAR, r, sig, is_call) {
        Ok(g) => Black76GreeksOutput {
            price: g.price as f32,
            delta: g.delta as f32,
            gamma: g.gamma as f32,
            vega: g.vega as f32,
            theta: g.theta_per_day as f32,
            needs_cpu_f64: 0,
        },
        Err(_) => Black76GreeksOutput {
            price: black76_price_f64(f, k, t, r, sig, is_call) as f32,
            delta: 0.0,
            gamma: 0.0,
            vega: 0.0,
            theta: 0.0,
            needs_cpu_f64: 0,
        },
    }
}

/// Portable pure-Rust `f64` batch pricer + 4 Greeks used on Linux CI and CPU fallback.
pub fn price_greeks_batch_cpu(
    inputs: &[Black76Input],
    outputs: &mut [Black76GreeksOutput],
) -> Result<(), AppleSysError> {
    if inputs.len() != outputs.len() {
        return Err(AppleSysError::LengthMismatch {
            in_len: inputs.len(),
            out_len: outputs.len(),
        });
    }
    for (dst, inp) in outputs.iter_mut().zip(inputs.iter()) {
        *dst = compute_greeks_cpu_f64(inp);
    }
    Ok(())
}

#[cfg(target_os = "macos")]
mod macos_metal {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_foundation::NSString;
    use objc2_metal::{
        MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue, MTLComputeCommandEncoder,
        MTLComputePipelineState, MTLCreateSystemDefaultDevice, MTLDevice, MTLLibrary,
        MTLResourceOptions, MTLSize,
    };
    use tf_black76::{Black76Input, Black76Output, black76_price_f64};

    use super::{Black76GreeksOutput, compute_greeks_cpu_f64};
    use crate::AppleSysError;
    use crate::page_alloc::PageAlignedBuffer;

    const SHADER_PRICE_SRC: &str = include_str!("../shaders/black76.metal");
    const SHADER_GREEKS_SRC: &str = include_str!("../shaders/black76_batch.metal");

    /// Batched zero-copy Metal MSL Black-76 pricing + Greeks engine (`StorageModeShared`).
    pub struct MetalBlack76Engine {
        device: Retained<ProtocolObject<dyn MTLDevice>>,
        queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
        price_pipeline: Retained<ProtocolObject<dyn MTLComputePipelineState>>,
        greeks_pipeline: Retained<ProtocolObject<dyn MTLComputePipelineState>>,
    }

    impl MetalBlack76Engine {
        /// Compile embedded MSL Black-76 price & Greeks shaders against the default Apple GPU.
        pub fn new() -> Result<Self, AppleSysError> {
            let device = MTLCreateSystemDefaultDevice().ok_or(AppleSysError::NoMetalDevice)?;

            let price_src = NSString::from_str(SHADER_PRICE_SRC);
            let price_lib = device
                .newLibraryWithSource_options_error(&price_src, None)
                .map_err(|e| AppleSysError::ShaderCompile(e.to_string()))?;
            let price_fn = price_lib
                .newFunctionWithName(&NSString::from_str("black76_batch"))
                .ok_or(AppleSysError::MissingKernel("black76_batch"))?;
            let price_pipeline = device
                .newComputePipelineStateWithFunction_error(&price_fn)
                .map_err(|e| AppleSysError::PipelineCreate(e.to_string()))?;

            let greeks_src = NSString::from_str(SHADER_GREEKS_SRC);
            let greeks_lib = device
                .newLibraryWithSource_options_error(&greeks_src, None)
                .map_err(|e| AppleSysError::ShaderCompile(e.to_string()))?;
            let greeks_fn = greeks_lib
                .newFunctionWithName(&NSString::from_str("black76_greeks_batch"))
                .ok_or(AppleSysError::MissingKernel("black76_greeks_batch"))?;
            let greeks_pipeline = device
                .newComputePipelineStateWithFunction_error(&greeks_fn)
                .map_err(|e| AppleSysError::PipelineCreate(e.to_string()))?;

            let queue = device
                .newCommandQueue()
                .ok_or(AppleSysError::MetalResourceFailed)?;
            Ok(Self {
                device,
                queue,
                price_pipeline,
                greeks_pipeline,
            })
        }

        /// Dispatch zero-copy Black-76 pricing across `16 KiB`-aligned buffers.
        ///
        /// Extreme tails (`|d1| > 6.0` / flagged by shader) are recomputed in CPU `f64`.
        pub fn price_batch_zero_copy(
            &self,
            inputs: &PageAlignedBuffer,
            outputs: &mut PageAlignedBuffer,
            count: usize,
        ) -> Result<usize, AppleSysError> {
            if count == 0 {
                return Ok(0);
            }
            if !inputs.is_page_aligned() || !outputs.is_page_aligned() {
                return Err(AppleSysError::UnalignedBuffer);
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

            // SAFETY: Pointers and capacities are 16_384 B aligned; `waitUntilCompleted`
            // guarantees `&inputs` and `&mut outputs` outlive GPU access.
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

            // SAFETY: Same lifetime dominance proof as `in_buf`.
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

            encoder.setComputePipelineState(&self.price_pipeline);
            // SAFETY: Buffer indices 0, 1, 2 match `black76_batch`; offsets within capacity.
            unsafe {
                encoder.setBuffer_offset_atIndex(Some(&in_buf), 0, 0);
                encoder.setBuffer_offset_atIndex(Some(&out_buf), 0, 1);
                let count_ptr = core::ptr::NonNull::from(&count_u32).cast::<core::ffi::c_void>();
                encoder.setBytes_length_atIndex(count_ptr, core::mem::size_of::<u32>(), 2);
            }

            let tg_width = self
                .price_pipeline
                .maxTotalThreadsPerThreadgroup()
                .clamp(64, 256);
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

        /// Dispatch zero-copy Black-76 pricing + 4 Greeks with `block2` `Arc<PageAlignedBuffer>`
        /// lifetime pinning in `addCompletedHandler`.
        pub fn price_and_greeks_batch(
            &self,
            inputs: Arc<PageAlignedBuffer>,
            outputs: &mut PageAlignedBuffer,
            count: usize,
        ) -> Result<usize, AppleSysError> {
            if count == 0 {
                return Ok(0);
            }
            if !inputs.is_page_aligned() || !outputs.is_page_aligned() {
                return Err(AppleSysError::UnalignedBuffer);
            }
            let count_u32 = u32::try_from(count).map_err(|_| AppleSysError::BatchTooLarge)?;
            let in_bytes = count.saturating_mul(core::mem::size_of::<Black76Input>());
            let out_bytes = count.saturating_mul(core::mem::size_of::<Black76GreeksOutput>());
            if in_bytes > inputs.capacity() || out_bytes > outputs.capacity() {
                return Err(AppleSysError::LengthMismatch {
                    in_len: inputs.capacity(),
                    out_len: outputs.capacity(),
                });
            }

            // SAFETY: `inputs` is 16_384 B aligned and pinned via `Arc` clone inside completion handler.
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

            // SAFETY: `outputs` is 16_384 B aligned and strictly outlives synchronous `waitUntilCompleted`.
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

            let completed = Arc::new(AtomicBool::new(false));
            let completed_cb = Arc::clone(&completed);
            let pinned_in = Arc::clone(&inputs);
            let handler = RcBlock::new(
                move |_cb: core::ptr::NonNull<ProtocolObject<dyn MTLCommandBuffer>>| {
                    let _keep_alive = &pinned_in;
                    completed_cb.store(true, Ordering::Release);
                },
            );
            // SAFETY: `RcBlock` owns its captured `Arc<PageAlignedBuffer>` until Metal releases handler.
            unsafe {
                cmd_buf.addCompletedHandler(RcBlock::as_ptr(&handler));
            }

            let encoder = cmd_buf
                .computeCommandEncoder()
                .ok_or(AppleSysError::MetalResourceFailed)?;
            encoder.setComputePipelineState(&self.greeks_pipeline);
            // SAFETY: Buffer indices 0, 1, 2 match `black76_greeks_batch`.
            unsafe {
                encoder.setBuffer_offset_atIndex(Some(&in_buf), 0, 0);
                encoder.setBuffer_offset_atIndex(Some(&out_buf), 0, 1);
                let count_ptr = core::ptr::NonNull::from(&count_u32).cast::<core::ffi::c_void>();
                encoder.setBytes_length_atIndex(count_ptr, core::mem::size_of::<u32>(), 2);
            }
            let tg_width = self
                .greeks_pipeline
                .maxTotalThreadsPerThreadgroup()
                .clamp(64, 256);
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

            let mut tail_fallbacks = 0usize;
            let in_slice = inputs.read_slice::<Black76Input>(count);
            // SAFETY: GPU execution finished via `waitUntilCompleted`.
            let out_slice = unsafe {
                core::slice::from_raw_parts_mut(
                    outputs
                        .non_null_void()
                        .as_ptr()
                        .cast::<Black76GreeksOutput>(),
                    count,
                )
            };
            for (dst, inp) in out_slice.iter_mut().zip(in_slice.iter()) {
                if dst.needs_cpu_f64 != 0
                    || !dst.price.is_finite()
                    || !dst.delta.is_finite()
                    || !dst.gamma.is_finite()
                    || !dst.vega.is_finite()
                    || !dst.theta.is_finite()
                {
                    *dst = compute_greeks_cpu_f64(inp);
                    tail_fallbacks += 1;
                }
            }
            Ok(tail_fallbacks)
        }
    }
}

#[cfg(target_os = "macos")]
pub use macos_metal::MetalBlack76Engine;

/// Cross-platform Black-76 pricing + 4 Greeks dispatch (Metal zero-copy on macOS ARM64,
/// pure-Rust `f64` reference on Linux CI or headless environments).
pub fn price_greeks_batch_portable(
    inputs: &[Black76Input],
    outputs: &mut [Black76GreeksOutput],
) -> Result<(), AppleSysError> {
    if inputs.len() != outputs.len() {
        return Err(AppleSysError::LengthMismatch {
            in_len: inputs.len(),
            out_len: outputs.len(),
        });
    }
    if inputs.is_empty() {
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(engine) = MetalBlack76Engine::new() {
            let mut in_buf = PageAlignedBuffer::alloc(core::mem::size_of_val(inputs))?;
            let mut out_buf = PageAlignedBuffer::alloc(core::mem::size_of_val(outputs))?;
            in_buf.write_slice(inputs)?;
            let _ = engine.price_and_greeks_batch(
                in_buf.into_shared_arc(),
                &mut out_buf,
                inputs.len(),
            )?;
            outputs.copy_from_slice(out_buf.read_slice::<Black76GreeksOutput>(outputs.len()));
            return Ok(());
        }
    }
    price_greeks_batch_cpu(inputs, outputs)
}

/// Cross-platform Black-76 price-only dispatch preserving Phase 0 signature.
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
    if inputs.is_empty() {
        return Ok(());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metal_black76_greeks_match_cpu_f64_including_deep_otm_and_edge_clamps() {
        let cases = vec![
            // ATM Call
            Black76Input {
                forward: 24_500.0,
                strike: 24_500.0,
                time_years: 7.0 / 365.0,
                rate: 0.065,
                sigma: 0.14,
                is_call: 1.0,
                _pad0: 0.0,
                _pad1: 0.0,
            },
            // 25d OTM Put
            Black76Input {
                forward: 24_500.0,
                strike: 24_000.0,
                time_years: 14.0 / 365.0,
                rate: 0.065,
                sigma: 0.18,
                is_call: 0.0,
                _pad0: 0.0,
                _pad1: 0.0,
            },
            // Extreme tail |d1| > 6.0 (Dekker-Knuth / CPU f64 guard)
            Black76Input {
                forward: 24_500.0,
                strike: 18_000.0,
                time_years: 2.0 / 365.0,
                rate: 0.065,
                sigma: 0.12,
                is_call: 1.0,
                _pad0: 0.0,
                _pad1: 0.0,
            },
            // T == 0 intrinsic clamp
            Black76Input {
                forward: 24_500.0,
                strike: 24_000.0,
                time_years: 0.0,
                rate: 0.065,
                sigma: 0.15,
                is_call: 1.0,
                _pad0: 0.0,
                _pad1: 0.0,
            },
            // sigma == 0 intrinsic clamp
            Black76Input {
                forward: 24_000.0,
                strike: 24_500.0,
                time_years: 0.05,
                rate: 0.065,
                sigma: 0.0,
                is_call: 0.0,
                _pad0: 0.0,
                _pad1: 0.0,
            },
        ];

        let mut got = vec![Black76GreeksOutput::default(); cases.len()];
        price_greeks_batch_portable(&cases, &mut got).expect("greeks batch");

        for (inp, out) in cases.iter().zip(got.iter()) {
            assert!(out.price.is_finite());
            assert!(out.delta.is_finite());
            assert!(out.gamma.is_finite());
            assert!(out.vega.is_finite());
            assert!(out.theta.is_finite());

            let expected = compute_greeks_cpu_f64(inp);
            let denom = f64::from(expected.price).abs().max(1.0);
            let rel_err = (f64::from(out.price) - f64::from(expected.price)).abs() / denom;
            assert!(
                rel_err <= 1e-5,
                "price rel_err {rel_err:.3e} > 1e-5 (got={}, expected={})",
                out.price,
                expected.price
            );
            assert!(
                (f64::from(out.delta) - f64::from(expected.delta)).abs() <= 1e-4,
                "delta drift"
            );
        }
    }
}
