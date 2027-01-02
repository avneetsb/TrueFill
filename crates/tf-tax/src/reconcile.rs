//! Broker tradebook & contract-note CSV importer (`Dhan`, `Zerodha`, `Fyers`, and normalized
//! generic schema), SHA-256 deduplication, and `> ₹1.00` (`> 100 paise`) discrepancy detection
//! (`tf-p4-f6-t5`, `ARCH-09` 100% float-free).

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

use crate::fifo::{BrokerSegment, LiveFillInput, LiveFillOnly, TaxBrokerId, TaxSide};
use crate::math::{
    TaxMathError, fy_label_from_ist_date, is_valid_indian_isin, parse_inr_to_1e4,
    parse_inr_to_paise, value_paise_from_price_1e4,
};

/// Route body-limit S4 override for `POST /api/v1/tax/fy/{fy_label}/import-csv` (`50 MiB`).
pub const MAX_CSV_IMPORT_BYTES: usize = 50 * 1024 * 1024;

/// Statutory rounding / discrepancy threshold (`₹1.00 = 100` paise).
pub const DIFF_THRESHOLD_PAISE: i64 = 100;

/// Supported broker tradebook CSV schemas (AngelOne & Upstox permanently pruned).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BrokerCsvFormat {
    /// DhanHQ tradebook export (`broker_id = 1`).
    Dhan,
    /// Zerodha Console tradebook export (`broker_id = 2`).
    Zerodha,
    /// Fyers tradebook export (`broker_id = 3`).
    Fyers,
    /// TrueFill canonical normalized CSV schema.
    Normalized,
}

/// Discrepancy kind matching `m0019` `tax_recon_diffs.diff_kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReconDiffKind {
    /// Trade present in broker CSV but absent in TrueFill live OMS books.
    MissingInTruefill,
    /// Trade present in TrueFill live OMS books but absent in broker CSV.
    MissingInBroker,
    /// Execution amount or charges diverge by `abs(delta_paise) > 100` (`> ₹1.00`).
    AmountDiffGt1Inr,
    /// Disposal exceeded open FIFO lots (no opening buy lot).
    MissingOpeningLot,
    /// Corporate-action ratio/cost mismatch.
    CorpActionMismatch,
}

/// One reconciliation exception row (`m0019` `tax_recon_diffs`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaxReconDiff {
    /// Unique diff UUID.
    pub diff_id: Uuid,
    /// Owning PAN entity UUID.
    pub pan_entity_id: Uuid,
    /// Target FY label (`"FY2024-25"`).
    pub fy_label: String,
    /// Broker id (`1`, `2`, `3`).
    pub broker_id: TaxBrokerId,
    /// Diff classification.
    pub diff_kind: ReconDiffKind,
    /// Signed discrepancy amount in paise (`broker - truefill`).
    pub delta_paise: i64,
    /// Structured explanation JSON.
    pub details_json: serde_json::Value,
    /// True once operator has reviewed and resolved this diff.
    pub resolved: bool,
}

/// Full integer-paise charge breakdown captured during broker CSV import for side-by-side diffs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChargeBreakdownSnapshot {
    /// Brokerage fee (paise).
    pub brokerage_paise: i64,
    /// STT or CTT paid (paise).
    pub stt_ctt_paise: i64,
    /// Exchange transaction charges (paise).
    pub exchange_txn_paise: i64,
    /// SEBI turnover fee (paise).
    pub sebi_fee_paise: i64,
    /// Stamp duty (paise).
    pub stamp_duty_paise: i64,
    /// Investor Protection Fund Trust levy (paise).
    pub ipft_paise: i64,
    /// Depository participant charges (paise).
    pub dp_charges_paise: i64,
    /// GST on brokerage/exchange/SEBI charges (paise).
    pub gst_paise: i64,
}

