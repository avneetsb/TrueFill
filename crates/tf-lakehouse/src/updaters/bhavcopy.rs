//! Automated updaters #1 (NSE UDiFF CM/FO Bhavcopy), #2 (BSE UDiFF CM/FO Bhavcopy), and
//! #3 (MCX Bhavcopy + tender-period circular JSON) (`tf-p1-f7-t2`).
//!
//! Archives untouched raw exchange bodies to Bronze *before* header validation (`PRE-C13-05`),
//! contains ZERO CAPTCHA/bot-bypass code, routes HTTP `403`/schema drift to Silver closing-bar
//! fallback + C12 `P1` `SCHEMA_DRIFT`, and schedules C11 retries up to `20:30 IST` on `404`.

use std::fs;
use std::path::{Path, PathBuf};

use app_core::{AppError, AppResult};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::http_guard::ExternalHttpOutcome;

/// Expected UDiFF ISO 20022 Bhavcopy CSV column count (`34` columns).
pub const UDIFF_EXPECTED_COLUMNS: usize = 34;
/// Minimum expected NSE Cash Market (CM) rows (`>= 1_800`).
pub const UDIFF_MIN_CM_ROWS: usize = 1_800;
/// Minimum expected NSE F&O rows (`>= 25_000`).
pub const UDIFF_MIN_FO_ROWS: usize = 25_000;

/// Supported Bhavcopy updater source (#1, #2, #3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BhavcopySource {
    /// Updater #1: NSE UDiFF CM/FO Bhavcopy.
    NseUdiff,
    /// Updater #2: BSE UDiFF CM/FO Bhavcopy.
    BseUdiff,
    /// Updater #3: MCX Bhavcopy + tender-period JSON.
    McxJson,
}

/// Parsed EOD Bhavcopy settlement row (exact integer `1e-4` INR prices).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BhavcopySettlementRow {
    /// Exchange symbol.
    pub symbol: String,
    /// Close price in `1e-4` INR.
    pub close_1e4: i64,
    /// Settlement price in `1e-4` INR.
    pub settle_1e4: i64,
    /// Traded volume.
    pub volume: u64,
    /// Open interest.
    pub oi: u64,
}

/// MCX tender-period contract update extracted from Updater #3 JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct McxTenderUpdate {
    /// Commodity symbol (`CRUDEOIL`, `GOLD`, etc.).
    pub symbol: String,
    /// Expiry date (`YYYY-MM-DD`).
    pub expiry_date: NaiveDate,
    /// Tender period start date (`YYYY-MM-DD`).
    pub tender_start_date: NaiveDate,
}

/// Result of running a Bhavcopy updater over raw HTTP outcome + body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BhavcopyOutcome {
    /// Bronze archived and rows parsed cleanly into DB-ready structures.
    Parsed {
        /// Archived untouched Bronze `.zst` path.
        bronze_archive_path: PathBuf,
        /// BLAKE3 digest of the untouched raw exchange body.
        raw_blake3_hex: String,
        /// Parsed settlement rows.
        rows: Vec<BhavcopySettlementRow>,
    },
    /// HTTP `404` before `20:30 IST` — schedule C11 retry without failing the DAG.
    ScheduleC11RetryUntil2030Ist,
    /// HTTP `403` or `PRE-C13-05` header/schema drift — Bronze preserved, zero partial DB writes,
    /// emit C12 `P1` `SCHEMA_DRIFT` and fall back to Silver `LIVE_REAL` closing bars.
    SchemaDriftSilverFallback {
        /// Archived untouched Bronze `.zst` path (preserved even on parse halt!).
        bronze_archive_path: Option<PathBuf>,
        /// Diagnostic reason (`SCHEMA_DRIFT` or `HTTP_403_FORBIDDEN`).
        reason: String,
        /// Emit C12 `P1` alert.
        emit_p1_alert: bool,
    },
}

