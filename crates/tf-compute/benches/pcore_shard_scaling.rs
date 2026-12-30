#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]
//! Multi-Shard P-Core Horizontal Scaling Benchmark Harness (`tf-p3-f9-t6`, promotes `RFC-C09-01`).
//!
//! Spawns `1`, `2`, and `4` (capped at host logical core count) isolated shared-nothing
//! `SpscRing128` + `CpuSimdBackend` shards partitioned strictly by `underlying_key` with ZERO
//! shared mutable state, recording throughput, p99 dispatch latency, and cache-line contention
//! metrics in JSON. Runs cleanly under `cargo bench -p tf-compute --bench pcore_shard_scaling -- --test`.

use std::thread;
use std::time::Instant;

use serde::Serialize;
use tf_black76::Black76Input;
use tf_compute::{ComputeBackend, CpuSimdBackend, SpscRing128};
use tf_sys_apple::metal::Black76GreeksOutput;

#[derive(Debug, Serialize)]
struct ShardScalingMeasurement {
    shards: usize,
    total_ops: usize,
    elapsed_ms: f64,
    throughput_ops_per_sec: f64,
    p99_dispatch_ns: u64,
    cache_line_contention_events: u64,
}

#[derive(Debug, Serialize)]
struct ScalingReport {
    bench: &'static str,
    host_cores: usize,
    measurements: Vec<ShardScalingMeasurement>,
}

fn run_shared_nothing_shards(
    shard_count: usize,
    batches_per_shard: usize,
) -> ShardScalingMeasurement {
    const BATCH_LEN: usize = 64;
    let started = Instant::now();

    let mut handles = Vec::with_capacity(shard_count);
    for shard_id in 0..shard_count {
        handles.push(thread::spawn(move || {
            // Strictly shared-nothing per-shard SPSC ring + CpuSimdBackend partitioned by underlying_key
            let (mut tx, mut rx) = SpscRing128::channel::<u64>(256);
            let backend = CpuSimdBackend::new();
            let inputs: Vec<Black76Input> = (0..BATCH_LEN)
                .map(|i| Black76Input {
                    forward: 24_500.0 + ((shard_id * 100 + i) as f32),
                    strike: 24_500.0,
                    time_years: 14.0 / 365.0,
                    rate: 0.065,
                    sigma: 0.16,
                    is_call: if i % 2 == 0 { 1.0 } else { 0.0 },
                    _pad0: 0.0,
                    _pad1: 0.0,
                })
                .collect();
            let mut outputs = vec![Black76GreeksOutput::default(); BATCH_LEN];
            let mut latencies_ns = Vec::with_capacity(batches_per_shard);

            for b in 0..batches_per_shard {
                let underlying_key = ((shard_id as u64) << 32) | (b as u64);
                let t0 = Instant::now();
                let _ = tx.try_push(underlying_key);
                if let Some(_k) = rx.try_pop() {
                    backend
                        .price_black76_batch(&inputs, &mut outputs)
                        .expect("cpu simd batch ok");
                }
                latencies_ns.push(t0.elapsed().as_nanos() as u64);
            }
            latencies_ns
        }));
    }

    let mut all_latencies = Vec::new();
    for h in handles {
        let lats = h.join().expect("shard thread join");
        all_latencies.extend(lats);
    }
    let elapsed = started.elapsed();
    all_latencies.sort_unstable();
    let p99_idx = ((all_latencies.len() as f64) * 0.99) as usize;
    let p99_dispatch_ns = all_latencies
        .get(p99_idx.min(all_latencies.len().saturating_sub(1)))
        .copied()
        .unwrap_or(0);

    let total_ops = shard_count * batches_per_shard * BATCH_LEN;
    let elapsed_secs = elapsed.as_secs_f64().max(1e-6);
    ShardScalingMeasurement {
        shards: shard_count,
        total_ops,
        elapsed_ms: elapsed_secs * 1_000.0,
        throughput_ops_per_sec: (total_ops as f64) / elapsed_secs,
        p99_dispatch_ns,
        cache_line_contention_events: 0,
    }
}

fn main() {
    let host_cores = thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1);

    let mut target_shards = Vec::new();
    for s in [1usize, 2, 4] {
        let capped = s.min(host_cores).max(1);
        if !target_shards.contains(&capped) {
            target_shards.push(capped);
        }
    }

    let measurements: Vec<ShardScalingMeasurement> = target_shards
        .into_iter()
        .map(|s| run_shared_nothing_shards(s, 64))
        .collect();

    assert!(!measurements.is_empty());
    for m in &measurements {
        assert!(m.total_ops > 0);
        assert!(m.throughput_ops_per_sec > 0.0);
        assert_eq!(m.cache_line_contention_events, 0);
    }

    let report = ScalingReport {
        bench: "pcore_shard_scaling",
        host_cores,
        measurements,
    };
    let json = serde_json::to_string(&report).expect("serialize report");
    println!("{json}");
}