impl ChargeBreakdownSnapshot {
    /// Sum of deductible Schedule CG transfer charges (strictly excludes STT/CTT).
    #[must_use]
    pub const fn total_excl_stt_paise(&self) -> i64 {
        self.brokerage_paise
            .saturating_add(self.exchange_txn_paise)
            .saturating_add(self.sebi_fee_paise)
            .saturating_add(self.stamp_duty_paise)
            .saturating_add(self.ipft_paise)
            .saturating_add(self.dp_charges_paise)
            .saturating_add(self.gst_paise)
    }
}

/// Preview statistics returned by [`preview_broker_csv`] without mutating ledger state.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvPreviewReport {
    /// Total valid trade rows parsed.
    pub fills_found: usize,
    /// Total brokerage across parsed rows (paise).
    pub brokerage_paise: i64,
    /// Total STT/CTT across parsed rows (paise).
    pub stt_paise: i64,
    /// Count of rows matching an existing `dedup_sha256`.
    pub duplicates: usize,
    /// Count of invalid/malformed rows encountered.
    pub invalid_rows: usize,
    /// First error reason if any row failed validation.
    pub first_error: Option<String>,
}

/// Normalized imported row with deterministic `dedup_sha256` digest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedTradeRow {
    /// Validated live fill ready for FIFO or Business PnL ingestion.
    pub fill: LiveFillOnly,
    /// Exchange trade identifier.
    pub exchange_trade_id: String,
    /// Exchange order identifier.
    pub order_id: String,
    /// Financial year label derived from `trade_date_ist`.
    pub fy_label: String,
    /// Deterministic SHA-256 deduplication key (`m0019` `dedup_sha256 UNIQUE`).
    pub dedup_sha256: [u8; 32],
    /// Gross execution value in paise (`qty * price_1e4 / 100`).
    pub gross_value_paise: i64,
    /// Full parsed charge component snapshot (exact integer paise).
    #[serde(default)]
    pub charges: ChargeBreakdownSnapshot,
}

/// Result summary returned by `import_broker_csv` and `POST /api/v1/tax/fy/{fy_label}/import-csv`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvImportReport {
    /// Count of newly inserted unique fills.
    pub inserted: usize,
    /// Count of duplicate fills skipped by `dedup_sha256`.
    pub skipped_duplicates: usize,
    /// Count of newly detected discrepancies (`abs(delta_paise) > 100`).
    pub new_diffs: usize,
    /// Parsed unique rows inserted during this call.
    pub imported_rows: Vec<ImportedTradeRow>,
    /// Newly emitted reconciliation diffs.
    pub diffs: Vec<TaxReconDiff>,
}

/// Errors raised when importing or validating broker tradebook CSV payloads.
#[derive(Debug, Error)]
pub enum CsvImportError {
    /// Payload exceeded the `50 MiB` S4 body cap.
    #[error("ERR_PAYLOAD_TOO_LARGE: CSV payload {size} bytes exceeds {limit} bytes")]
    PayloadTooLarge {
        /// Observed payload size.
        size: usize,
        /// Hard limit (`50 MiB`).
        limit: usize,
    },
    /// CSV syntax error.
    #[error("CSV parse error: {0}")]
    Csv(#[from] csv::Error),
    /// Row failed schema, ISIN, date, or side validation.
    #[error("CSV row {row_num} validation error: {message}")]
    InvalidRow {
        /// 1-based data row number.
        row_num: usize,
        /// Reason.
        message: String,
    },
    /// Exact integer money parse failure.
    #[error(transparent)]
    Math(#[from] TaxMathError),
}

/// Computes deterministic `dedup_sha256` over canonical trade identity fields.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn compute_trade_dedup_sha256(
    pan_entity_id: Uuid,
    broker_id: TaxBrokerId,
    exchange_trade_id: &str,
    order_id: &str,
    side: TaxSide,
    qty: i64,
    price_1e4: i64,
    trade_date_ist: NaiveDate,
) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(pan_entity_id.as_bytes());
    h.update([broker_id.as_u8()]);
    h.update(exchange_trade_id.trim().as_bytes());
    h.update(b"|");
    h.update(order_id.trim().as_bytes());
    h.update(b"|");
    h.update(match side {
        TaxSide::Buy => b"BUY" as &[u8],
        TaxSide::Sell => b"SELL" as &[u8],
    });
    h.update(b"|");
    h.update(qty.to_le_bytes());
    h.update(price_1e4.to_le_bytes());
    h.update(trade_date_ist.to_string().as_bytes());
    h.finalize().into()
}

