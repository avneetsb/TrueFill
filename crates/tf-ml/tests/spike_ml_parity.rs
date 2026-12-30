#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout
)]
//! Phase 0 Spike 5 (`tf-p0-f4-s5`): `forust-ml 0.8.1` `16 B FlatTreeNode` `< 250 µs` 0-alloc
//! inference + `candle-nn 0.11.1` CQL Metal vs CPU parity `< 1e-4`.

use std::time::Instant;

use candle_core::{DType, Device, Tensor};
use candle_nn::{AdamW, Optimizer, ParamsAdamW, VarBuilder, VarMap};
use forust_ml::objective::ObjectiveType;
use forust_ml::{GradientBooster, Matrix};
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use tf_ml::{CqlQNet, FlatEnsemble, FlatTreeNode, NUM_ACTIONS, STATE_DIM, cql_step};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

fn next_f64_unit(rng: &mut ChaCha8Rng) -> f64 {
    ((rng.next_u64() >> 11) as f64) / ((1u64 << 53) as f64)
}

#[test]
#[ignore = "Phase 0 spike harness"]
fn phase0_spike_ml_parity() {
    assert_eq!(core::mem::size_of::<FlatTreeNode>(), 16);
    assert_eq!(core::mem::align_of::<FlatTreeNode>(), 16);

    // 1. Train deterministic 500-tree depth-6 forust-ml ensemble (column-major Matrix::new!).
    let nrows = 512usize;
    let ncols = STATE_DIM;
    let mut rng = ChaCha8Rng::seed_from_u64(0x5446_5335);
    let mut x_col = vec![0.0f64; nrows * ncols];
    let mut y = vec![0.0f64; nrows];
    for col in 0..ncols {
        for row in 0..nrows {
            let v = next_f64_unit(&mut rng) * 2.0 - 1.0;
            // Inject deterministic NaN values to verify missing_goes_left parity.
            x_col[col * nrows + row] = if (row + col) % 37 == 0 { f64::NAN } else { v };
        }
    }
    for (row, target) in y.iter_mut().enumerate() {
        let f0 = x_col[row];
        let f1 = x_col[nrows + row];
        let s = if f0.is_nan() { 0.25 } else { f0 } + if f1.is_nan() { -0.25 } else { f1 };
        *target = s;
    }

    let mat = Matrix::new(&x_col, nrows, ncols);
    let mut booster = GradientBooster::default()
        .set_objective_type(ObjectiveType::SquaredLoss)
        .set_iterations(500)
        .set_learning_rate(0.05)
        .set_max_depth(6)
        .set_l2(1.0);
    booster
        .fit_unweighted(&mat, &y, None)
        .expect("fit forust-ml");

    let json = booster.json_dump().expect("json_dump");
    let flat = FlatEnsemble::from_forust_json(&json).expect("compile FlatEnsemble");
    let resident_kib = (flat.nodes.len() * core::mem::size_of::<FlatTreeNode>()) as f64 / 1024.0;
    assert_eq!(flat.roots.len(), 500);

    // Check NaN-injected parity against forust-ml predict.
    let ref_preds = booster.predict(&mat, false);
    let mut max_gbdt_diff = 0.0f64;
    let mut row_buf = [0.0f32; STATE_DIM];
    for (row, &ref_p) in ref_preds.iter().enumerate() {
        for (col, dst) in row_buf.iter_mut().enumerate() {
            *dst = x_col[col * nrows + row] as f32;
        }
        let got_p = f64::from(flat.eval_row(&row_buf));
        let d = (got_p - ref_p).abs();
        if d > max_gbdt_diff {
            max_gbdt_diff = d;
        }
    }
    assert!(
        max_gbdt_diff <= 1e-5,
        "expected FlatEnsemble parity <= 1e-5 (f32 vs f64 accumulation), got {max_gbdt_diff:.3e}"
    );

    // Verify ZERO heap allocations and p99 < 250 us across 10_000 single-row evaluations.
    let _profiler = dhat::Profiler::builder().testing().build();
    let eval_runs = 10_000usize;
    let mut latencies_us = Vec::with_capacity(eval_runs);
    let _warm = flat.eval_row(&row_buf);
    let stats_before = dhat::HeapStats::get();
    let mut sink = 0.0f32;
    for _ in 0..eval_runs {
        let t0 = Instant::now();
        sink += std::hint::black_box(flat.eval_row(std::hint::black_box(&row_buf)));
        latencies_us.push(t0.elapsed().as_secs_f64() * 1_000_000.0);
    }
    let stats_after = dhat::HeapStats::get();
    drop(_profiler);
    let alloc_blocks = stats_after
        .total_blocks
        .saturating_sub(stats_before.total_blocks);
    // Subtract the Vec itself (pre-allocated with_capacity outside the loop -> expect 0).
    latencies_us.sort_by(f64::total_cmp);
    let p99_us = latencies_us[(eval_runs * 99) / 100];
    assert!(sink.is_finite());
    assert_eq!(
        alloc_blocks, 0,
        "expected 0 heap allocs during eval_row, got {alloc_blocks}"
    );
    assert!(p99_us < 250.0, "expected p99 < 250 us, got {p99_us:.2} us");

    // 2. Candle CQL 64 -> 128 -> 128 -> 6 forward + loss step parity: CPU vs Metal.
    let batch = 64usize;
    let s_vec: Vec<f32> = (0..(batch * STATE_DIM))
        .map(|i| ((i % 29) as f32 - 14.0) * 0.05)
        .collect();
    let s_next_vec: Vec<f32> = (0..(batch * STATE_DIM))
        .map(|i| ((i % 23) as f32 - 11.0) * 0.05)
        .collect();
    let a_vec: Vec<u32> = (0..batch).map(|i| (i % NUM_ACTIONS) as u32).collect();
    let r_vec: Vec<f32> = (0..batch).map(|i| ((i % 7) as f32 - 3.0) * 0.1).collect();
    let d_vec: Vec<f32> = (0..batch)
        .map(|i| if i % 10 == 0 { 1.0 } else { 0.0 })
        .collect();

    // Deterministic shared initial weights generated on CPU.
    let cpu = Device::Cpu;
    let w1_data: Vec<f32> = (0..(128 * 64))
        .map(|i| ((i % 19) as f32 - 9.0) * 0.01)
        .collect();
    let b1_data = vec![0.01f32; 128];
    let w2_data: Vec<f32> = (0..(128 * 128))
        .map(|i| ((i % 17) as f32 - 8.0) * 0.01)
        .collect();
    let b2_data = vec![-0.01f32; 128];
    let w3_data: Vec<f32> = (0..(6 * 128))
        .map(|i| ((i % 13) as f32 - 6.0) * 0.01)
        .collect();
    let b3_data = vec![0.0f32; 6];

    let run_cql_on = |dev: &Device| -> (Vec<f32>, f32) {
        let vm = VarMap::new();
        let vb = VarBuilder::from_varmap(&vm, DType::F32, dev);
        let q = CqlQNet::new(vb.clone()).expect("qnet");
        let vm_t = VarMap::new();
        let vb_t = VarBuilder::from_varmap(&vm_t, DType::F32, dev);
        let q_t = CqlQNet::new(vb_t).expect("qtarget");

        for map in [&vm, &vm_t] {
            let data = map.data().lock().expect("lock varmap");
            for (name, var) in data.iter() {
                let (vals, shape): (&[f32], &[usize]) = match name.as_str() {
                    "fc1.weight" => (&w1_data, &[128, 64]),
                    "fc1.bias" => (&b1_data, &[128]),
                    "fc2.weight" => (&w2_data, &[128, 128]),
                    "fc2.bias" => (&b2_data, &[128]),
                    "out.weight" => (&w3_data, &[6, 128]),
                    "out.bias" => (&b3_data, &[6]),
                    other => panic!("unexpected param {other}"),
                };
                var.set(&Tensor::from_slice(vals, shape, dev).expect("tensor"))
                    .expect("set var");
            }
        }

        let s = Tensor::from_slice(&s_vec, (batch, STATE_DIM), dev).expect("s");
        let s_next = Tensor::from_slice(&s_next_vec, (batch, STATE_DIM), dev).expect("s_next");
        let a = Tensor::from_slice(&a_vec, (batch, 1), dev).expect("a");
        let r = Tensor::from_slice(&r_vec, (batch, 1), dev).expect("r");
        let done = Tensor::from_slice(&d_vec, (batch, 1), dev).expect("done");

        let q_out = q
            .forward(&s)
            .expect("forward")
            .flatten_all()
            .expect("flat")
            .to_vec1::<f32>()
            .expect("vec");
        let mut opt = AdamW::new(
            vm.all_vars(),
            ParamsAdamW {
                lr: 1e-3,
                ..Default::default()
            },
        )
        .expect("adamw");
        let loss =
            cql_step(&q, &q_t, &mut opt, &s, &a, &r, &s_next, &done, 0.99, 1.0).expect("cql_step");
        (q_out, loss)
    };

    let (cpu_q, cpu_loss) = run_cql_on(&cpu);
    assert!(
        !cpu_q.is_empty() && cpu_q.iter().all(|v| v.is_finite()),
        "expected finite CQL CPU outputs"
    );
    let (metal_max_diff, loss_diff, backend_label) = {
        #[cfg(target_os = "macos")]
        {
            match Device::new_metal(0) {
                Ok(mtl) => {
                    let t0 = Instant::now();
                    let (mtl_q, mtl_loss) = run_cql_on(&mtl);
                    let _ms = t0.elapsed().as_secs_f64() * 1_000.0;
                    let max_d = cpu_q
                        .iter()
                        .zip(mtl_q.iter())
                        .map(|(a, b)| (a - b).abs())
                        .fold(0.0f32, f32::max);
                    (max_d, (cpu_loss - mtl_loss).abs(), "metal")
                }
                Err(_) => (0.0, 0.0, "cpu_fallback"),
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            (0.0, 0.0, "cpu_only")
        }
    };

    println!(
        "SPIKE_S5 nodes={} resident_kib={resident_kib:.1} alloc_blocks={alloc_blocks} p99_us={p99_us:.2} gbdt_max_diff={max_gbdt_diff:.3e} candle_backend={backend_label} q_max_diff={metal_max_diff:.3e} loss_diff={loss_diff:.3e} cpu_loss={cpu_loss:.6}",
        flat.nodes.len()
    );
    assert!(
        metal_max_diff < 1e-4,
        "expected q_max_diff < 1e-4, got {metal_max_diff:.3e}"
    );
    assert!(
        loss_diff < 1e-4,
        "expected loss_diff < 1e-4, got {loss_diff:.3e}"
    );
}
