//! Parameterized PostgreSQL 17 repository backing Indian ITR Tax tables (`m0019` + hardening).
//!
//! Strictly float-free (`ARCH-09`), zero raw PAN persistence (`SCRUB-08`), zero string-interpolated
//! SQL, and enforces `mode = 'LIVE'` + `is_virtual_netting = FALSE` on every fill write.

use app_core::{AppError, AppResult};
use app_pools::DbPool;
use chrono::{DateTime, NaiveDate, Utc};
use sea_orm::{ConnectionTrait, DatabaseBackend, Statement, Value};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::ais_tis_recon::AisTisReconReport;
use crate::business::BusinessExpense;
use crate::entity_partition::{DEFAULT_ENTITY_CODE, EntityType, TaxEntityProfile};
use crate::fifo::{BrokerSegment, LiveFillInput, LiveFillOnly, TaxBrokerId, TaxSide};
use crate::math::{TaxRegime, value_paise_from_price_1e4};
use crate::reconcile::{ChargeBreakdownSnapshot, ReconDiffKind, TaxReconDiff};
use crate::setoff::{LossCarryForwardBucket, LossHead};

/// Default deterministic UUID for the single-operator `PRIMARY` entity.
pub const DEFAULT_PRIMARY_ENTITY_UUID: Uuid =
    Uuid::from_u128(0x0195_0000_0000_7000_8000_0000_0000_0001);

/// Hydrated entity row from `tax_entities`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbTaxEntity {
    /// Primary UUID.
    pub pan_entity_id: Uuid,
    /// Entity partition code (`PRIMARY`, `HUF_FAMILY`, ...).
    pub entity_code: String,
    /// Friendly display label.
    pub display_label: String,
    /// Masked PAN (`ABCDE****F`).
    pub masked_pan: String,
    /// Salted/canonical PAN SHA-256 hash.
    pub pan_hash: Vec<u8>,
    /// OpenBao KVv2 secret reference path.
    pub openbao_secret_ref: String,
    /// Entity type (`INDIVIDUAL` or `HUF`).
    pub entity_type: EntityType,
    /// Default income tax regime.
    pub default_tax_regime: TaxRegime,
    /// Whether CA confirmed trader-vs-investor profile.
    pub ca_profile_confirmed_at: Option<DateTime<Utc>>,
    /// Whether operator opted out of Sec 44AD in prior 5 FYs.
    pub opted_out_44ad_prior_5y: bool,
    /// Taxpayer surcharge slab in bps (`0..=3700`; equity CG caps at `1500`).
    pub taxpayer_surcharge_slab_bps: u16,
}

/// Persisted advance tax Challan 280 row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbAdvanceChallan {
    /// Primary UUID.
    pub challan_id: Uuid,
    /// Owning entity UUID.
    pub pan_entity_id: Uuid,
    /// Target FY label.
    pub fy_label: String,
    /// Quarter (`1..=4`, or `5` for post-Mar-15 CG proviso payment by Mar 31).
    pub quarter: u8,
    /// Paid amount in paise (`> 0`).
    pub amount_paise: i64,
    /// Payment date (IST).
    pub paid_date_ist: NaiveDate,
    /// Bank BSR code.
    pub bsr_code: String,
    /// Challan 280 serial number.
    pub challan_serial_no: String,
    /// Receipt SHA-256 digest.
    pub receipt_sha256: String,
    /// Notes.
    pub notes: String,
}

/// Persisted FY settings row from `tax_fy_settings`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbTaxFySettings {
    /// Owning entity UUID.
    pub pan_entity_id: Uuid,
    /// Target FY label.
    pub fy_label: String,
    /// Legacy pre-2022 ICAI options sale-premium toggle.
    pub icai_legacy_opt_prem: bool,
    /// Optional regime override for this FY.
    pub tax_regime_override: Option<TaxRegime>,
    /// Optional manual other slab income (paise).
    pub other_slab_income_paise: i64,
    /// True iff return filed/planned on or before Sec 139(1) due date.
    pub filed_within_sec_139_1: bool,
    /// Digital transaction percentage in bps (`10000 = 100.00%`).
    pub digital_txn_pct_bps: i32,
    /// Monthly contract-note coverage JSON map (`{"zerodha": 12, "dhan": 12, "fyers": 10}`).
    pub contract_notes_months_json: serde_json::Value,
}

impl Default for DbTaxFySettings {
    fn default() -> Self {
        Self {
            pan_entity_id: DEFAULT_PRIMARY_ENTITY_UUID,
            fy_label: "FY2025-26".to_owned(),
            icai_legacy_opt_prem: false,
            tax_regime_override: None,
            other_slab_income_paise: 0,
            filed_within_sec_139_1: true,
            digital_txn_pct_bps: 10_000,
            contract_notes_months_json: serde_json::json!({}),
        }
    }
}

/// Persisted locked/superseded snapshot row from `tax_fy_snapshots`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbTaxFySnapshot {
    /// Snapshot UUID.
    pub snapshot_id: Uuid,
    /// Owning entity UUID.
    pub pan_entity_id: Uuid,
    /// FY label.
    pub fy_label: String,
    /// Monotonic version number (`>= 1`).
    pub version_num: u32,
    /// State (`LOCKED` or `SUPERSEDED_BY_AMENDMENT`).
    pub state: String,
    /// Sealed summary JSON.
    pub summary_json: serde_json::Value,
    /// Sealed SHA-256 manifest hex digest.
    pub export_manifest_sha256: String,
    /// Audit UUID for TOTP approval.
    pub locked_by_totp_audit_id: Uuid,
    /// Optional ITR-3 acknowledgement number.
    pub itr_ack_number: Option<String>,
    /// Optional amendment justification.
    pub amendment_reason: Option<String>,
    /// Sealed ZIP byte size.
    pub pack_size_bytes: i64,
    /// Lock timestamp (UTC).
    pub locked_at: DateTime<Utc>,
}