/// Derives a collision-resistant deterministic UUID from the first 16 bytes of a SHA-256 digest.
#[must_use]
pub fn deterministic_uuid_from_sha256(digest: &[u8; 32]) -> Uuid {
    let mut b = [0_u8; 16];
    b.copy_from_slice(&digest[..16]);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    Uuid::from_bytes(b)
}

/// Derives a deterministic reconciliation diff UUID keyed on `(pan_entity_id, fy_label, key, kind)`.
#[must_use]
pub fn deterministic_diff_uuid(
    pan_entity_id: Uuid,
    fy_label: &str,
    trade_or_isin_key: &str,
    diff_kind: ReconDiffKind,
) -> Uuid {
    let mut h = Sha256::new();
    h.update(b"TF_TAX_DIFF_ID_V1|");
    h.update(pan_entity_id.as_bytes());
    h.update(b"|");
    h.update(fy_label.as_bytes());
    h.update(b"|");
    h.update(trade_or_isin_key.as_bytes());
    h.update(b"|");
    h.update(format!("{diff_kind:?}").as_bytes());
    let digest: [u8; 32] = h.finalize().into();
    deterministic_uuid_from_sha256(&digest)
}

/// Parses and previews a broker tradebook CSV without mutating existing hashes or state.
///
/// # Errors
/// Returns [`CsvImportError::PayloadTooLarge`] or [`CsvImportError::Csv`] if the header/body
/// cannot be read.
pub fn preview_broker_csv(
    csv_bytes: &[u8],
    format: BrokerCsvFormat,
    pan_entity_id: Uuid,
    target_fy_label: &str,
    existing_dedup_hashes: &BTreeSet<[u8; 32]>,
) -> Result<CsvPreviewReport, CsvImportError> {
    if csv_bytes.len() > MAX_CSV_IMPORT_BYTES {
        return Err(CsvImportError::PayloadTooLarge {
            size: csv_bytes.len(),
            limit: MAX_CSV_IMPORT_BYTES,
        });
    }
    let mut temp_hashes = existing_dedup_hashes.clone();
    let empty_gross = BTreeMap::new();
    match import_broker_csv(
        csv_bytes,
        format,
        pan_entity_id,
        target_fy_label,
        &mut temp_hashes,
        &empty_gross,
    ) {
        Ok(report) => {
            let mut brokerage_paise = 0_i64;
            let mut stt_paise = 0_i64;
            for r in &report.imported_rows {
                brokerage_paise = brokerage_paise.saturating_add(r.charges.brokerage_paise);
                stt_paise = stt_paise.saturating_add(r.charges.stt_ctt_paise);
            }
            Ok(CsvPreviewReport {
                fills_found: report.inserted,
                brokerage_paise,
                stt_paise,
                duplicates: report.skipped_duplicates,
                invalid_rows: 0,
                first_error: None,
            })
        }
        Err(CsvImportError::PayloadTooLarge { size, limit }) => {
            Err(CsvImportError::PayloadTooLarge { size, limit })
        }
        Err(e) => Ok(CsvPreviewReport {
            fills_found: 0,
            brokerage_paise: 0,
            stt_paise: 0,
            duplicates: 0,
            invalid_rows: 1,
            first_error: Some(e.to_string()),
        }),
    }
}

