//! Silver micro-batch (`180 s` / `500_000` rows, `ZSTD(3)`) and nightly `ZSTD(9)` `128 MiB`
//! Parquet compaction (`DELTA_BINARY_PACKED`, `RLE_DICTIONARY`, `16_384`-byte page alignment,
//! strict provenance precedence `LIVE_REAL (1) > HIST_REAL (2) > BACKFILL_SYNTH (3) > FULL_SYNTH (4)`)
//! (`tf-p1-f6-t3`).

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use app_core::{AppError, AppResult};
use app_jobs::checkpoint::{CHECKPOINT_SCHEMA_VERSION, CheckpointCursor, MedallionTier};
use arrow::array::{
    Int64Array, RecordBatch, StringArray, UInt8Array, UInt16Array, UInt32Array, UInt64Array,
};
use arrow::datatypes::{DataType, Field, Metadata, Schema};
use chrono::NaiveDate;
use parquet::arrow::ArrowWriter;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::basic::{Compression, Encoding, ZstdLevel};
use parquet::file::properties::{EnabledStatistics, WriterProperties};
use parquet::schema::types::ColumnPath;
use tf_core::market_data::TickL5;
use uuid::Uuid;

pub use crate::compact_l5::CompactL5Codec;

/// Intraday Silver micro-batch flush interval (`180 s`).
pub const SILVER_MICROBATCH_INTERVAL_SECS: u64 = 180;
/// Intraday Silver micro-batch row ceiling (`500_000` rows).
pub const SILVER_MICROBATCH_MAX_ROWS: usize = 500_000;
/// Apple Silicon `16 KiB` unified-memory page alignment for Parquet data pages.
pub const SILVER_PAGE_SIZE_BYTES: usize = 16_384;
/// Target nightly Silver Parquet row group size (`128 MiB`).
pub const SILVER_TARGET_ROW_GROUP_BYTES: usize = 128 * 1024 * 1024;
/// Intraday micro-batch Zstd level (`ZSTD(3)`).
pub const SILVER_MICROBATCH_ZSTD_LEVEL: i32 = 3;
/// Nightly compacted Silver Zstd level (`ZSTD(9)`).
pub const SILVER_NIGHTLY_ZSTD_LEVEL: i32 = 9;

/// Build canonical integer-only Silver `TickL5` Arrow `60.x` schema (zero monetary floats).
#[must_use]
pub fn silver_parquet_schema(provenance_label: &str) -> Arc<Schema> {
    let mut px_meta = Metadata::new();
    px_meta.insert("scale", "1e-4");
    px_meta.insert("unit", "INR");

    let mut schema_meta = Metadata::new();
    schema_meta.insert("tf.schema_version", "ticks_l5_compact_v2");
    schema_meta.insert("tf.provenance", provenance_label);

    let fields = vec![
        Field::new("instrument_key", DataType::UInt64, false),
        Field::new("symbol_tag", DataType::Utf8, false),
        Field::new("exchange_ts_ns", DataType::Int64, false),
        Field::new("recv_ts_ns", DataType::Int64, false),
        Field::new("ltp_1e4", DataType::Int64, false).with_metadata(px_meta.clone()),
        Field::new("volume", DataType::UInt64, false),
        Field::new("oi", DataType::UInt64, false),
        Field::new("bid_px_0", DataType::Int64, false).with_metadata(px_meta.clone()),
        Field::new("ask_px_0", DataType::Int64, false).with_metadata(px_meta),
        Field::new("bid_qty_0", DataType::UInt32, false),
        Field::new("ask_qty_0", DataType::UInt32, false),
        Field::new("flags", DataType::UInt16, false),
        Field::new("broker_id", DataType::UInt8, false),
        Field::new("provenance", DataType::UInt8, false),
        Field::new("seq_no", DataType::UInt64, false),
    ];

    Arc::new(Schema::new_with_metadata(fields, schema_meta))
}