/// Persisted business expense row including metadata (`vendor_name`, `invoice_ref`, `status`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbBusinessExpense {
    /// Primary UUID.
    pub expense_id: Uuid,
    /// Owning entity UUID.
    pub pan_entity_id: Uuid,
    /// FY label.
    pub fy_label: String,
    /// Underlying expense fields.
    pub expense: BusinessExpense,
    /// Vendor label.
    pub vendor_name: String,
    /// Invoice reference string.
    pub invoice_ref: String,
    /// Status (`DRAFT` or `POSTED`).
    pub status: String,
}

/// Persisted reconciliation diff row including resolution action metadata.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbTaxReconDiff {
    /// Base reconciliation diff.
    pub diff: TaxReconDiff,
    /// Resolution action (`ACCEPT_BROKER`, `KEEP_TRUEFILL`, `MARK_REVIEWED`, `REIMPORTED`, `OPENING_LOT_ADDED`).
    pub resolution_action: Option<String>,
    /// Operator audit note.
    pub resolved_by_note: Option<String>,
    /// Timestamp resolved.
    pub resolved_at: Option<DateTime<Utc>>,
}

/// Parameterized PostgreSQL repository for Indian ITR Tax tables.
#[derive(Clone)]
pub struct TaxPgRepository {
    db: DbPool,
}

impl TaxPgRepository {
    /// Constructs a repository backed by the centralized `app_pools::DbPool`.
    #[must_use]
    pub const fn new(db: DbPool) -> Self {
        Self { db }
    }

    fn backend(&self) -> DatabaseBackend {
        self.db.conn().get_database_backend()
    }

    /// Idempotently ensures the default `PRIMARY` masked tax entity exists.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] if the query fails.
    pub async fn ensure_default_primary_entity(&self) -> AppResult<DbTaxEntity> {
        let mut h = Sha256::new();
        h.update(b"TRUEFILL_DEFAULT_PRIMARY_ENTITY_PLACEHOLDER_HASH_V1");
        let pan_hash: Vec<u8> = h.finalize().to_vec();
        let sql = "INSERT INTO tax_entities \
            (pan_entity_id, display_label, pan_hash, entity_type, default_tax_regime, entity_code, masked_pan, openbao_secret_ref, opted_out_44ad_prior_5y, taxpayer_surcharge_slab_bps) \
            VALUES ($1, $2, $3, 'INDIVIDUAL', 'NEW_115BAC', $4, $5, $6, FALSE, 0) \
            ON CONFLICT (pan_entity_id) DO NOTHING";
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [
                    DEFAULT_PRIMARY_ENTITY_UUID.into(),
                    "Primary Individual".into(),
                    pan_hash.into(),
                    DEFAULT_ENTITY_CODE.into(),
                    "ABCDE****F".into(),
                    "secret/truefill/tax/primary_pan".into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("ensure default tax entity: {e}")))?;