/// Parses a broker tradebook CSV payload (`<= 50 MiB`), deduplicates by `dedup_sha256`, validates
/// ISINs (`^IN[A-Z0-9]{10}$` for `EQ_DELIVERY`), and reconciles against existing TrueFill live
/// fills keyed by `exchange_trade_id -> gross_value_paise` flagging any `abs(delta_paise) > 100`.
///
/// # Errors
/// Returns [`CsvImportError`] on oversized payloads, invalid CSV syntax, or invalid ISIN/fields.
pub fn import_broker_csv(
    csv_bytes: &[u8],
    format: BrokerCsvFormat,
    pan_entity_id: Uuid,
    target_fy_label: &str,
    existing_dedup_hashes: &mut BTreeSet<[u8; 32]>,
    existing_truefill_gross_by_trade_id: &BTreeMap<String, i64>,
) -> Result<CsvImportReport, CsvImportError> {
    if csv_bytes.len() > MAX_CSV_IMPORT_BYTES {
        return Err(CsvImportError::PayloadTooLarge {
            size: csv_bytes.len(),
            limit: MAX_CSV_IMPORT_BYTES,
        });
    }

    let mut rdr = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .flexible(true)
        .from_reader(csv_bytes);
    let headers: Vec<String> = rdr
        .headers()?
        .iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();

    let mut report = CsvImportReport::default();
    let mut seq = 1_i64;

    for (idx, rec_res) in rdr.records().enumerate() {
        let row_num = idx + 1;
        let rec = rec_res?;
        let get = |names: &[&str]| -> Option<String> {
            for &name in names {
                if let Some(pos) = headers.iter().position(|h| h == name)
                    && let Some(val) = rec.get(pos)
                {
                    let trimmed = val.trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_owned());
                    }
                }
            }
            None
        };

        let broker_id = match format {
            BrokerCsvFormat::Dhan => TaxBrokerId::Dhan,
            BrokerCsvFormat::Zerodha => TaxBrokerId::Zerodha,
            BrokerCsvFormat::Fyers => TaxBrokerId::Fyers,
            BrokerCsvFormat::Normalized => {
                let raw = get(&["broker_id", "broker"]).unwrap_or_else(|| "1".to_owned());
                parse_broker_id(&raw).ok_or_else(|| CsvImportError::InvalidRow {
                    row_num,
                    message: format!(
                        "unsupported broker '{raw}' (only Dhan=1, Zerodha=2, Fyers=3)"
                    ),
                })?
            }
        };

        let symbol =
            get(&["symbol", "instrument_id", "tradingsymbol", "scrip"]).ok_or_else(|| {
                CsvImportError::InvalidRow {
                    row_num,
                    message: "missing symbol".to_owned(),
                }
            })?;

        let raw_seg =
            get(&["segment", "product", "series"]).unwrap_or_else(|| "EQ_DELIVERY".to_owned());
        let segment = parse_segment(&raw_seg);

        let isin = get(&["isin"]);
        if segment == BrokerSegment::EqDelivery {
            let ok = isin.as_deref().is_some_and(is_valid_indian_isin);
            if !ok {
                return Err(CsvImportError::InvalidRow {
                    row_num,
                    message: format!("invalid Indian ISIN {isin:?} for EQ_DELIVERY"),
                });
            }
        }

        let raw_side = get(&["side", "trade_type", "buy_sell", "type"]).ok_or_else(|| {
            CsvImportError::InvalidRow {
                row_num,
                message: "missing side".to_owned(),
            }
        })?;
        let side = match raw_side.to_ascii_uppercase().as_str() {
            "BUY" | "B" => TaxSide::Buy,
            "SELL" | "S" => TaxSide::Sell,
            other => {
                return Err(CsvImportError::InvalidRow {
                    row_num,
                    message: format!("invalid side '{other}'"),
                });
            }
        };

        let qty_str = get(&["qty", "quantity"]).ok_or_else(|| CsvImportError::InvalidRow {
            row_num,
            message: "missing quantity".to_owned(),
        })?;
        let qty: i64 =
            qty_str
                .replace(',', "")
                .parse()
                .map_err(|_| CsvImportError::InvalidRow {
                    row_num,
                    message: format!("invalid quantity '{qty_str}'"),
                })?;
        if qty <= 0 {
            return Err(CsvImportError::InvalidRow {
                row_num,
                message: format!("quantity must be > 0, got {qty}"),
            });
        }

        let price_str = get(&["price", "trade_price", "avg_price"]).ok_or_else(|| {
            CsvImportError::InvalidRow {
                row_num,
                message: "missing price".to_owned(),
            }
        })?;
        let price_1e4 = parse_inr_to_1e4(&price_str)?;

        let date_str = get(&["trade_date", "date", "order_execution_time"]).ok_or_else(|| {
            CsvImportError::InvalidRow {
                row_num,
                message: "missing trade_date".to_owned(),
            }
        })?;
        let trade_date_ist =
            parse_ist_date(&date_str).ok_or_else(|| CsvImportError::InvalidRow {
                row_num,
                message: format!("invalid trade_date '{date_str}'"),
            })?;
        let fy_label = fy_label_from_ist_date(trade_date_ist);

        let exchange_trade_id = get(&["trade_id", "exchange_trade_id", "exec_id"])
            .unwrap_or_else(|| format!("CSV-{row_num}"));
        let order_id =
            get(&["order_id", "exchange_order_id"]).unwrap_or_else(|| format!("ORD-{row_num}"));

        let brokerage_paise = match get(&["brokerage"]) {
            Some(v) => parse_inr_to_paise(&v)?,
            None => 0,
        };
        let explicit_charges_excl_stt = match get(&["charges_excl_stt"]) {
            Some(v) => Some(parse_inr_to_paise(&v)?),
            None => None,
        };
        let exchange_txn_paise = match get(&["exchange_txn", "exchange_charges"]) {
            Some(v) => parse_inr_to_paise(&v)?,
            None => 0,
        };
        let sebi_fee_paise = match get(&["sebi_fee", "sebi_charges"]) {
            Some(v) => parse_inr_to_paise(&v)?,
            None => 0,
        };
        let stamp_duty_paise = match get(&["stamp_duty"]) {
            Some(v) => parse_inr_to_paise(&v)?,
            None => 0,
        };
        let ipft_paise = match get(&["ipft"]) {
            Some(v) => parse_inr_to_paise(&v)?,
            None => 0,
        };
        let dp_charges_paise = match get(&["dp_charges"]) {
            Some(v) => parse_inr_to_paise(&v)?,
            None => 0,
        };
        let gst_paise = match get(&["gst"]) {
            Some(v) => parse_inr_to_paise(&v)?,
            None => 0,
        };
        let stt_paise = match get(&["stt", "stt_ctt"]) {
            Some(v) => parse_inr_to_paise(&v)?,
            None => 0,
        };
        let fmv_2018_01_31_1e4 = match get(&["fmv_2018_01_31", "fmv_31jan2018"]) {
            Some(v) => Some(parse_inr_to_1e4(&v)?),
            None => None,
        };
        let charges = ChargeBreakdownSnapshot {
            brokerage_paise,
            stt_ctt_paise: stt_paise,
            exchange_txn_paise,
            sebi_fee_paise,
            stamp_duty_paise,
            ipft_paise,
            dp_charges_paise,
            gst_paise,
        };
        let transfer_exp_excl_stt_paise =
            explicit_charges_excl_stt.unwrap_or_else(|| charges.total_excl_stt_paise());

        let dedup_sha256 = compute_trade_dedup_sha256(
            pan_entity_id,
            broker_id,
            &exchange_trade_id,
            &order_id,
            side,
            qty,
            price_1e4,
            trade_date_ist,
        );
        if !existing_dedup_hashes.insert(dedup_sha256) {
            report.skipped_duplicates += 1;
            continue;
        }

        let gross_value_paise = value_paise_from_price_1e4(qty, price_1e4)?;
        let trade_ts_utc_secs = trade_date_ist
            .and_hms_opt(6, 0, 0)
            .map_or(0, |dt| dt.and_utc().timestamp());

        let tax_fill_id = deterministic_uuid_from_sha256(&dedup_sha256);
        let fill = LiveFillOnly::try_new(LiveFillInput {
            tax_fill_id,
            fill_seq: seq,
            pan_entity_id,
            mode: "LIVE".to_owned(),
            is_virtual_netting: false,
            broker_id,
            segment,
            instrument_id: symbol.clone(),
            isin,
            side,
            qty,
            price_1e4,
            transfer_exp_excl_stt_paise,
            stt_paise,
            trade_date_ist,
            trade_ts_utc_secs,
            fmv_2018_01_31_1e4,
        })
        .map_err(|e| CsvImportError::InvalidRow {
            row_num,
            message: e.to_string(),
        })?;
        seq += 1;

        // Reconcile against TrueFill live OMS gross value (> ₹1.00 = > 100 paise flags AMOUNT_DIFF_GT_1INR).
        if let Some(&tf_gross) = existing_truefill_gross_by_trade_id.get(&exchange_trade_id) {
            let delta = gross_value_paise.saturating_sub(tf_gross);
            if delta.abs() > DIFF_THRESHOLD_PAISE {
                report.new_diffs += 1;
                let eff_fy = if target_fy_label.is_empty() {
                    fy_label.clone()
                } else {
                    target_fy_label.to_owned()
                };
                report.diffs.push(TaxReconDiff {
                    diff_id: deterministic_diff_uuid(
                        pan_entity_id,
                        &eff_fy,
                        &exchange_trade_id,
                        ReconDiffKind::AmountDiffGt1Inr,
                    ),
                    pan_entity_id,
                    fy_label: eff_fy,
                    broker_id,
                    diff_kind: ReconDiffKind::AmountDiffGt1Inr,
                    delta_paise: delta,
                    details_json: serde_json::json!({
                        "exchange_trade_id": exchange_trade_id,
                        "symbol": symbol,
                        "broker_gross_paise": gross_value_paise,
                        "truefill_gross_paise": tf_gross,
                        "delta_paise": delta,
                        "broker_charges": {
                            "brokerage_paise": charges.brokerage_paise,
                            "stt_ctt_paise": charges.stt_ctt_paise,
                            "exchange_txn_paise": charges.exchange_txn_paise,
                            "sebi_fee_paise": charges.sebi_fee_paise,
                            "stamp_duty_paise": charges.stamp_duty_paise,
                            "ipft_paise": charges.ipft_paise,
                            "dp_charges_paise": charges.dp_charges_paise,
                            "gst_paise": charges.gst_paise
                        }
                    }),
                    resolved: false,
                });
            }
        }

        report.inserted += 1;
        report.imported_rows.push(ImportedTradeRow {
            fill,
            exchange_trade_id,
            order_id,
            fy_label,
            dedup_sha256,
            gross_value_paise,
            charges,
        });
    }

    Ok(report)
}