/// Build Silver Parquet `WriterProperties` with `ZSTD(level)`, `DELTA_BINARY_PACKED` integer
/// columns, `RLE_DICTIONARY` symbols, and `16_384`-byte page alignment.
pub fn silver_writer_properties(zstd_level: i32) -> AppResult<WriterProperties> {
    let level = ZstdLevel::try_new(zstd_level)
        .map_err(|e| AppError::Validation(format!("invalid zstd level {zstd_level}: {e}")))?;
    Ok(WriterProperties::builder()
        .set_compression(Compression::ZSTD(level))
        .set_data_page_size_limit(SILVER_PAGE_SIZE_BYTES)
        .set_max_row_group_row_count(Some(SILVER_MICROBATCH_MAX_ROWS))
        .set_statistics_enabled(EnabledStatistics::Page)
        .set_dictionary_enabled(false)
        .set_column_dictionary_enabled(ColumnPath::from("symbol_tag"), true)
        .set_column_encoding(
            ColumnPath::from("exchange_ts_ns"),
            Encoding::DELTA_BINARY_PACKED,
        )
        .set_column_encoding(
            ColumnPath::from("recv_ts_ns"),
            Encoding::DELTA_BINARY_PACKED,
        )
        .set_column_encoding(ColumnPath::from("ltp_1e4"), Encoding::DELTA_BINARY_PACKED)
        .set_column_encoding(ColumnPath::from("bid_px_0"), Encoding::DELTA_BINARY_PACKED)
        .set_column_encoding(ColumnPath::from("ask_px_0"), Encoding::DELTA_BINARY_PACKED)
        .set_created_by("truefill-lakehouse-silver-v2".to_string())
        .build())
}

/// Deduplicate ticks by `(instrument_key, exchange_ts_ns)` strictly choosing the lowest provenance
/// rank: `LIVE_REAL (1) > HIST_REAL (2) > BACKFILL_SYNTH (3) > FULL_SYNTH (4)`.
///
/// Output is deterministically sorted by `(instrument_key, exchange_ts_ns)`.
#[must_use]
pub fn deduplicate_by_provenance(ticks: &[TickL5]) -> Vec<TickL5> {
    let mut best: BTreeMap<(u64, i64), TickL5> = BTreeMap::new();
    for &t in ticks {
        let key = (t.instrument_key, t.exchange_ts_ns);
        match best.get(&key) {
            Some(existing) if existing.provenance <= t.provenance => {
                // Existing record has strictly higher or equal authority; never overwrite!
            }
            _ => {
                best.insert(key, t);
            }
        }
    }
    best.into_values().collect()
}

/// Convert sorted `TickL5` rows into an Arrow [`RecordBatch`] adhering to [`silver_parquet_schema`].
pub fn ticks_to_record_batch(
    ticks: &[TickL5],
    symbol_tag: &str,
    provenance_label: &str,
) -> AppResult<RecordBatch> {
    let schema = silver_parquet_schema(provenance_label);
    let inst = UInt64Array::from_iter_values(ticks.iter().map(|t| t.instrument_key));
    let sym = StringArray::from_iter_values(std::iter::repeat_n(symbol_tag, ticks.len()));
    let ex_ts = Int64Array::from_iter_values(ticks.iter().map(|t| t.exchange_ts_ns));
    let recv_ts = Int64Array::from_iter_values(ticks.iter().map(|t| t.recv_ts_ns));
    let ltp = Int64Array::from_iter_values(ticks.iter().map(|t| t.ltp));
    let vol = UInt64Array::from_iter_values(ticks.iter().map(|t| t.volume));
    let oi = UInt64Array::from_iter_values(ticks.iter().map(|t| t.oi));
    let bid0 = Int64Array::from_iter_values(ticks.iter().map(|t| t.bids[0].price));
    let ask0 = Int64Array::from_iter_values(ticks.iter().map(|t| t.asks[0].price));
    let bqty0 = UInt32Array::from_iter_values(ticks.iter().map(|t| t.bids[0].qty));
    let aqty0 = UInt32Array::from_iter_values(ticks.iter().map(|t| t.asks[0].qty));
    let flags = UInt16Array::from_iter_values(ticks.iter().map(|t| t.flags));
    let broker = UInt8Array::from_iter_values(ticks.iter().map(|t| t.broker_id));
    let prov = UInt8Array::from_iter_values(ticks.iter().map(|t| t.provenance));
    let seq = UInt64Array::from_iter_values(ticks.iter().map(|t| t.seq_no));

    RecordBatch::try_new(
        schema,
        vec![
            Arc::new(inst),
            Arc::new(sym),
            Arc::new(ex_ts),
            Arc::new(recv_ts),
            Arc::new(ltp),
            Arc::new(vol),
            Arc::new(oi),
            Arc::new(bid0),
            Arc::new(ask0),
            Arc::new(bqty0),
            Arc::new(aqty0),
            Arc::new(flags),
            Arc::new(broker),
            Arc::new(prov),
            Arc::new(seq),
        ],
    )
    .map_err(|e| AppError::Internal(format!("silver record batch build failed: {e}")))
}

