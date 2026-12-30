#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout
)]
//! Phase 0 Spike 2 (`tf-p0-f4-s2`): Metal MSL zero-copy Black-76 accuracy & throughput.

use tf_black76::{Black76Input, Black76Output, black76_price_f64};

#[test]
#[ignore = "Phase 0 spike harness"]
fn phase0_spike_metal_b76() {
    #[cfg(target_os = "macos")]
    {
        use std::time::Instant;
        use tf_sys_apple::{MetalBlack76Engine, PageAlignedBuffer};

        let engine = MetalBlack76Engine::new().expect("compile Metal black76_batch");

        // 1. Accuracy verification across Indian option regimes (ATM, 25d OTM, deep ITM, tail, expiry-day).
        let regimes: Vec<Black76Input> = vec![
            // NIFTY ATM Call & Put (weekly)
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
            Black76Input {
                forward: 24_500.0,
                strike: 24_500.0,
                time_years: 7.0 / 365.0,
                rate: 0.065,
                sigma: 0.14,
                is_call: 0.0,
                _pad0: 0.0,
                _pad1: 0.0,
            },
            // 25-delta OTM Call & Put
            Black76Input {
                forward: 24_500.0,
                strike: 25_000.0,
                time_years: 14.0 / 365.0,
                rate: 0.065,
                sigma: 0.16,
                is_call: 1.0,
                _pad0: 0.0,
                _pad1: 0.0,
            },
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
            // Deep ITM Call & Put
            Black76Input {
                forward: 24_500.0,
                strike: 21_500.0,
                time_years: 30.0 / 365.0,
                rate: 0.065,
                sigma: 0.15,
                is_call: 1.0,
                _pad0: 0.0,
                _pad1: 0.0,
            },
            Black76Input {
                forward: 24_500.0,
                strike: 27_500.0,
                time_years: 30.0 / 365.0,
                rate: 0.065,
                sigma: 0.15,
                is_call: 0.0,
                _pad0: 0.0,
                _pad1: 0.0,
            },
            // Expiry-day ultra-short T (1 hour left)
            Black76Input {
                forward: 51_200.0,
                strike: 51_300.0,
                time_years: 1.0 / (252.0 * 6.25),
                rate: 0.065,
                sigma: 0.22,
                is_call: 1.0,
                _pad0: 0.0,
                _pad1: 0.0,
            },
            // Extreme tail |d1| > 6.0 triggering CPU f64 fallback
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
        ];

        let mut in_acc =
            PageAlignedBuffer::alloc(core::mem::size_of_val(regimes.as_slice())).unwrap();
        let mut out_acc =
            PageAlignedBuffer::alloc(regimes.len() * core::mem::size_of::<Black76Output>())
                .unwrap();
        in_acc.write_slice(&regimes).unwrap();
        let tail_count = engine
            .price_batch_zero_copy(&in_acc, &mut out_acc, regimes.len())
            .unwrap();
        let got = out_acc.read_slice::<Black76Output>(regimes.len());

        let mut max_rel_err = 0.0f64;
        for (inp, out) in regimes.iter().zip(got.iter()) {
            let ref_p = black76_price_f64(
                f64::from(inp.forward),
                f64::from(inp.strike),
                f64::from(inp.time_years),
                f64::from(inp.rate),
                f64::from(inp.sigma),
                inp.is_call >= 0.5,
            );
            let err = (f64::from(out.price) - ref_p).abs();
            if ref_p >= 1e-3 {
                let rel = err / ref_p;
                if rel > max_rel_err {
                    max_rel_err = rel;
                }
            } else {
                assert!(err <= 1e-6, "dust abs_err too large: {err}");
            }
        }
        assert!(
            max_rel_err <= 1e-5,
            "expected max_rel_err <= 1e-5, got {max_rel_err:.3e}"
        );

        // 2. Throughput benchmark: 4M options per zero-copy dispatch, 2 warmup + 8 timed.
        let batch_n: usize = 4_194_304;
        let mut batch = Vec::with_capacity(batch_n);
        for i in 0..batch_n {
            let strike = 23_000.0 + ((i % 61) as f32) * 50.0;
            let is_call = if (i & 1) == 0 { 1.0 } else { 0.0 };
            batch.push(Black76Input {
                forward: 24_500.0,
                strike,
                time_years: 10.0 / 365.0,
                rate: 0.065,
                sigma: 0.15 + ((i % 10) as f32) * 0.01,
                is_call,
                _pad0: 0.0,
                _pad1: 0.0,
            });
        }
        let mut in_buf =
            PageAlignedBuffer::alloc(batch_n * core::mem::size_of::<Black76Input>()).unwrap();
        let mut out_buf =
            PageAlignedBuffer::alloc(batch_n * core::mem::size_of::<Black76Output>()).unwrap();
        in_buf.write_slice(&batch).unwrap();

        for _ in 0..2 {
            let _ = engine
                .price_batch_zero_copy(&in_buf, &mut out_buf, batch_n)
                .unwrap();
        }
        let runs = 8usize;
        let t0 = Instant::now();
        for _ in 0..runs {
            let _ = engine
                .price_batch_zero_copy(&in_buf, &mut out_buf, batch_n)
                .unwrap();
        }
        let secs = t0.elapsed().as_secs_f64();
        let total = (batch_n * runs) as f64;
        let prices_per_sec = total / secs;
        println!(
            "SPIKE_S2 backend=metal batch_n={batch_n} runs={runs} secs={secs:.4} prices_per_sec={prices_per_sec:.0} max_rel_err={max_rel_err:.3e} tail_fallbacks={tail_count}"
        );
        assert!(
            prices_per_sec >= 100_000_000.0,
            "expected >= 100M prices/sec on Apple Silicon Metal, got {prices_per_sec:.0}"
        );
    }

    #[cfg(not(target_os = "macos"))]
    {
        let inputs = vec![Black76Input {
            forward: 24_500.0,
            strike: 24_500.0,
            time_years: 7.0 / 365.0,
            rate: 0.065,
            sigma: 0.14,
            is_call: 1.0,
            _pad0: 0.0,
            _pad1: 0.0,
        }];
        let mut outputs = vec![Black76Output::default(); 1];
        tf_sys_apple::price_batch_portable(&inputs, &mut outputs).unwrap();
        let ref_p = black76_price_f64(24_500.0, 24_500.0, 7.0 / 365.0, 0.065, 0.14, true);
        let rel = (f64::from(outputs[0].price) - ref_p).abs() / ref_p;
        println!("SPIKE_S2 backend=cpu_simd max_rel_err={rel:.3e}");
        assert!(rel <= 1e-5);
    }
}