/// Archive untouched raw HTTP bytes to Bronze *before* any parser executes (`PRE-C13-05`).
pub fn archive_raw_to_bronze_first(
    bronze_root: &Path,
    source: BhavcopySource,
    trade_date: NaiveDate,
    ext: &str,
    raw_bytes: &[u8],
) -> AppResult<(PathBuf, String)> {
    let source_dir = match source {
        BhavcopySource::NseUdiff => "nse_udiff",
        BhavcopySource::BseUdiff => "bse_udiff",
        BhavcopySource::McxJson => "mcx_json",
    };
    let dir = bronze_root
        .join("bronze")
        .join("updaters")
        .join(source_dir)
        .join(format!("date={trade_date}"));
    fs::create_dir_all(&dir)
        .map_err(|e| AppError::Internal(format!("create updater bronze dir failed: {e}")))?;
    let raw_hash = blake3::hash(raw_bytes).to_hex().to_string();
    let compressed = zstd::bulk::compress(raw_bytes, 3)
        .map_err(|e| AppError::Internal(format!("updater bronze zstd compress failed: {e}")))?;
    let path = dir.join(format!("raw_{trade_date}.{ext}.zst"));
    fs::write(&path, compressed)
        .map_err(|e| AppError::Internal(format!("write updater bronze archive failed: {e}")))?;
    Ok((path, raw_hash))
}

/// Parse exact decimal INR string into `1e-4` integer units without `f64` rounding.
pub fn parse_decimal_to_1e4(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let (neg, body) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let (whole_s, frac_s) = body.split_once('.').unwrap_or((body, ""));
    let whole: i64 = whole_s.parse().ok()?;
    let mut frac_val = 0_i64;
    for (idx, b) in frac_s.bytes().take(4).enumerate() {
        if !b.is_ascii_digit() {
            return None;
        }
        let mult = 10_i64.pow((3 - idx) as u32);
        frac_val += i64::from(b - b'0') * mult;
    }
    let abs_val = whole.checked_mul(10_000)?.checked_add(frac_val)?;
    Some(if neg { -abs_val } else { abs_val })
}

/// Process an NSE/BSE UDiFF CSV payload: archives raw bytes to Bronze first, checks exact
/// `34`-column header hash (`expected_header_blake3`), and halts cleanly with zero partial DB
/// writes on any schema drift (`PRE-C13-05`).
#[allow(clippy::too_many_arguments)]
pub fn process_udiff_bhavcopy(
    bronze_root: &Path,
    source: BhavcopySource,
    trade_date: NaiveDate,
    http_outcome: ExternalHttpOutcome,
    raw_csv: &[u8],
    expected_header_blake3: &str,
    min_expected_rows: usize,
) -> AppResult<BhavcopyOutcome> {
    match http_outcome {
        ExternalHttpOutcome::NotYetPublished => {
            return Ok(BhavcopyOutcome::ScheduleC11RetryUntil2030Ist);
        }
        ExternalHttpOutcome::ForbiddenFallback => {
            return Ok(BhavcopyOutcome::SchemaDriftSilverFallback {
                bronze_archive_path: None,
                reason: "HTTP_403_FORBIDDEN: routed directly to Silver LIVE_REAL closing fallback"
                    .to_string(),
                emit_p1_alert: true,
            });
        }
        ExternalHttpOutcome::Ok => {}
        other => {
            return Err(AppError::Unavailable(format!(
                "bhavcopy upstream error: {other:?}"
            )));
        }
    }

    // Archive raw body to Bronze UNCONDITIONALLY BEFORE parsing!
    let (bronze_path, raw_hash) =
        archive_raw_to_bronze_first(bronze_root, source, trade_date, "csv", raw_csv)?;

    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(raw_csv);
    let headers = match rdr.headers() {
        Ok(h) => h.clone(),
        Err(e) => {
            return Ok(BhavcopyOutcome::SchemaDriftSilverFallback {
                bronze_archive_path: Some(bronze_path),
                reason: format!("SCHEMA_DRIFT: malformed CSV header ({e})"),
                emit_p1_alert: true,
            });
        }
    };

    let header_joined = headers.iter().collect::<Vec<_>>().join(",");
    let actual_header_hash = blake3::hash(header_joined.as_bytes()).to_hex().to_string();
    if headers.len() != UDIFF_EXPECTED_COLUMNS || actual_header_hash != expected_header_blake3 {
        return Ok(BhavcopyOutcome::SchemaDriftSilverFallback {
            bronze_archive_path: Some(bronze_path),
            reason: format!(
                "SCHEMA_DRIFT: expected {} UDiFF columns (hash {}), got {} (hash {})",
                UDIFF_EXPECTED_COLUMNS,
                expected_header_blake3,
                headers.len(),
                actual_header_hash
            ),
            emit_p1_alert: true,
        });
    }

    let mut rows = Vec::new();
    for rec in rdr.records() {
        let rec = match rec {
            Ok(r) => r,
            Err(e) => {
                return Ok(BhavcopyOutcome::SchemaDriftSilverFallback {
                    bronze_archive_path: Some(bronze_path),
                    reason: format!("SCHEMA_DRIFT: row parse failed ({e})"),
                    emit_p1_alert: true,
                });
            }
        };
        let symbol = rec.get(7).unwrap_or_default().trim().to_string();
        let close_1e4 = parse_decimal_to_1e4(rec.get(17).unwrap_or_default()).unwrap_or(0);
        let settle_1e4 = parse_decimal_to_1e4(rec.get(19).unwrap_or_default()).unwrap_or(close_1e4);
        let volume = rec
            .get(24)
            .unwrap_or_default()
            .trim()
            .parse::<u64>()
            .unwrap_or(0);
        let oi = rec
            .get(22)
            .unwrap_or_default()
            .trim()
            .parse::<u64>()
            .unwrap_or(0);
        if !symbol.is_empty() && close_1e4 > 0 {
            rows.push(BhavcopySettlementRow {
                symbol,
                close_1e4,
                settle_1e4,
                volume,
                oi,
            });
        }
    }

    if rows.len() < min_expected_rows {
        return Ok(BhavcopyOutcome::SchemaDriftSilverFallback {
            bronze_archive_path: Some(bronze_path),
            reason: format!(
                "SCHEMA_DRIFT: row count {} below floor {}",
                rows.len(),
                min_expected_rows
            ),
            emit_p1_alert: true,
        });
    }

    Ok(BhavcopyOutcome::Parsed {
        bronze_archive_path: bronze_path,
        raw_blake3_hex: raw_hash,
        rows,
    })
}