/// Output metadata from a Silver compaction run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SilverCompactionResult {
    /// Final atomically renamed Parquet path.
    pub output_path: PathBuf,
    /// BLAKE3 digest of the compacted Parquet file.
    pub file_blake3_hex: String,
    /// Deduplicated output row count.
    pub row_count: u64,
    /// Compressed Parquet byte size.
    pub byte_size: u64,
    /// Job engine resumable compaction checkpoint emitted after atomic rename.
    pub checkpoint: CheckpointCursor,
}

/// Atomically write a Silver Parquet file (`_staging/*.tmp -> sync_all -> rename`) with
/// deduplicated ticks and emit [`CheckpointCursor::Compaction`].
pub fn write_silver_parquet_atomic(
    root: &Path,
    partition_rel_path: &str,
    trade_date: NaiveDate,
    symbol_tag: &str,
    ticks: &[TickL5],
    zstd_level: i32,
) -> AppResult<SilverCompactionResult> {
    let deduped = deduplicate_by_provenance(ticks);
    let batch = ticks_to_record_batch(&deduped, symbol_tag, "MIXED_RANKED")?;
    let props = silver_writer_properties(zstd_level)?;

    let staging_dir = root.join("_staging");
    let final_path = root.join(partition_rel_path);
    let parent = final_path
        .parent()
        .ok_or_else(|| AppError::Validation("silver partition path missing parent".into()))?;
    fs::create_dir_all(&staging_dir)
        .map_err(|e| AppError::Internal(format!("create silver staging failed: {e}")))?;
    fs::create_dir_all(parent)
        .map_err(|e| AppError::Internal(format!("create silver target dir failed: {e}")))?;

    let tmp_path = staging_dir.join(format!("silver_{}.tmp", Uuid::now_v7()));
    {
        let file = File::create(&tmp_path)
            .map_err(|e| AppError::Internal(format!("create silver tmp file failed: {e}")))?;
        let mut writer = ArrowWriter::try_new(file, batch.schema(), Some(props))
            .map_err(|e| AppError::Internal(format!("parquet writer init failed: {e}")))?;
        writer
            .write(&batch)
            .map_err(|e| AppError::Internal(format!("parquet write failed: {e}")))?;
        let _meta = writer
            .close()
            .map_err(|e| AppError::Internal(format!("parquet close failed: {e}")))?;
    }
    {
        let f = File::open(&tmp_path)
            .map_err(|e| AppError::Internal(format!("reopen tmp for fsync failed: {e}")))?;
        f.sync_all()
            .map_err(|e| AppError::Internal(format!("silver fsync failed: {e}")))?;
    }

    fs::rename(&tmp_path, &final_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        AppError::Internal(format!("silver atomic rename failed: {e}"))
    })?;

    let bytes = fs::read(&final_path)
        .map_err(|e| AppError::Internal(format!("read compacted parquet failed: {e}")))?;
    let file_blake3_hex = blake3::hash(&bytes).to_hex().to_string();
    let checkpoint = CheckpointCursor::Compaction {
        schema_version: CHECKPOINT_SCHEMA_VERSION,
        tier: MedallionTier::Silver,
        partition_date: trade_date,
        last_parquet_file: partition_rel_path.to_string(),
        files_compacted: 1,
        bytes_written: bytes.len() as u64,
    };

    Ok(SilverCompactionResult {
        output_path: final_path,
        file_blake3_hex,
        row_count: deduped.len() as u64,
        byte_size: bytes.len() as u64,
        checkpoint,
    })
}