        self.list_entities()
            .await?
            .into_iter()
            .find(|e| e.pan_entity_id == DEFAULT_PRIMARY_ENTITY_UUID)
            .ok_or_else(|| {
                AppError::Database("default PRIMARY tax entity missing after insert".to_owned())
            })
    }

    /// Lists all registered PAN entities (zero raw PANs).
    ///
    /// # Errors
    /// Returns [`AppError::Database`] if the query fails.
    pub async fn list_entities(&self) -> AppResult<Vec<DbTaxEntity>> {
        let sql = "SELECT pan_entity_id, entity_code, display_label, masked_pan, pan_hash, \
                   openbao_secret_ref, entity_type, default_tax_regime, ca_profile_confirmed_at, \
                   opted_out_44ad_prior_5y, taxpayer_surcharge_slab_bps \
                   FROM tax_entities ORDER BY entity_code ASC";
        let rows = self
            .db
            .conn()
            .query_all_raw(Statement::from_string(self.backend(), sql.to_owned()))
            .await
            .map_err(|e| AppError::Database(format!("list tax_entities: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let entity_type_str: String = r.try_get("", "entity_type").unwrap_or_default();
            let regime_str: String = r.try_get("", "default_tax_regime").unwrap_or_default();
            let bps_raw: i32 = r
                .try_get("", "taxpayer_surcharge_slab_bps")
                .unwrap_or(0)
                .clamp(0, 3_700);
            out.push(DbTaxEntity {
                pan_entity_id: r
                    .try_get("", "pan_entity_id")
                    .map_err(|e| AppError::Database(e.to_string()))?,
                entity_code: r
                    .try_get("", "entity_code")
                    .unwrap_or_else(|_| DEFAULT_ENTITY_CODE.to_owned()),
                display_label: r.try_get("", "display_label").unwrap_or_default(),
                masked_pan: r
                    .try_get("", "masked_pan")
                    .unwrap_or_else(|_| "**********".to_owned()),
                pan_hash: r.try_get("", "pan_hash").unwrap_or_default(),
                openbao_secret_ref: r.try_get("", "openbao_secret_ref").unwrap_or_default(),
                entity_type: if entity_type_str == "HUF" {
                    EntityType::Huf
                } else {
                    EntityType::Individual
                },
                default_tax_regime: if regime_str == "OLD" {
                    TaxRegime::Old
                } else {
                    TaxRegime::New115bac
                },
                ca_profile_confirmed_at: r.try_get("", "ca_profile_confirmed_at").ok().flatten(),
                opted_out_44ad_prior_5y: r.try_get("", "opted_out_44ad_prior_5y").unwrap_or(false),
                taxpayer_surcharge_slab_bps: u16::try_from(bps_raw).unwrap_or(0),
            });
        }
        Ok(out)
    }

    /// Inserts a scrubbed [`TaxEntityProfile`] (never accepts raw PAN).
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on insert or constraint error.
    pub async fn insert_entity(&self, p: &TaxEntityProfile) -> AppResult<()> {
        let entity_type_str = match p.entity_type {
            EntityType::Individual => "INDIVIDUAL",
            EntityType::Huf => "HUF",
        };
        let regime_str = match p.default_tax_regime {
            TaxRegime::New115bac => "NEW_115BAC",
            TaxRegime::Old => "OLD",
        };
        let sql = "INSERT INTO tax_entities \
            (pan_entity_id, display_label, pan_hash, entity_type, default_tax_regime, entity_code, masked_pan, openbao_secret_ref) \
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)";
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [
                    p.pan_entity_id.into(),
                    p.display_label.clone().into(),
                    p.pan_hash.to_vec().into(),
                    entity_type_str.into(),
                    regime_str.into(),
                    p.entity_code.clone().into(),
                    p.masked_pan.clone().into(),
                    p.openbao_secret_ref.clone().into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("insert tax_entities: {e}")))?;
        Ok(())
    }

    /// Updates mutable tax-entity preferences.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on update failure.
    pub async fn update_entity_profile(
        &self,
        pan_entity_id: Uuid,
        default_tax_regime: TaxRegime,
        opted_out_44ad_prior_5y: bool,
        taxpayer_surcharge_slab_bps: u16,
        ca_profile_confirmed: bool,
    ) -> AppResult<()> {
        let regime_str = match default_tax_regime {
            TaxRegime::New115bac => "NEW_115BAC",
            TaxRegime::Old => "OLD",
        };
        let sql = "UPDATE tax_entities SET \
            default_tax_regime = $2, \
            opted_out_44ad_prior_5y = $3, \
            taxpayer_surcharge_slab_bps = $4, \
            ca_profile_confirmed_at = CASE WHEN $5 THEN COALESCE(ca_profile_confirmed_at, NOW()) ELSE NULL END \
            WHERE pan_entity_id = $1";
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [
                    pan_entity_id.into(),
                    regime_str.into(),
                    opted_out_44ad_prior_5y.into(),
                    i32::from(taxpayer_surcharge_slab_bps.min(3_700)).into(),
                    ca_profile_confirmed.into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("update tax_entities: {e}")))?;
        Ok(())
    }

    /// Inserts a validated `LIVE`, non-virtual fill idempotently via `ON CONFLICT (dedup_sha256) DO NOTHING`.
    /// Returns `true` iff a new row was inserted.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on SQL failure (including `SQLSTATE 23514` guard violations).
    #[allow(clippy::too_many_arguments)]
    pub async fn insert_live_fill(
        &self,
        fill: &LiveFillOnly,
        source: &str,
        exchange: &str,
        exchange_trade_id: &str,
        order_id: &str,
        fy_label: &str,
        dedup_sha256: &[u8; 32],
        charges: ChargeBreakdownSnapshot,
    ) -> AppResult<bool> {
        let f = fill.inner();
        let seg_str = match f.segment {
            BrokerSegment::EqDelivery => "EQ_DELIVERY",
            BrokerSegment::EqIntraday => "EQ_INTRADAY",
            BrokerSegment::FoFut => "FO_FUT",
            BrokerSegment::FoOpt => "FO_OPT",
            BrokerSegment::McxFut => "MCX_FUT",
            BrokerSegment::McxOpt => "MCX_OPT",
        };
        let side_str = match f.side {
            TaxSide::Buy => "BUY",
            TaxSide::Sell => "SELL",
        };
        let gross_paise = value_paise_from_price_1e4(f.qty, f.price_1e4)
            .map_err(|e| AppError::Validation(e.to_string()))?;
        let ts_utc =
            DateTime::<Utc>::from_timestamp(f.trade_ts_utc_secs, 0).unwrap_or_else(Utc::now);
        let sql = "INSERT INTO tax_trade_fills \
            (tax_fill_id, pan_entity_id, mode, is_virtual_netting, source, broker_id, exchange, segment, \
             instrument_id, isin, entity_id, side, qty, price_1e4, gross_value_paise, brokerage_paise, \
             stt_ctt_paise, exchange_txn_paise, sebi_fee_paise, stamp_duty_paise, ipft_paise, dp_charges_paise, \
             gst_paise, exchange_trade_id, order_id, trade_ts_utc, fy_label, dedup_sha256) \
            VALUES ($1,$2,'LIVE',FALSE,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25,$26) \
            ON CONFLICT (dedup_sha256) DO NOTHING";
        let res = self
            .db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [
                    f.tax_fill_id.into(),
                    f.pan_entity_id.into(),
                    source.into(),
                    i16::from(f.broker_id.as_u8()).into(),
                    exchange.into(),
                    seg_str.into(),
                    f.instrument_id.clone().into(),
                    Value::String(f.isin.clone()),
                    f.pan_entity_id.into(),
                    side_str.into(),
                    f.qty.into(),
                    f.price_1e4.into(),
                    gross_paise.into(),
                    charges.brokerage_paise.into(),
                    charges.stt_ctt_paise.into(),
                    charges.exchange_txn_paise.into(),
                    charges.sebi_fee_paise.into(),
                    charges.stamp_duty_paise.into(),
                    charges.ipft_paise.into(),
                    charges.dp_charges_paise.into(),
                    charges.gst_paise.into(),
                    exchange_trade_id.into(),
                    order_id.into(),
                    ts_utc.into(),
                    fy_label.into(),
                    dedup_sha256.to_vec().into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("insert tax_trade_fills: {e}")))?;
        Ok(res.rows_affected() > 0)
    }

    /// Loads all validated live fills for `pan_entity_id` in chronological FIFO order.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on query failure.
    pub async fn list_fills_for_entity(
        &self,
        pan_entity_id: Uuid,
    ) -> AppResult<
        Vec<(
            LiveFillOnly,
            String,
            String,
            String,
            [u8; 32],
            ChargeBreakdownSnapshot,
        )>,
    > {
        let sql = "SELECT tax_fill_id, fill_seq, pan_entity_id, mode, is_virtual_netting, broker_id, \
                   segment, instrument_id, isin, side, qty, price_1e4, brokerage_paise, stt_ctt_paise, \
                   exchange_txn_paise, sebi_fee_paise, stamp_duty_paise, ipft_paise, dp_charges_paise, \
                   gst_paise, exchange_trade_id, order_id, trade_ts_utc, fy_label, dedup_sha256 \
                   FROM tax_trade_fills WHERE pan_entity_id = $1 \
                   ORDER BY trade_ts_utc ASC, fill_seq ASC";
        let rows = self
            .db
            .conn()
            .query_all_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [pan_entity_id.into()],
            ))
            .await
            .map_err(|e| AppError::Database(format!("list tax_trade_fills: {e}")))?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let broker_raw: i16 = r.try_get("", "broker_id").unwrap_or(0);
            let Ok(broker_u8) = u8::try_from(broker_raw) else {
                continue;
            };
            let Ok(broker_id) = TaxBrokerId::try_from_u8(broker_u8) else {
                continue;
            };
            let seg_s: String = r.try_get("", "segment").unwrap_or_default();
            let segment = match seg_s.as_str() {
                "EQ_INTRADAY" => BrokerSegment::EqIntraday,
                "FO_FUT" => BrokerSegment::FoFut,
                "FO_OPT" => BrokerSegment::FoOpt,
                "MCX_FUT" => BrokerSegment::McxFut,
                "MCX_OPT" => BrokerSegment::McxOpt,
                _ => BrokerSegment::EqDelivery,
            };
            let side_s: String = r.try_get("", "side").unwrap_or_default();
            let side = if side_s == "SELL" {
                TaxSide::Sell
            } else {
                TaxSide::Buy
            };
            let charges = ChargeBreakdownSnapshot {
                brokerage_paise: r.try_get("", "brokerage_paise").unwrap_or(0),
                stt_ctt_paise: r.try_get("", "stt_ctt_paise").unwrap_or(0),
                exchange_txn_paise: r.try_get("", "exchange_txn_paise").unwrap_or(0),
                sebi_fee_paise: r.try_get("", "sebi_fee_paise").unwrap_or(0),
                stamp_duty_paise: r.try_get("", "stamp_duty_paise").unwrap_or(0),
                ipft_paise: r.try_get("", "ipft_paise").unwrap_or(0),
                dp_charges_paise: r.try_get("", "dp_charges_paise").unwrap_or(0),
                gst_paise: r.try_get("", "gst_paise").unwrap_or(0),
            };
            let ts: DateTime<Utc> = r.try_get("", "trade_ts_utc").unwrap_or_else(|_| Utc::now());
            let ts_secs = ts.timestamp();
            let trade_date_ist = crate::math::utc_secs_to_ist_date(ts_secs);
            let mode: String = r.try_get("", "mode").unwrap_or_default();
            let is_virtual: bool = r.try_get("", "is_virtual_netting").unwrap_or(true);
            let fill_res = LiveFillOnly::try_new(LiveFillInput {
                tax_fill_id: r
                    .try_get("", "tax_fill_id")
                    .unwrap_or_else(|_| Uuid::now_v7()),
                fill_seq: r.try_get("", "fill_seq").unwrap_or(0),
                pan_entity_id,
                mode,
                is_virtual_netting: is_virtual,
                broker_id,
                segment,
                instrument_id: r.try_get("", "instrument_id").unwrap_or_default(),
                isin: r.try_get("", "isin").ok().flatten(),
                side,
                qty: r.try_get("", "qty").unwrap_or(0),
                price_1e4: r.try_get("", "price_1e4").unwrap_or(0),
                transfer_exp_excl_stt_paise: charges.total_excl_stt_paise(),
                stt_paise: charges.stt_ctt_paise,
                trade_date_ist,
                trade_ts_utc_secs: ts_secs,
                fmv_2018_01_31_1e4: None,
            });
            let Ok(fill) = fill_res else {
                continue;
            };
            let hash_vec: Vec<u8> = r.try_get("", "dedup_sha256").unwrap_or_default();
            let mut dedup = [0_u8; 32];
            if hash_vec.len() == 32 {
                dedup.copy_from_slice(&hash_vec);
            }
            let trd_id: String = r.try_get("", "exchange_trade_id").unwrap_or_default();
            let ord_id: String = r.try_get("", "order_id").unwrap_or_default();
            let fy: String = r.try_get("", "fy_label").unwrap_or_default();
            out.push((fill, trd_id, ord_id, fy, dedup, charges));
        }
        Ok(out)
    }

    /// Inserts a deductible business expense row.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on insert failure.
    #[allow(clippy::too_many_arguments)]
    pub async fn insert_expense(
        &self,
        expense_id: Uuid,
        pan_entity_id: Uuid,
        fy_label: &str,
        expense: &BusinessExpense,
        vendor_name: &str,
        invoice_ref: &str,
        status: &str,
    ) -> AppResult<()> {
        let sql = "INSERT INTO tax_business_expenses \
            (expense_id, pan_entity_id, fy_label, category, amount_paise, incurred_date_ist, \
             receipt_sha256, notes, vendor_name, invoice_ref, status) \
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)";
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [
                    expense_id.into(),
                    pan_entity_id.into(),
                    fy_label.into(),
                    expense.category.clone().into(),
                    expense.amount_paise.into(),
                    expense.incurred_date_ist.into(),
                    expense.receipt_sha256.clone().into(),
                    expense.notes.clone().into(),
                    vendor_name.into(),
                    invoice_ref.into(),
                    status.into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("insert tax_business_expenses: {e}")))?;
        Ok(())
    }

    /// Lists all expenses for `(pan_entity_id, fy_label)`.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on query failure.
    pub async fn list_expenses(
        &self,
        pan_entity_id: Uuid,
        fy_label: &str,
    ) -> AppResult<Vec<DbBusinessExpense>> {
        let sql = "SELECT expense_id, pan_entity_id, fy_label, category, amount_paise, incurred_date_ist, \
                   receipt_sha256, notes, vendor_name, invoice_ref, status \
                   FROM tax_business_expenses WHERE pan_entity_id = $1 AND fy_label = $2 \
                   ORDER BY incurred_date_ist ASC, created_at ASC";
        let rows = self
            .db
            .conn()
            .query_all_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [pan_entity_id.into(), fy_label.into()],
            ))
            .await
            .map_err(|e| AppError::Database(format!("list tax_business_expenses: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(DbBusinessExpense {
                expense_id: r
                    .try_get("", "expense_id")
                    .unwrap_or_else(|_| Uuid::now_v7()),
                pan_entity_id,
                fy_label: fy_label.to_owned(),
                expense: BusinessExpense {
                    category: r.try_get("", "category").unwrap_or_default(),
                    amount_paise: r.try_get("", "amount_paise").unwrap_or(0),
                    incurred_date_ist: r
                        .try_get("", "incurred_date_ist")
                        .unwrap_or_else(|_| Utc::now().date_naive()),
                    receipt_sha256: r.try_get("", "receipt_sha256").unwrap_or_default(),
                    notes: r.try_get("", "notes").unwrap_or_default(),
                },
                vendor_name: r.try_get("", "vendor_name").unwrap_or_default(),
                invoice_ref: r.try_get("", "invoice_ref").unwrap_or_default(),
                status: r
                    .try_get("", "status")
                    .unwrap_or_else(|_| "POSTED".to_owned()),
            });
        }
        Ok(out)
    }

    /// Upserts a reconciliation diff row.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on write failure.
    pub async fn upsert_recon_diff(&self, diff: &TaxReconDiff) -> AppResult<()> {
        let kind_str = match diff.diff_kind {
            ReconDiffKind::MissingInTruefill => "MISSING_IN_TRUEFILL",
            ReconDiffKind::MissingInBroker => "MISSING_IN_BROKER",
            ReconDiffKind::AmountDiffGt1Inr => "AMOUNT_DIFF_GT_1INR",
            ReconDiffKind::MissingOpeningLot => "MISSING_OPENING_LOT",
            ReconDiffKind::CorpActionMismatch => "CORP_ACTION_MISMATCH",
        };
        let sql = "INSERT INTO tax_recon_diffs \
            (diff_id, pan_entity_id, fy_label, broker_id, diff_kind, delta_paise, details_json, resolved) \
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8) \
            ON CONFLICT (diff_id) DO NOTHING";
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [
                    diff.diff_id.into(),
                    diff.pan_entity_id.into(),
                    diff.fy_label.clone().into(),
                    i16::from(diff.broker_id.as_u8()).into(),
                    kind_str.into(),
                    diff.delta_paise.into(),
                    diff.details_json.clone().into(),
                    diff.resolved.into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("upsert tax_recon_diffs: {e}")))?;
        Ok(())
    }

    /// Lists all reconciliation diffs for `(pan_entity_id, fy_label)`.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on query failure.
    pub async fn list_recon_diffs(
        &self,
        pan_entity_id: Uuid,
        fy_label: &str,
    ) -> AppResult<Vec<DbTaxReconDiff>> {
        let sql = "SELECT diff_id, broker_id, diff_kind, delta_paise, details_json, resolved, \
                   resolved_by_note, resolution_action, resolved_at \
                   FROM tax_recon_diffs WHERE pan_entity_id = $1 AND fy_label = $2 \
                   ORDER BY created_at ASC";
        let rows = self
            .db
            .conn()
            .query_all_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [pan_entity_id.into(), fy_label.into()],
            ))
            .await
            .map_err(|e| AppError::Database(format!("list tax_recon_diffs: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let b_raw: i16 = r.try_get("", "broker_id").unwrap_or(1);
            let broker_id = TaxBrokerId::try_from_u8(u8::try_from(b_raw).unwrap_or(1))
                .unwrap_or(TaxBrokerId::Dhan);
            let k_s: String = r.try_get("", "diff_kind").unwrap_or_default();
            let diff_kind = match k_s.as_str() {
                "MISSING_IN_TRUEFILL" => ReconDiffKind::MissingInTruefill,
                "MISSING_IN_BROKER" => ReconDiffKind::MissingInBroker,
                "MISSING_OPENING_LOT" => ReconDiffKind::MissingOpeningLot,
                "CORP_ACTION_MISMATCH" => ReconDiffKind::CorpActionMismatch,
                _ => ReconDiffKind::AmountDiffGt1Inr,
            };
            out.push(DbTaxReconDiff {
                diff: TaxReconDiff {
                    diff_id: r.try_get("", "diff_id").unwrap_or_else(|_| Uuid::now_v7()),
                    pan_entity_id,
                    fy_label: fy_label.to_owned(),
                    broker_id,
                    diff_kind,
                    delta_paise: r.try_get("", "delta_paise").unwrap_or(0),
                    details_json: r
                        .try_get("", "details_json")
                        .unwrap_or_else(|_| serde_json::json!({})),
                    resolved: r.try_get("", "resolved").unwrap_or(false),
                },
                resolution_action: r.try_get("", "resolution_action").ok().flatten(),
                resolved_by_note: r.try_get("", "resolved_by_note").ok().flatten(),
                resolved_at: r.try_get("", "resolved_at").ok().flatten(),
            });
        }
        Ok(out)
    }

    /// Marks one reconciliation diff resolved with explicit action and audit note.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on update failure.
    pub async fn resolve_recon_diff(
        &self,
        diff_id: Uuid,
        action: &str,
        note: &str,
    ) -> AppResult<bool> {
        let sql = "UPDATE tax_recon_diffs SET resolved = TRUE, resolution_action = $2, \
                   resolved_by_note = $3, resolved_at = NOW() WHERE diff_id = $1";
        let res = self
            .db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [diff_id.into(), action.into(), note.into()],
            ))
            .await
            .map_err(|e| AppError::Database(format!("resolve tax_recon_diffs: {e}")))?;
        Ok(res.rows_affected() > 0)
    }

    /// Inserts a Challan 280 advance tax installment.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on insert failure.
    pub async fn insert_challan(&self, c: &DbAdvanceChallan) -> AppResult<()> {
        let sql = "INSERT INTO tax_advance_challans \
            (challan_id, pan_entity_id, fy_label, quarter, amount_paise, paid_date_ist, \
             bsr_code, challan_serial_no, receipt_sha256, notes) \
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)";
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [
                    c.challan_id.into(),
                    c.pan_entity_id.into(),
                    c.fy_label.clone().into(),
                    i16::from(c.quarter).into(),
                    c.amount_paise.into(),
                    c.paid_date_ist.into(),
                    c.bsr_code.clone().into(),
                    c.challan_serial_no.clone().into(),
                    c.receipt_sha256.clone().into(),
                    c.notes.clone().into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("insert tax_advance_challans: {e}")))?;
        Ok(())
    }

    /// Lists all advance tax challans for `(pan_entity_id, fy_label)`.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on query failure.
    pub async fn list_challans(
        &self,
        pan_entity_id: Uuid,
        fy_label: &str,
    ) -> AppResult<Vec<DbAdvanceChallan>> {
        let sql = "SELECT challan_id, quarter, amount_paise, paid_date_ist, bsr_code, \
                   challan_serial_no, receipt_sha256, notes \
                   FROM tax_advance_challans WHERE pan_entity_id = $1 AND fy_label = $2 \
                   ORDER BY quarter ASC, paid_date_ist ASC";
        let rows = self
            .db
            .conn()
            .query_all_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [pan_entity_id.into(), fy_label.into()],
            ))
            .await
            .map_err(|e| AppError::Database(format!("list tax_advance_challans: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let q_i16: i16 = r.try_get("", "quarter").unwrap_or(1);
            out.push(DbAdvanceChallan {
                challan_id: r
                    .try_get("", "challan_id")
                    .unwrap_or_else(|_| Uuid::now_v7()),
                pan_entity_id,
                fy_label: fy_label.to_owned(),
                quarter: u8::try_from(q_i16.clamp(1, 5)).unwrap_or(1),
                amount_paise: r.try_get("", "amount_paise").unwrap_or(0),
                paid_date_ist: r
                    .try_get("", "paid_date_ist")
                    .unwrap_or_else(|_| Utc::now().date_naive()),
                bsr_code: r.try_get("", "bsr_code").unwrap_or_default(),
                challan_serial_no: r.try_get("", "challan_serial_no").unwrap_or_default(),
                receipt_sha256: r.try_get("", "receipt_sha256").unwrap_or_default(),
                notes: r.try_get("", "notes").unwrap_or_default(),
            });
        }
        Ok(out)
    }

    /// Upserts a carry-forward loss bucket for `pan_entity_id`.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on write failure.
    pub async fn upsert_carry_forward_loss(
        &self,
        pan_entity_id: Uuid,
        bucket: &LossCarryForwardBucket,
        notes: &str,
    ) -> AppResult<()> {
        let head_str = match bucket.head {
            LossHead::Stcl => "STCL",
            LossHead::Ltcl => "LTCL",
            LossHead::Speculative => "SPECULATIVE",
            LossHead::NonSpeculative => "NON_SPECULATIVE",
        };
        let sql = "INSERT INTO tax_carry_forward_losses \
            (loss_id, pan_entity_id, origin_fy_start_year, head, remaining_loss_paise, filed_within_sec_139_1, notes, updated_at) \
            VALUES ($1,$2,$3,$4,$5,$6,$7,NOW()) \
            ON CONFLICT (pan_entity_id, origin_fy_start_year, head) DO UPDATE SET \
              remaining_loss_paise = EXCLUDED.remaining_loss_paise, \
              filed_within_sec_139_1 = EXCLUDED.filed_within_sec_139_1, \
              notes = EXCLUDED.notes, \
              updated_at = NOW()";
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [
                    Uuid::now_v7().into(),
                    pan_entity_id.into(),
                    bucket.origin_fy_start_year.into(),
                    head_str.into(),
                    bucket.remaining_loss_paise.into(),
                    bucket.filed_within_sec_139_1.into(),
                    notes.into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("upsert tax_carry_forward_losses: {e}")))?;
        Ok(())
    }

    /// Lists all brought-forward loss buckets for `pan_entity_id`.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on query failure.
    pub async fn list_carry_forward_losses(
        &self,
        pan_entity_id: Uuid,
    ) -> AppResult<Vec<LossCarryForwardBucket>> {
        let sql = "SELECT origin_fy_start_year, head, remaining_loss_paise, filed_within_sec_139_1 \
                   FROM tax_carry_forward_losses WHERE pan_entity_id = $1 \
                   ORDER BY origin_fy_start_year ASC, head ASC";
        let rows = self
            .db
            .conn()
            .query_all_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [pan_entity_id.into()],
            ))
            .await
            .map_err(|e| AppError::Database(format!("list tax_carry_forward_losses: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let h_s: String = r.try_get("", "head").unwrap_or_default();
            let head = match h_s.as_str() {
                "LTCL" => LossHead::Ltcl,
                "SPECULATIVE" => LossHead::Speculative,
                "NON_SPECULATIVE" => LossHead::NonSpeculative,
                _ => LossHead::Stcl,
            };
            out.push(LossCarryForwardBucket {
                origin_fy_start_year: r.try_get("", "origin_fy_start_year").unwrap_or(2024),
                head,
                remaining_loss_paise: r.try_get("", "remaining_loss_paise").unwrap_or(0),
                filed_within_sec_139_1: r.try_get("", "filed_within_sec_139_1").unwrap_or(true),
            });
        }
        Ok(out)
    }

    /// Upserts an offline AIS/TIS JSON reconciliation result.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on write failure.
    #[allow(clippy::too_many_arguments)]
    pub async fn upsert_ais_tis_recon(
        &self,
        report: &AisTisReconReport,
        schema_version: &str,
        reported_stcg_paise: i64,
        reported_ltcg_paise: i64,
        reported_tds_total_paise: i64,
        reported_fno_turnover_paise: i64,
    ) -> AppResult<()> {
        let report_json = serde_json::to_value(report)
            .map_err(|e| AppError::Internal(format!("serialize ais_tis report: {e}")))?;
        let div_cnt = i32::try_from(report.dividend_entry_count).unwrap_or(i32::MAX);
        let sql = "INSERT INTO tax_ais_tis_reconciliations \
            (recon_id, pan_entity_id, fy_label, schema_version, dividend_entry_count, \
             ais_total_dividends_paise, ais_dividend_tds_paise, reported_stcg_paise, \
             reported_ltcg_paise, reported_tds_total_paise, reported_fno_turnover_paise, \
             reconciled_clean, report_json, uploaded_at) \
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,NOW()) \
            ON CONFLICT (pan_entity_id, fy_label) DO UPDATE SET \
              schema_version = EXCLUDED.schema_version, \
              dividend_entry_count = EXCLUDED.dividend_entry_count, \
              ais_total_dividends_paise = EXCLUDED.ais_total_dividends_paise, \
              ais_dividend_tds_paise = EXCLUDED.ais_dividend_tds_paise, \
              reported_stcg_paise = EXCLUDED.reported_stcg_paise, \
              reported_ltcg_paise = EXCLUDED.reported_ltcg_paise, \
              reported_tds_total_paise = EXCLUDED.reported_tds_total_paise, \
              reported_fno_turnover_paise = EXCLUDED.reported_fno_turnover_paise, \
              reconciled_clean = EXCLUDED.reconciled_clean, \
              report_json = EXCLUDED.report_json, \
              uploaded_at = NOW()";
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [
                    Uuid::now_v7().into(),
                    report.pan_entity_id.into(),
                    report.fy_label.clone().into(),
                    schema_version.into(),
                    div_cnt.into(),
                    report.ais_total_dividends_paise.into(),
                    report.ais_dividend_tds_paise.into(),
                    reported_stcg_paise.into(),
                    reported_ltcg_paise.into(),
                    reported_tds_total_paise.into(),
                    reported_fno_turnover_paise.into(),
                    report.reconciled_clean.into(),
                    report_json.into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("upsert tax_ais_tis_reconciliations: {e}")))?;
        Ok(())
    }

    /// Loads the latest persisted AIS/TIS reconciliation report for `(pan_entity_id, fy_label)`.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on query failure.
    pub async fn get_ais_tis_recon(
        &self,
        pan_entity_id: Uuid,
        fy_label: &str,
    ) -> AppResult<Option<AisTisReconReport>> {
        let sql = "SELECT report_json FROM tax_ais_tis_reconciliations \
                   WHERE pan_entity_id = $1 AND fy_label = $2";
        let Some(row) = self
            .db
            .conn()
            .query_one_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [pan_entity_id.into(), fy_label.into()],
            ))
            .await
            .map_err(|e| AppError::Database(format!("get tax_ais_tis_reconciliations: {e}")))?
        else {
            return Ok(None);
        };
        let val: serde_json::Value = row
            .try_get("", "report_json")
            .map_err(|e| AppError::Database(e.to_string()))?;
        let parsed: AisTisReconReport = serde_json::from_value(val)
            .map_err(|e| AppError::Database(format!("decode ais_tis report_json: {e}")))?;
        Ok(Some(parsed))
    }

    /// Upserts per-FY tax settings.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on write failure.
    pub async fn upsert_fy_settings(&self, s: &DbTaxFySettings) -> AppResult<()> {
        let regime_opt: Option<String> = s.tax_regime_override.map(|r| match r {
            TaxRegime::New115bac => "NEW_115BAC".to_owned(),
            TaxRegime::Old => "OLD".to_owned(),
        });
        let sql = "INSERT INTO tax_fy_settings \
            (pan_entity_id, fy_label, icai_legacy_opt_prem, tax_regime_override, other_slab_income_paise, \
             filed_within_sec_139_1, digital_txn_pct_bps, contract_notes_months_json, updated_at) \
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,NOW()) \
            ON CONFLICT (pan_entity_id, fy_label) DO UPDATE SET \
              icai_legacy_opt_prem = EXCLUDED.icai_legacy_opt_prem, \
              tax_regime_override = EXCLUDED.tax_regime_override, \
              other_slab_income_paise = EXCLUDED.other_slab_income_paise, \
              filed_within_sec_139_1 = EXCLUDED.filed_within_sec_139_1, \
              digital_txn_pct_bps = EXCLUDED.digital_txn_pct_bps, \
              contract_notes_months_json = EXCLUDED.contract_notes_months_json, \
              updated_at = NOW()";
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [
                    s.pan_entity_id.into(),
                    s.fy_label.clone().into(),
                    s.icai_legacy_opt_prem.into(),
                    Value::String(regime_opt),
                    s.other_slab_income_paise.into(),
                    s.filed_within_sec_139_1.into(),
                    s.digital_txn_pct_bps.into(),
                    s.contract_notes_months_json.clone().into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("upsert tax_fy_settings: {e}")))?;
        Ok(())
    }

    /// Loads per-FY tax settings (or returns defaults if not yet saved).
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on query failure.
    pub async fn get_fy_settings(
        &self,
        pan_entity_id: Uuid,
        fy_label: &str,
    ) -> AppResult<DbTaxFySettings> {
        let sql = "SELECT icai_legacy_opt_prem, tax_regime_override, other_slab_income_paise, \
                   filed_within_sec_139_1, digital_txn_pct_bps, contract_notes_months_json \
                   FROM tax_fy_settings WHERE pan_entity_id = $1 AND fy_label = $2";
        let Some(r) = self
            .db
            .conn()
            .query_one_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [pan_entity_id.into(), fy_label.into()],
            ))
            .await
            .map_err(|e| AppError::Database(format!("get tax_fy_settings: {e}")))?
        else {
            return Ok(DbTaxFySettings {
                pan_entity_id,
                fy_label: fy_label.to_owned(),
                ..DbTaxFySettings::default()
            });
        };
        let regime_opt: Option<String> = r.try_get("", "tax_regime_override").ok().flatten();
        let tax_regime_override = regime_opt.as_deref().map(|s| {
            if s == "OLD" {
                TaxRegime::Old
            } else {
                TaxRegime::New115bac
            }
        });
        Ok(DbTaxFySettings {
            pan_entity_id,
            fy_label: fy_label.to_owned(),
            icai_legacy_opt_prem: r.try_get("", "icai_legacy_opt_prem").unwrap_or(false),
            tax_regime_override,
            other_slab_income_paise: r.try_get("", "other_slab_income_paise").unwrap_or(0),
            filed_within_sec_139_1: r.try_get("", "filed_within_sec_139_1").unwrap_or(true),
            digital_txn_pct_bps: r.try_get("", "digital_txn_pct_bps").unwrap_or(10_000),
            contract_notes_months_json: r
                .try_get("", "contract_notes_months_json")
                .unwrap_or_else(|_| serde_json::json!({})),
        })
    }

    /// Inserts a newly locked immutable FY snapshot (`state = 'LOCKED'`).
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on insert failure.
    pub async fn insert_locked_snapshot(&self, snap: &DbTaxFySnapshot) -> AppResult<()> {
        let sql = "INSERT INTO tax_fy_snapshots \
            (snapshot_id, pan_entity_id, fy_label, version_num, state, summary_json, \
             export_manifest_sha256, locked_by_totp_audit_id, itr_ack_number, amendment_reason, \
             pack_size_bytes, locked_at) \
            VALUES ($1,$2,$3,$4,'LOCKED',$5,$6,$7,$8,$9,$10,$11)";
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [
                    snap.snapshot_id.into(),
                    snap.pan_entity_id.into(),
                    snap.fy_label.clone().into(),
                    i32::try_from(snap.version_num).unwrap_or(1).into(),
                    snap.summary_json.clone().into(),
                    snap.export_manifest_sha256.clone().into(),
                    snap.locked_by_totp_audit_id.into(),
                    Value::String(snap.itr_ack_number.clone()),
                    Value::String(snap.amendment_reason.clone()),
                    snap.pack_size_bytes.into(),
                    snap.locked_at.into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("insert tax_fy_snapshots: {e}")))?;
        Ok(())
    }

    /// Transitions a `LOCKED` snapshot strictly to `SUPERSEDED_BY_AMENDMENT` (never deletes!).
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on update failure.
    pub async fn supersede_snapshot(&self, snapshot_id: Uuid, reason: &str) -> AppResult<bool> {
        let sql = "UPDATE tax_fy_snapshots \
                   SET state = 'SUPERSEDED_BY_AMENDMENT', amendment_reason = $2 \
                   WHERE snapshot_id = $1 AND state = 'LOCKED'";
        let res = self
            .db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [snapshot_id.into(), reason.into()],
            ))
            .await
            .map_err(|e| AppError::Database(format!("supersede tax_fy_snapshots: {e}")))?;
        Ok(res.rows_affected() > 0)
    }

    /// Lists all snapshots (locked & superseded) for `(pan_entity_id, fy_label)`.
    ///
    /// # Errors
    /// Returns [`AppError::Database`] on query failure.
    pub async fn list_snapshots(
        &self,
        pan_entity_id: Uuid,
        fy_label: &str,
    ) -> AppResult<Vec<DbTaxFySnapshot>> {
        let sql = "SELECT snapshot_id, version_num, state, summary_json, export_manifest_sha256, \
                   locked_by_totp_audit_id, itr_ack_number, amendment_reason, pack_size_bytes, locked_at \
                   FROM tax_fy_snapshots WHERE pan_entity_id = $1 AND fy_label = $2 \
                   ORDER BY version_num ASC";
        let rows = self
            .db
            .conn()
            .query_all_raw(Statement::from_sql_and_values(
                self.backend(),
                sql,
                [pan_entity_id.into(), fy_label.into()],
            ))
            .await
            .map_err(|e| AppError::Database(format!("list tax_fy_snapshots: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let v_i32: i32 = r.try_get("", "version_num").unwrap_or(1);
            out.push(DbTaxFySnapshot {
                snapshot_id: r
                    .try_get("", "snapshot_id")
                    .unwrap_or_else(|_| Uuid::now_v7()),
                pan_entity_id,
                fy_label: fy_label.to_owned(),
                version_num: u32::try_from(v_i32.max(1)).unwrap_or(1),
                state: r
                    .try_get("", "state")
                    .unwrap_or_else(|_| "LOCKED".to_owned()),
                summary_json: r
                    .try_get("", "summary_json")
                    .unwrap_or_else(|_| serde_json::json!({})),
                export_manifest_sha256: r.try_get("", "export_manifest_sha256").unwrap_or_default(),
                locked_by_totp_audit_id: r
                    .try_get("", "locked_by_totp_audit_id")
                    .unwrap_or_else(|_| Uuid::nil()),
                itr_ack_number: r.try_get("", "itr_ack_number").ok().flatten(),
                amendment_reason: r.try_get("", "amendment_reason").ok().flatten(),
                pack_size_bytes: r.try_get("", "pack_size_bytes").unwrap_or(0),
                locked_at: r.try_get("", "locked_at").unwrap_or_else(|_| Utc::now()),
            });
        }
        Ok(out)
    }
}