fn parse_broker_id(raw: &str) -> Option<TaxBrokerId> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "1" | "DHAN" | "DHANHQ" => Some(TaxBrokerId::Dhan),
        "2" | "ZERODHA" | "KITE" => Some(TaxBrokerId::Zerodha),
        "3" | "FYERS" => Some(TaxBrokerId::Fyers),
        _ => None,
    }
}

fn parse_segment(raw: &str) -> BrokerSegment {
    match raw.trim().to_ascii_uppercase().as_str() {
        "EQ_INTRADAY" | "MIS" | "INTRADAY" => BrokerSegment::EqIntraday,
        "FO_FUT" | "NFO_FUT" | "FUT" => BrokerSegment::FoFut,
        "FO_OPT" | "NFO_OPT" | "OPT" | "FO" => BrokerSegment::FoOpt,
        "MCX_FUT" => BrokerSegment::McxFut,
        "MCX_OPT" => BrokerSegment::McxOpt,
        _ => BrokerSegment::EqDelivery,
    }
}

fn parse_ist_date(raw: &str) -> Option<NaiveDate> {
    let trimmed = raw.trim();
    let date_part = trimmed.split(['T', ' ']).next().unwrap_or(trimmed);
    NaiveDate::parse_from_str(date_part, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(date_part, "%d-%m-%Y"))
        .or_else(|_| NaiveDate::parse_from_str(date_part, "%d/%m/%Y"))
        .ok()
}