/// Read back all `RecordBatch`es from a Silver Parquet file (used by verifier & downstream layers).
pub fn read_silver_parquet(path: &Path) -> AppResult<Vec<RecordBatch>> {
    let file = File::open(path)
        .map_err(|e| AppError::Internal(format!("open silver parquet failed: {e}")))?;
    let reader = ParquetRecordBatchReaderBuilder::try_new(file)
        .map_err(|e| AppError::Internal(format!("parquet reader builder failed: {e}")))?
        .build()
        .map_err(|e| AppError::Internal(format!("parquet reader build failed: {e}")))?;
    let mut batches = Vec::new();
    for b in reader {
        batches.push(b.map_err(|e| AppError::Internal(format!("read batch failed: {e}")))?);
    }
    Ok(batches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::Array;
    use tf_core::market_data::Provenance;

    fn mk_tick(ts: i64, ltp: i64, prov: Provenance) -> TickL5 {
        let mut t = TickL5 {
            instrument_key: 1001,
            exchange_ts_ns: ts,
            recv_ts_ns: ts + 500_000,
            ltp,
            volume: 100,
            broker_id: 1,
            provenance: prov as u8,
            seq_no: 1,
            ..TickL5::default()
        };
        t.bids[0].price = ltp - 500;
        t.bids[0].qty = 750;
        t.asks[0].price = ltp + 500;
        t.asks[0].qty = 750;
        t
    }

    #[test]
    fn zstd9_compaction_and_provenance_precedence() {
        let root = std::env::temp_dir().join(format!("tf-silver-test-{}", Uuid::now_v7()));
        fs::create_dir_all(&root).expect("mkdir");
        let trade_date = NaiveDate::from_ymd_opt(2026, 12, 30).expect("date");
        let ts1 = 1_735_000_000_000_000_000_i64;
        let ts2 = ts1 + 1_000_000_000;
        let ts3 = ts2 + 1_000_000_000;

        // Conflicting duplicates at ts1 (LIVE_REAL must win over HIST_REAL, BACKFILL_SYNTH, FULL_SYNTH)
        // and ts2 (HIST_REAL must win over BACKFILL_SYNTH).
        let input = vec![
            mk_tick(ts1, 1_900_000, Provenance::FullSynth),
            mk_tick(ts1, 1_910_000, Provenance::BackfillSynth),
            mk_tick(ts1, 1_920_000, Provenance::LiveReal),
            mk_tick(ts1, 1_930_000, Provenance::HistReal),
            mk_tick(ts2, 1_940_000, Provenance::BackfillSynth),
            mk_tick(ts2, 1_950_000, Provenance::HistReal),
            mk_tick(ts3, 1_960_000, Provenance::BackfillSynth),
        ];

        let res = write_silver_parquet_atomic(
            &root,
            "silver/date=2026-12-30/nifty.parquet",
            trade_date,
            "NIFTY",
            &input,
            SILVER_NIGHTLY_ZSTD_LEVEL,
        )
        .expect("compact silver zstd(9)");

        assert_eq!(res.row_count, 3);
        assert!(res.output_path.exists());
        assert_eq!(res.file_blake3_hex.len(), 64);
        assert!(matches!(
            res.checkpoint,
            CheckpointCursor::Compaction {
                files_compacted: 1,
                ..
            }
        ));

        // Verify Parquet footer compression is ZSTD and values reflect exact provenance precedence.
        let file = File::open(&res.output_path).expect("open");
        let builder = ParquetRecordBatchReaderBuilder::try_new(file).expect("meta");
        let col0 = builder.metadata().row_group(0).column(0);
        assert!(matches!(col0.compression(), Compression::ZSTD(_)));

        let batches = read_silver_parquet(&res.output_path).expect("read");
        assert_eq!(batches.len(), 1);
        let ltp_col = batches[0]
            .column(4)
            .as_any()
            .downcast_ref::<Int64Array>()
            .expect("ltp col");
        let prov_col = batches[0]
            .column(13)
            .as_any()
            .downcast_ref::<UInt8Array>()
            .expect("prov col");
        assert_eq!(ltp_col.len(), 3);
        assert_eq!(ltp_col.value(0), 1_920_000); // LIVE_REAL won ts1
        assert_eq!(prov_col.value(0), Provenance::LiveReal as u8);
        assert_eq!(ltp_col.value(1), 1_950_000); // HIST_REAL won ts2
        assert_eq!(prov_col.value(1), Provenance::HistReal as u8);
        assert_eq!(ltp_col.value(2), 1_960_000); // BACKFILL_SYNTH kept for ts3
        assert_eq!(prov_col.value(2), Provenance::BackfillSynth as u8);

        let _ = fs::remove_dir_all(&root);
    }
}
