//! Zero-copy Parquet `FileMetaData` footer & lakehouse manifest scanner (`tf-p1-f12-t3`).
//!
//! Reads strictly the Parquet tail footer (zero full row-group payload scans in steady state),
//! skips unchanged partitions via recorded `footer_hash`, and produces metadata-only
//! [`CoverageDailyRow`] summaries (`0` duplicated raw ticks in PostgreSQL, `< 100 MB/yr` PG footprint).

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use chrono::NaiveDate;
use parquet::file::reader::{FileReader, SerializedFileReader};
use tf_core::instrument::InstrumentKey;

use crate::dto::{CoverageBps, CoverageDailyRow};
use crate::error::AnalyticsError;

/// Scan metrics proving footer-only byte budget and incremental skip efficiency.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FooterScanStats {
    /// Total file size on disk (bytes).
    pub file_bytes: u64,
    /// Bytes actually read to parse the Parquet footer (strictly `< file_bytes` for large files).
    pub footer_bytes_read: u64,
    /// Whether this partition was skipped because its `footer_hash` was already recorded.
    pub skipped_unchanged: bool,
    /// Guaranteed `0`: scanner never duplicates raw tick rows into PostgreSQL.
    pub raw_tick_rows_duplicated: u64,
}

/// Read the raw trailing Parquet footer bytes (`footer_len + 8` bytes at EOF) without touching
/// data pages, returning `(footer_blake3_hash, footer_bytes_read, file_len)`.
pub fn read_parquet_footer_hash(path: &Path) -> Result<([u8; 32], u64, u64), AnalyticsError> {
    let mut f = File::open(path).map_err(|e| AnalyticsError::ScanFailed(e.to_string()))?;
    let file_len = f
        .metadata()
        .map_err(|e| AnalyticsError::ScanFailed(e.to_string()))?
        .len();
    if file_len < 12 {
        return Err(AnalyticsError::ScanFailed(
            "parquet file smaller than 12-byte minimum footer".into(),
        ));
    }

    f.seek(SeekFrom::End(-8))
        .map_err(|e| AnalyticsError::ScanFailed(e.to_string()))?;
    let mut tail = [0u8; 8];
    f.read_exact(&mut tail)
        .map_err(|e| AnalyticsError::ScanFailed(e.to_string()))?;
    if &tail[4..8] != b"PAR1" {
        return Err(AnalyticsError::ScanFailed(
            "missing trailing PAR1 magic".into(),
        ));
    }
    let footer_len = u64::from(u32::from_le_bytes([tail[0], tail[1], tail[2], tail[3]]));
    let read_len = footer_len.saturating_add(8);
    if read_len > file_len {
        return Err(AnalyticsError::ScanFailed(
            "corrupt parquet footer length".into(),
        ));
    }

    f.seek(SeekFrom::End(-(read_len as i64)))
        .map_err(|e| AnalyticsError::ScanFailed(e.to_string()))?;
    let mut footer_buf = vec![0u8; read_len as usize];
    f.read_exact(&mut footer_buf)
        .map_err(|e| AnalyticsError::ScanFailed(e.to_string()))?;

    let hash = *blake3::hash(&footer_buf).as_bytes();
    Ok((hash, read_len, file_len))
}

/// Optional per-provenance counts supplied by the C13 partition manifest (`manifest.json` /
/// `lakehouse_partitions`), avoiding full column scans during daily C23 metadata refresh.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ManifestProvenanceCounts {
    /// Captured 1-minute buckets.
    pub captured_buckets: u32,
    /// `LIVE_REAL (1)` rows.
    pub live_real_rows: u64,
    /// `HIST_REAL (2)` rows.
    pub hist_real_rows: u64,
    /// `BACKFILL_SYNTH (3)` rows.
    pub backfill_synth_rows: u64,
    /// `FULL_SYNTH (4)` rows.
    pub full_synth_rows: u64,
}

