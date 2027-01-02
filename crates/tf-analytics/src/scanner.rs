//! Zero-copy Parquet `FileMetaData` footer & lakehouse manifest scanner (`tf-p1-f12-t3`).
//!
//! Reads strictly the Parquet tail footer (zero full row-group payload scans in steady state),
//! skips `_staging/` and `.tmp` files unconditionally, verifies canonical root
//! containment (`Path::ancestors()` symlink-escape protection), detects `Float16` `Inf`/`NaN`
//! and `±65504.0` saturation clips (), handles corrupt files without
//! panicking, and produces metadata-only [`CoverageDailyRow`] summaries.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use parquet::file::reader::{FileReader, SerializedFileReader};
use parquet::file::statistics::Statistics;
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

/// Detailed footer-only scan summary including `Float16` analytics bounds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FooterScanSummary {
    /// Total row count recorded in `FileMetaData`.
    pub num_rows: u64,
    /// File size on disk (bytes).
    pub file_bytes: u64,
    /// Footer bytes read (tail metadata only).
    pub footer_bytes_read: u64,
    /// 32-byte BLAKE3 hash of raw trailing Parquet footer bytes.
    pub footer_hash: [u8; 32],
    /// Minimum `exchange_ts_ns` across row-group stats (if present).
    pub min_ts_ns: Option<i64>,
    /// Maximum `exchange_ts_ns` across row-group stats (if present).
    pub max_ts_ns: Option<i64>,
    /// Count of non-monetary analytics column stats reporting `Inf`.
    pub float16_inf_count: u32,
    /// Count of non-monetary analytics column stats reporting `NaN`.
    pub float16_nan_count: u32,
    /// Count of non-monetary analytics column stats hitting `|x| >= 65_504.0` (`Float16` clip).
    pub float16_sat_clips: u32,
    /// Optional data pipeline provenance histogram JSON hint from `key_value_metadata`.
    pub provenance_counts_hint: Option<String>,
}

/// Aggregate result of scanning a lakehouse directory tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LakehouseDirScanReport {
    /// Files successfully inspected (footer-only).
    pub files_scanned: u32,
    /// Files skipped because `footer_hash` matched `known_hashes`.
    pub files_skipped_unchanged: u32,
    /// Half-written `_staging/` or `*.tmp` files safely ignored.
    pub staging_files_skipped: u32,
    /// Total compressed bytes across scanned Parquet files.
    pub total_parquet_bytes: u64,
    /// Total row count reported by footers.
    pub total_rows: u64,
    /// Total `Float16` `Inf` observations across Gold analytics footers.
    pub float16_inf_count: u32,
    /// Total `Float16` `NaN` observations across Gold analytics footers.
    pub float16_nan_count: u32,
    /// Total `Float16` saturation clips (`|x| >= 65_504.0`).
    pub float16_sat_clips: u32,
    /// Relative paths that failed Parquet footer or magic checks (`P0` `CorruptParquetChecksum`).
    pub corrupt_files: Vec<String>,
    /// Updated `path -> footer_hash` map for incremental caching.
    pub updated_hashes: BTreeMap<String, [u8; 32]>,
}

/// Returns `true` iff `path` is inside a `_staging` directory or ends in `.tmp`.
#[must_use]
pub fn is_staging_or_temp_path(path: &Path) -> bool {
    let name_is_tmp = path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.ends_with(".tmp") || n.ends_with(".parquet.tmp"));
    let in_staging = path
        .components()
        .any(|c| c.as_os_str() == "_staging" || c.as_os_str() == "_quarantine");
    name_is_tmp || in_staging
}

fn is_float16_analytics_col(name: &str) -> bool {
    matches!(
        name,
        "iv" | "delta" | "gamma" | "vega_1pct" | "theta_day" | "rho_1pct" | "svi_residual_iv"
    )
}