/// Process MCX Bhavcopy + tender-period JSON response (#3), archiving untouched JSON to Bronze first.
pub fn process_mcx_bhavcopy_json(
    bronze_root: &Path,
    trade_date: NaiveDate,
    raw_json: &[u8],
) -> AppResult<(PathBuf, Vec<McxTenderUpdate>)> {
    let (bronze_path, _) = archive_raw_to_bronze_first(
        bronze_root,
        BhavcopySource::McxJson,
        trade_date,
        "json",
        raw_json,
    )?;
    let parsed: serde_json::Value = serde_json::from_slice(raw_json)
        .map_err(|e| AppError::Validation(format!("mcx bhavcopy json parse error: {e}")))?;
    let mut tenders = Vec::new();
    if let Some(items) = parsed.get("d").and_then(|v| v.as_array()) {
        for item in items {
            let sym = item
                .get("Symbol")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .trim();
            let exp_s = item
                .get("ExpiryDate")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let tender_s = item
                .get("TenderStartDate")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            if let (Ok(expiry_date), Ok(tender_start_date)) = (
                NaiveDate::parse_from_str(exp_s, "%Y-%m-%d"),
                NaiveDate::parse_from_str(tender_s, "%Y-%m-%d"),
            ) && !sym.is_empty()
            {
                tenders.push(McxTenderUpdate {
                    symbol: sym.to_string(),
                    expiry_date,
                    tender_start_date,
                });
            }
        }
    }
    Ok((bronze_path, tenders))
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn canonical_34_udiff_header() -> String {
        (0..UDIFF_EXPECTED_COLUMNS)
            .map(|i| format!("COL_{i:02}"))
            .collect::<Vec<_>>()
            .join(",")
    }

    #[test]
    fn udiff_header_drift_preserves_bronze() {
        let root = std::env::temp_dir().join(format!("tf-bhav-test-{}", Uuid::now_v7()));
        fs::create_dir_all(&root).expect("mkdir");
        let day = NaiveDate::from_ymd_opt(2026, 12, 30).expect("day");

        let expected_hdr = canonical_34_udiff_header();
        let expected_hash = blake3::hash(expected_hdr.as_bytes()).to_hex().to_string();

        // 1. Drifted 33-column header -> halts parser with zero DB writes, emits P1, AND preserves raw Bronze!
        let drifted_csv = b"BAD_COL_0,BAD_COL_1\nRELIANCE,2450.00\n";
        let drift_out = process_udiff_bhavcopy(
            &root,
            BhavcopySource::NseUdiff,
            day,
            ExternalHttpOutcome::Ok,
            drifted_csv,
            &expected_hash,
            1,
        )
        .expect("drift handled gracefully");
        match drift_out {
            BhavcopyOutcome::SchemaDriftSilverFallback {
                bronze_archive_path,
                reason,
                emit_p1_alert,
            } => {
                assert!(emit_p1_alert);
                assert!(reason.contains("SCHEMA_DRIFT"));
                let p = bronze_archive_path.expect("bronze MUST be preserved before parse");
                assert!(p.exists());
                let raw_back = zstd::bulk::decompress(&fs::read(&p).expect("read"), 4096)
                    .expect("decompress bronze");
                assert_eq!(raw_back, drifted_csv);
            }
            other => {
                assert!(
                    matches!(other, BhavcopyOutcome::SchemaDriftSilverFallback { .. }),
                    "expected drift fallback"
                );
            }
        }

        // 2. HTTP 403 routes to Silver fallback + P1 alert without CAPTCHA bypass; HTTP 404 schedules retry.
        assert!(matches!(
            process_udiff_bhavcopy(
                &root,
                BhavcopySource::BseUdiff,
                day,
                ExternalHttpOutcome::ForbiddenFallback,
                b"",
                &expected_hash,
                1
            )
            .expect("403"),
            BhavcopyOutcome::SchemaDriftSilverFallback {
                emit_p1_alert: true,
                ..
            }
        ));
        assert_eq!(
            process_udiff_bhavcopy(
                &root,
                BhavcopySource::NseUdiff,
                day,
                ExternalHttpOutcome::NotYetPublished,
                b"",
                &expected_hash,
                1
            )
            .expect("404"),
            BhavcopyOutcome::ScheduleC11RetryUntil2030Ist
        );

        // 3. Valid 34-column UDiFF CSV parses exact integer 1e-4 close & settle prices.
        let mut row_cols = vec!["0"; UDIFF_EXPECTED_COLUMNS];
        row_cols[7] = "RELIANCE";
        row_cols[17] = "2450.25";
        row_cols[19] = "2451.00";
        row_cols[22] = "120000";
        row_cols[24] = "500000";
        let valid_csv = format!("{expected_hdr}\n{}\n", row_cols.join(","));
        let ok_out = process_udiff_bhavcopy(
            &root,
            BhavcopySource::NseUdiff,
            day,
            ExternalHttpOutcome::Ok,
            valid_csv.as_bytes(),
            &expected_hash,
            1,
        )
        .expect("valid parse");
        if let BhavcopyOutcome::Parsed { rows, .. } = ok_out {
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].symbol, "RELIANCE");
            assert_eq!(rows[0].close_1e4, 24_502_500);
            assert_eq!(rows[0].settle_1e4, 24_510_000);
        } else {
            assert!(matches!(ok_out, BhavcopyOutcome::Parsed { .. }));
        }

        // 4. MCX JSON tender-period extraction archives Bronze first.
        let mcx_json = br#"{"d":[{"Symbol":"CRUDEOIL","ExpiryDate":"2027-01-19","TenderStartDate":"2027-01-14"}]}"#;
        let (mcx_bronze, tenders) =
            process_mcx_bhavcopy_json(&root, day, mcx_json).expect("mcx parse");
        assert!(mcx_bronze.exists());
        assert_eq!(tenders.len(), 1);
        assert_eq!(tenders[0].symbol, "CRUDEOIL");

        let _ = fs::remove_dir_all(&root);
    }
}