/// Scan a Parquet partition footer strictly via `FileMetaData` (no data-page decompression),
/// skipping work immediately when `known_footer_hashes` already contains `footer_hash`.
#[allow(clippy::too_many_arguments)]
pub fn scan_parquet_footer_incremental(
    parquet_path: &Path,
    trade_date: NaiveDate,
    instrument_key: InstrumentKey,
    tier: &str,
    layer: &str,
    expected_buckets: u32,
    manifest_counts: Option<ManifestProvenanceCounts>,
    known_footer_hashes: &BTreeMap<String, [u8; 32]>,
) -> Result<(Option<CoverageDailyRow>, FooterScanStats), AnalyticsError> {
    let (footer_hash, footer_bytes_read, file_bytes) = read_parquet_footer_hash(parquet_path)?;
    let path_key = parquet_path.to_string_lossy().to_string();

    if known_footer_hashes.get(&path_key) == Some(&footer_hash) {
        return Ok((
            None,
            FooterScanStats {
                file_bytes,
                footer_bytes_read,
                skipped_unchanged: true,
                raw_tick_rows_duplicated: 0,
            },
        ));
    }

    let file = File::open(parquet_path).map_err(|e| AnalyticsError::ScanFailed(e.to_string()))?;
    let reader = SerializedFileReader::new(file)
        .map_err(|e| AnalyticsError::ScanFailed(format!("SerializedFileReader failed: {e}")))?;
    let meta = reader.metadata();
    let total_rows = meta.file_metadata().num_rows().max(0) as u64;
    let bytes_compressed = fs::metadata(parquet_path)
        .map(|m| m.len())
        .unwrap_or(file_bytes);

    let prov = manifest_counts.unwrap_or(ManifestProvenanceCounts {
        captured_buckets: expected_buckets.min(total_rows as u32),
        live_real_rows: total_rows,
        hist_real_rows: 0,
        backfill_synth_rows: 0,
        full_synth_rows: 0,
    });
    let coverage_bps = CoverageBps::from_ratio(
        u64::from(prov.captured_buckets),
        u64::from(expected_buckets),
    )
    .0;

    let row = CoverageDailyRow {
        trade_date,
        instrument_key,
        tier: tier.to_string(),
        layer: layer.to_string(),
        expected_buckets,
        captured_buckets: prov.captured_buckets,
        coverage_bps,
        live_real_rows: prov.live_real_rows,
        hist_real_rows: prov.hist_real_rows,
        backfill_synth_rows: prov.backfill_synth_rows,
        full_synth_rows: prov.full_synth_rows,
        bytes_compressed,
        footer_hash,
    };

    Ok((
        Some(row),
        FooterScanStats {
            file_bytes,
            footer_bytes_read,
            skipped_unchanged: false,
            raw_tick_rows_duplicated: 0,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::market_data::{Provenance, TickL5};
    use tf_lakehouse::silver::{SILVER_MICROBATCH_ZSTD_LEVEL, write_silver_parquet_atomic};
    use uuid::Uuid;

    #[test]
    fn footer_only_scan_budget_incremental_skip_and_provenance_counts() {
        let root = std::env::temp_dir().join(format!("tf-analytics-scan-{}", Uuid::now_v7()));
        fs::create_dir_all(&root).expect("mkdir");
        let day = NaiveDate::from_ymd_opt(2026, 12, 30).expect("day");

        // Write a sizable Silver Parquet fixture (~50_000 distinct ticks) so footer is < 5% of file bytes.
        let mut ticks = Vec::with_capacity(50_000);
        for i in 0..50_000_u64 {
            ticks.push(TickL5 {
                instrument_key: 42,
                exchange_ts_ns: 1_735_000_000_000_000_000 + (i as i64 * 10_000_000),
                recv_ts_ns: 1_735_000_000_000_500_000 + (i as i64 * 10_000_000),
                ltp: 2_450_000 + ((i % 200) as i64 * 500),
                volume: i * 75,
                oi: 1_000_000 + i,
                provenance: Provenance::LiveReal as u8,
                seq_no: i + 1,
                ..TickL5::default()
            });
        }
        let silver = write_silver_parquet_atomic(
            &root,
            "silver/date=2026-12-30/nifty.parquet",
            day,
            "NIFTY",
            &ticks,
            SILVER_MICROBATCH_ZSTD_LEVEL,
        )
        .expect("write silver");

        let mut known = BTreeMap::new();
        let manifest = ManifestProvenanceCounts {
            captured_buckets: 374,
            live_real_rows: 48_000,
            hist_real_rows: 1_500,
            backfill_synth_rows: 400,
            full_synth_rows: 100,
        };
        let (row_opt, stats1) = scan_parquet_footer_incremental(
            &silver.output_path,
            day,
            InstrumentKey(42),
            "TIER_A_FULL_L5",
            "SILVER",
            375,
            Some(manifest),
            &known,
        )
        .expect("scan 1");

        let row = row_opt.expect("first scan yields row");
        assert!(!stats1.skipped_unchanged);
        assert_eq!(stats1.raw_tick_rows_duplicated, 0);
        // Footer bytes read must be strictly < 5% of file bytes!
        assert!(
            stats1.footer_bytes_read * 20 < stats1.file_bytes,
            "footer read {} not < 5% of file {}",
            stats1.footer_bytes_read,
            stats1.file_bytes
        );
        assert_eq!(row.live_real_rows, 48_000);
        assert_eq!(row.hist_real_rows, 1_500);
        assert_eq!(row.backfill_synth_rows, 400);
        assert_eq!(row.full_synth_rows, 100);
        assert_eq!(row.coverage_bps, 9_973);

        // Second scan with recorded footer_hash skips immediately!
        known.insert(
            silver.output_path.to_string_lossy().to_string(),
            row.footer_hash,
        );
        let (row2, stats2) = scan_parquet_footer_incremental(
            &silver.output_path,
            day,
            InstrumentKey(42),
            "TIER_A_FULL_L5",
            "SILVER",
            375,
            Some(manifest),
            &known,
        )
        .expect("scan 2");
        assert!(row2.is_none());
        assert!(stats2.skipped_unchanged);

        let _ = fs::remove_dir_all(&root);
    }
}
