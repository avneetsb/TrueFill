#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout
)]
//! Phase 0 Spike 4 (`tf-p0-f4-s4`): `50M`-row `NIFTY` Silver Parquet compression & DataFusion scan.

use std::fs;
use std::sync::Arc;
use std::time::Instant;

use arrow::array::{Int64Array, UInt32Array, UInt64Array};
use arrow::record_batch::RecordBatch;
use datafusion::execution::options::ParquetReadOptions;
use parquet::arrow::ArrowWriter;
use tf_lakehouse::{
    build_silver_writer_props, new_query_context, query_select_row_count, silver_tick_l5_schema,
};

#[test]
#[ignore = "Phase 0 spike harness"]
fn phase0_spike_parquet_scan() {
    let total_rows: u64 = 50_000_000;
    let num_strikes: u64 = 100;
    let rows_per_strike: u64 = total_rows / num_strikes; // 500_000 -> 1 strike per row group
    let raw_tick_bytes = total_rows as f64 * 256.0; // 12.8 GB equivalent TickL5

    let tmp_dir = std::env::temp_dir().join(format!("tf_spike_s4_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).expect("create temp spike dir");
    let pq_path = tmp_dir.join("nifty_silver_50m.parquet");

    let write_start = Instant::now();
    {
        let schema = silver_tick_l5_schema("v2", "HIST_REAL");
        let props = build_silver_writer_props(3).expect("writer props");
        let file = fs::File::create(&pq_path).expect("create parquet file");
        let mut writer = ArrowWriter::try_new(file, schema.clone(), Some(props)).expect("writer");

        let base_ts: i64 = 1_767_150_900_000_000_000; // 2026-12-30 09:15 IST
        let target_n = rows_per_strike as usize;

        for strike_idx in 0..num_strikes {
            let key = 0x5446_0000_0000_0000u64 + strike_idx;
            let base_px = 1_200_000i64 + (strike_idx as i64) * 5_000;
            let mut keys = Vec::with_capacity(target_n);
            let mut ts = Vec::with_capacity(target_n);
            let mut bid = Vec::with_capacity(target_n);
            let mut ask = Vec::with_capacity(target_n);
            let mut bqty = Vec::with_capacity(target_n);
            let mut aqty = Vec::with_capacity(target_n);

            for i in 0..rows_per_strike {
                let jitter = ((i % 7) as i64 - 3) * 500;
                keys.push(key);
                ts.push(base_ts + (i as i64) * 45_000);
                bid.push(base_px + jitter);
                ask.push(base_px + jitter + 500);
                bqty.push(75 * (1 + (i % 12) as u32));
                aqty.push(75 * (1 + ((i + 3) % 12) as u32));
            }

            let batch = RecordBatch::try_new(
                schema.clone(),
                vec![
                    Arc::new(UInt64Array::from(keys)),
                    Arc::new(Int64Array::from(ts)),
                    Arc::new(Int64Array::from(bid)),
                    Arc::new(Int64Array::from(ask)),
                    Arc::new(UInt32Array::from(bqty)),
                    Arc::new(UInt32Array::from(aqty)),
                ],
            )
            .expect("record batch");
            writer.write(&batch).expect("write batch");
        }
        writer.close().expect("close parquet writer");
    }
    let write_secs = write_start.elapsed().as_secs_f64();
    let file_bytes = fs::metadata(&pq_path).expect("parquet metadata").len();
    let ratio = raw_tick_bytes / (file_bytes as f64);

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");

    let target_key = 0x5446_0000_0000_0000u64 + 50;
    let sql = format!(
        "SELECT count(*), min(bid_px_0), max(ask_px_0) FROM ticks WHERE instrument_key = {target_key}"
    );
    let (scan_ms, rows_out) = rt.block_on(async {
        let ctx = new_query_context();
        ctx.register_parquet(
            "ticks",
            pq_path.to_str().expect("utf8 path"),
            ParquetReadOptions::default(),
        )
        .await
        .expect("register parquet");

        // Warmup metadata cache once, then measure filtered scan.
        let _ = query_select_row_count(&ctx, &sql)
            .await
            .expect("warmup scan");
        let t0 = Instant::now();
        let n = query_select_row_count(&ctx, &sql)
            .await
            .expect("timed scan");
        (t0.elapsed().as_secs_f64() * 1_000.0, n)
    });

    // Always remove temporary Parquet artifact before asserting.
    let _ = fs::remove_dir_all(&tmp_dir);

    println!(
        "SPIKE_S4 rows={total_rows} parquet_bytes={file_bytes} ratio={ratio:.2}x write_secs={write_secs:.2} scan_ms={scan_ms:.2} result_rows={rows_out}"
    );
    assert_eq!(rows_out, 1);
    assert!(
        ratio >= 10.0,
        "expected >= 10x compression ratio, got {ratio:.2}x"
    );
    assert!(
        scan_ms < 500.0,
        "expected < 500 ms filtered scan, got {scan_ms:.2} ms"
    );
}