fn ensure_within_canonical_root(root_canon: &Path, candidate: &Path) -> Result<(), AnalyticsError> {
    for ancestor in candidate.ancestors() {
        if ancestor.exists() {
            let canon = ancestor
                .canonicalize()
                .map_err(|e| AnalyticsError::ScanFailed(format!("canonicalize failed: {e}")))?;
            if !canon.starts_with(root_canon) {
                return Err(AnalyticsError::ScanFailed(
                    "path escapes lakehouse root via symlink".into(),
                ));
            }
            return Ok(());
        }
    }
    Err(AnalyticsError::ScanFailed(
        "candidate path has no existing ancestor".into(),
    ))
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

/// Zero-copy footer metadata inspection using `parquet 60.3.0`.
/// Reads only metadata tail bytes; zero row-group page decompression.
pub fn scan_parquet_footer_metadata(path: &Path) -> Result<FooterScanSummary, AnalyticsError> {
    let (footer_hash, footer_bytes_read, file_bytes) = read_parquet_footer_hash(path)?;
    let file = File::open(path).map_err(|e| AnalyticsError::ScanFailed(e.to_string()))?;
    let reader = SerializedFileReader::new(file)
        .map_err(|e| AnalyticsError::ScanFailed(format!("SerializedFileReader failed: {e}")))?;
    let meta = reader.metadata();
    let file_meta = meta.file_metadata();

    let mut min_ts_ns: Option<i64> = None;
    let mut max_ts_ns: Option<i64> = None;
    let mut float16_inf_count: u32 = 0;
    let mut float16_nan_count: u32 = 0;
    let mut float16_sat_clips: u32 = 0;

    for rg in meta.row_groups() {
        for col in rg.columns() {
            let col_name = col.column_descr().name();
            if let Some(stats) = col.statistics() {
                match (col_name, stats) {
                    ("exchange_ts_ns", Statistics::Int64(s)) => {
                        if let (Some(lo), Some(hi)) = (s.min_opt(), s.max_opt()) {
                            min_ts_ns = Some(min_ts_ns.map_or(*lo, |prev| prev.min(*lo)));
                            max_ts_ns = Some(max_ts_ns.map_or(*hi, |prev| prev.max(*hi)));
                        }
                    }
                    (_, Statistics::Float(s)) if is_float16_analytics_col(col_name) => {
                        if let (Some(lo), Some(hi)) = (s.min_opt(), s.max_opt()) {
                            if lo.is_nan() || hi.is_nan() {
                                float16_nan_count = float16_nan_count.saturating_add(1);
                            } else if lo.is_infinite() || hi.is_infinite() {
                                float16_inf_count = float16_inf_count.saturating_add(1);
                            }
                            if lo.abs() >= 65_504.0 || hi.abs() >= 65_504.0 {
                                float16_sat_clips = float16_sat_clips.saturating_add(1);
                            }
                        }
                    }
                    (_, Statistics::Double(s)) if is_float16_analytics_col(col_name) => {
                        if let (Some(lo), Some(hi)) = (s.min_opt(), s.max_opt()) {
                            if lo.is_nan() || hi.is_nan() {
                                float16_nan_count = float16_nan_count.saturating_add(1);
                            } else if lo.is_infinite() || hi.is_infinite() {
                                float16_inf_count = float16_inf_count.saturating_add(1);
                            }
                            if lo.abs() >= 65_504.0 || hi.abs() >= 65_504.0 {
                                float16_sat_clips = float16_sat_clips.saturating_add(1);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    if let Some(clip_kv) = file_meta
        .key_value_metadata()
        .and_then(|kv| kv.iter().find(|e| e.key == "tf.float16_clip_count"))
        .and_then(|e| e.value.as_deref())
        && let Ok(parsed) = clip_kv.trim().parse::<u32>()
    {
        float16_sat_clips = float16_sat_clips.max(parsed);
    }

    let provenance_counts_hint = file_meta
        .key_value_metadata()
        .and_then(|kv| kv.iter().find(|e| e.key == "tf.provenance_hist_json"))
        .and_then(|e| e.value.clone());

    Ok(FooterScanSummary {
        num_rows: file_meta.num_rows().max(0) as u64,
        file_bytes,
        footer_bytes_read,
        footer_hash,
        min_ts_ns,
        max_ts_ns,
        float16_inf_count,
        float16_nan_count,
        float16_sat_clips,
        provenance_counts_hint,
    })
}

/// Optional per-provenance counts supplied by the data pipeline partition manifest (`manifest.json` /
/// `lakehouse_partitions`), avoiding full column scans during daily data readiness metadata refresh.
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
    if is_staging_or_temp_path(parquet_path) {
        return Err(AnalyticsError::ScanDeferred(format!(
            "refusing to scan staging/temp path {}",
            parquet_path.display()
        )));
    }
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

    let summary = scan_parquet_footer_metadata(parquet_path)?;
    let bytes_compressed = fs::metadata(parquet_path)
        .map(|m| m.len())
        .unwrap_or(file_bytes);

    let prov = manifest_counts.unwrap_or(ManifestProvenanceCounts {
        captured_buckets: expected_buckets.min(summary.num_rows as u32),
        live_real_rows: summary.num_rows,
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

/// Safely walk a lakehouse root directory scanning only final `.parquet` footers (
//). Skips `_staging/`, `_quarantine/`, and `.tmp` files; rejects symlinks escaping
/// `root`.
pub fn scan_lakehouse_directory(
    root: &Path,
    known_hashes: &BTreeMap<String, [u8; 32]>,
    tier_b_aging_locked: bool,
) -> Result<LakehouseDirScanReport, AnalyticsError> {
    if tier_b_aging_locked {
        return Err(AnalyticsError::ScanDeferred(
            "02:30 IST Tier-B aging lock active; deferring footer scan".into(),
        ));
    }
    if !root.exists() {
        return Ok(LakehouseDirScanReport::default());
    }
    let root_canon = root
        .canonicalize()
        .map_err(|e| AnalyticsError::ScanFailed(format!("cannot canonicalize root: {e}")))?;

    let mut report = LakehouseDirScanReport {
        updated_hashes: known_hashes.clone(),
        ..LakehouseDirScanReport::default()
    };
    let mut stack: Vec<PathBuf> = vec![root_canon.clone()];

    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) => return Err(AnalyticsError::ScanFailed(e.to_string())),
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if is_staging_or_temp_path(&p) {
                report.staging_files_skipped = report.staging_files_skipped.saturating_add(1);
                continue;
            }
            if ensure_within_canonical_root(&root_canon, &p).is_err() {
                continue;
            }
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_dir() {
                stack.push(p);
                continue;
            }
            if !ft.is_file() || p.extension().and_then(|s| s.to_str()) != Some("parquet") {
                continue;
            }

            let rel = p
                .strip_prefix(&root_canon)
                .map(|r| r.to_string_lossy().to_string())
                .unwrap_or_else(|_| p.to_string_lossy().to_string());

            match read_parquet_footer_hash(&p) {
                Ok((hash, _, file_bytes)) => {
                    if known_hashes.get(&rel) == Some(&hash) {
                        report.files_skipped_unchanged =
                            report.files_skipped_unchanged.saturating_add(1);
                        report.total_parquet_bytes =
                            report.total_parquet_bytes.saturating_add(file_bytes);
                        continue;
                    }
                    match scan_parquet_footer_metadata(&p) {
                        Ok(summary) => {
                            report.files_scanned = report.files_scanned.saturating_add(1);
                            report.total_parquet_bytes = report
                                .total_parquet_bytes
                                .saturating_add(summary.file_bytes);
                            report.total_rows = report.total_rows.saturating_add(summary.num_rows);
                            report.float16_inf_count = report
                                .float16_inf_count
                                .saturating_add(summary.float16_inf_count);
                            report.float16_nan_count = report
                                .float16_nan_count
                                .saturating_add(summary.float16_nan_count);
                            report.float16_sat_clips = report
                                .float16_sat_clips
                                .saturating_add(summary.float16_sat_clips);
                            report.updated_hashes.insert(rel, summary.footer_hash);
                        }
                        Err(_) => {
                            report.corrupt_files.push(rel);
                        }
                    }
                }
                Err(_) => {
                    report.corrupt_files.push(rel);
                }
            }
        }
    }

    Ok(report)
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
        assert!(stats1.footer_bytes_read * 20 < stats1.file_bytes);
        assert_eq!(row.coverage_bps, 9_973);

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

    #[test]
    fn dir_scanner_skips_staging_defers_when_locked_and_flags_corrupt_parquet() {
        let root = std::env::temp_dir().join(format!("tf-analytics-dir-{}", Uuid::now_v7()));
        fs::create_dir_all(root.join("_staging")).expect("mkdir staging");
        fs::create_dir_all(root.join("silver")).expect("mkdir silver");
        fs::write(root.join("_staging/half.parquet.tmp"), b"incomplete").expect("tmp");
        fs::write(root.join("silver/corrupt.parquet"), b"not-a-parquet-file").expect("corrupt");

        assert!(matches!(
            scan_lakehouse_directory(&root, &BTreeMap::new(), true),
            Err(AnalyticsError::ScanDeferred(_))
        ));

        let rep = scan_lakehouse_directory(&root, &BTreeMap::new(), false).expect("scan");
        assert_eq!(rep.staging_files_skipped, 1);
        assert_eq!(
            rep.corrupt_files,
            vec!["silver/corrupt.parquet".to_string()]
        );

        let _ = fs::remove_dir_all(&root);
    }
}
