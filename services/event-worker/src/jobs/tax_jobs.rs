//! C21 Indian ITR Tax background job handlers & live fill ingestion (`event-worker`):
//! - `C21TaxReconcileJobHandler` (`tax.reconcile_fy`)
//! - `C21AdvanceTaxReminderJobHandler` (`tax.advance_tax_reminder`)
//! - `ingest_live_tax_fill_payload` (rejects `PAPER`/`VIRTUAL_NETTING`/`SIM` with C12 `P0`
//!   `C21_PAPER_CONTAMINATION_ATTEMPT` alert + `tf_c21_paper_contamination_attempts_total`)

use std::sync::Arc;

use app_core::{AppError, AppResult};
use app_events::EventPublisher;
use app_jobs::{JobContext, JobHandler};
use app_notify::{Notification, Notifier, NotifySeverity};
use app_pools::DbPool;
use async_trait::async_trait;
use chrono::{Datelike, NaiveDate, Utc};
use serde_json::json;
use tf_tax::advance_tax::{AdvanceTaxInput, estimate_advance_tax_and_interest};
use tf_tax::business::{compute_business_income, pair_business_fills_to_rows};
use tf_tax::fifo::{FifoEngine, LiveFillInput, LiveFillOnly};
use tf_tax::grandfather_112a::{CapitalGainsCalculator, TaxRuleWindow, compute_fy_capital_gains};
use tf_tax::math::validate_fy_label;
use tf_tax::pg_store::{DEFAULT_PRIMARY_ENTITY_UUID, TaxPgRepository};
use tf_tax::reconcile::ChargeBreakdownSnapshot;
use uuid::Uuid;

/// Job kind for daily/nightly live tax reconciliation and Sec 44AB threshold check.
pub const JOB_TAX_RECONCILE_FY: &str = "tax.reconcile_fy";
/// Job kind for advance tax installment reminder check (15 Jun / 15 Sep / 15 Dec / 15 Mar).
pub const JOB_TAX_ADVANCE_TAX_REMINDER: &str = "tax.advance_tax_reminder";
/// C12 alert code raised whenever a non-LIVE fill attempts to enter tax books.
#[allow(dead_code)]
pub const ALERT_C21_PAPER_CONTAMINATION: &str = "C21_PAPER_CONTAMINATION_ATTEMPT";
/// C12 alert code raised when ICAI turnover hits `>= 80%` / `>= 95%` / `>= 100%` of Sec 44AB threshold.
pub const ALERT_C21_SEC_44AB_THRESHOLD: &str = "C21_SEC_44AB_THRESHOLD";

/// Validates and ingests a live fill payload into `tax_trade_fills`.
/// Strictly rejects `PAPER`, `SIM`, `BACKTEST`, or `is_virtual_netting = true` and emits a P0 alert.
#[allow(clippy::too_many_arguments, dead_code)]
pub async fn ingest_live_tax_fill_payload(
    repo: &TaxPgRepository,
    notifier: &dyn Notifier,
    payload: &serde_json::Value,
    source: &str,
    exchange: &str,
    exchange_trade_id: &str,
    order_id: &str,
    fy_label: &str,
    dedup_sha256: &[u8; 32],
) -> AppResult<bool> {
    let mode = payload
        .get("mode")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_uppercase();
    let is_virtual_netting = payload
        .get("is_virtual_netting")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    if mode != "LIVE" || is_virtual_netting {
        metrics::counter!("tf_c21_paper_contamination_attempts_total").increment(1);
        let _ = notifier
            .send(&Notification {
                title: format!("[{ALERT_C21_PAPER_CONTAMINATION}] Non-LIVE fill blocked"),
                message: format!(
                    "Rejected fill ingestion into tax_trade_fills (mode={mode}, is_virtual_netting={is_virtual_netting})"
                ),
                severity: NotifySeverity::Critical,
            })
            .await;
        return Err(AppError::Validation(format!(
            "tax fill rejected: mode must be LIVE and is_virtual_netting must be false (got mode={mode}, virtual={is_virtual_netting})"
        )));
    }

    let input: LiveFillInput = serde_json::from_value(payload.clone())
        .map_err(|e| AppError::Validation(format!("invalid live tax fill payload: {e}")))?;
    let live_fill = LiveFillOnly::try_new(input)
        .map_err(|e| AppError::Validation(format!("tax fill gate rejected: {e}")))?;
    repo.insert_live_fill(
        &live_fill,
        source,
        exchange,
        exchange_trade_id,
        order_id,
        fy_label,
        dedup_sha256,
        ChargeBreakdownSnapshot::default(),
    )
    .await
}

/// Reconciles live fills for an entity/FY, checks Sec 44AB turnover threshold, and publishes summary metrics.
pub struct C21TaxReconcileJobHandler {
    db: DbPool,
    notifier: Arc<dyn Notifier>,
    events: Arc<dyn EventPublisher>,
}

impl C21TaxReconcileJobHandler {
    /// Creates a new handler backed by the shared PostgreSQL pool, notifier, and event bus.
    #[must_use]
    pub fn new(db: DbPool, notifier: Arc<dyn Notifier>, events: Arc<dyn EventPublisher>) -> Self {
        Self {
            db,
            notifier,
            events,
        }
    }
}

#[async_trait]
impl JobHandler for C21TaxReconcileJobHandler {
    fn kind(&self) -> &'static str {
        JOB_TAX_RECONCILE_FY
    }

    async fn execute(
        &self,
        _ctx: JobContext,
        payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let fy_label = payload
            .get("fy_label")
            .and_then(|v| v.as_str())
            .unwrap_or("FY2025-26")
            .to_owned();
        validate_fy_label(&fy_label).map_err(|e| AppError::Validation(e.to_string()))?;

        let pan_entity_id = payload
            .get("pan_entity_id")
            .and_then(|v| v.as_str())
            .and_then(|s| Uuid::parse_str(s).ok())
            .unwrap_or(DEFAULT_PRIMARY_ENTITY_UUID);

        let repo = TaxPgRepository::new(self.db.clone());
        let all_fills = repo.list_fills_for_entity(pan_entity_id).await?;
        let fills: Vec<LiveFillOnly> = all_fills
            .into_iter()
            .filter_map(|(f, _, _, flbl, _, _)| (flbl == fy_label).then_some(f))
            .collect();
        let exps = repo.list_expenses(pan_entity_id, &fy_label).await?;
        let diffs = repo.list_recon_diffs(pan_entity_id, &fy_label).await?;

        let mut fifo = FifoEngine::new();
        let mut disposals = Vec::new();
        for f in &fills {
            if let Ok(out) = fifo.apply_fill(f) {
                disposals.extend(out.disposals);
            }
        }
        let cg = compute_fy_capital_gains(
            &disposals,
            &CapitalGainsCalculator::default(),
            TaxRuleWindow::Budget2024,
        )
        .map_err(|e| AppError::Internal(e.to_string()))?;

        let (biz_rows, _) =
            pair_business_fills_to_rows(&fills).map_err(|e| AppError::Internal(e.to_string()))?;
        let plain_exps: Vec<_> = exps
            .into_iter()
            .filter(|e| e.status != "DRAFT")
            .map(|e| e.expense)
            .collect();
        let biz = compute_business_income(&biz_rows, &plain_exps, false, false)
            .map_err(|e| AppError::Internal(e.to_string()))?;

        let unresolved = diffs.iter().filter(|d| !d.diff.resolved).count();
        metrics::gauge!("tf_c21_recon_unresolved_diffs", "fy" => fy_label.clone())
            .set(unresolved as f64);

        if biz.tax_audit_required {
            let _ = self
                .notifier
                .send(&Notification {
                    title: format!(
                        "[{ALERT_C21_SEC_44AB_THRESHOLD}] Sec 44AB audit threshold ({fy_label})"
                    ),
                    message: format!(
                        "ICAI business turnover {} paise triggered mandatory CA tax audit alert",
                        biz.total_icai_turnover_paise
                    ),
                    severity: NotifySeverity::Warning,
                })
                .await;
        }

        let summary = json!({
            "fy_label": fy_label,
            "pan_entity_id": pan_entity_id,
            "fills_count": fills.len(),
            "disposals_count": disposals.len(),
            "total_cg_tax_paise": cg.total_cg_tax_paise,
            "total_icai_turnover_paise": biz.total_icai_turnover_paise,
            "tax_audit_required": biz.tax_audit_required,
            "unresolved_diffs": unresolved,
        });
        let _ = self
            .events
            .publish_raw(
                "tf.tax.fy_recomputed",
                serde_json::to_vec(&summary).unwrap_or_default(),
            )
            .await;
        Ok(summary)
    }
}

/// Checks upcoming advance tax statutory due dates (15 Jun / 15 Sep / 15 Dec / 15 Mar).
pub struct C21AdvanceTaxReminderJobHandler {
    db: DbPool,
    notifier: Arc<dyn Notifier>,
}

impl C21AdvanceTaxReminderJobHandler {
    /// Creates a new reminder handler backed by PostgreSQL and notifier.
    #[must_use]
    pub fn new(db: DbPool, notifier: Arc<dyn Notifier>) -> Self {
        Self { db, notifier }
    }
}

#[async_trait]
impl JobHandler for C21AdvanceTaxReminderJobHandler {
    fn kind(&self) -> &'static str {
        JOB_TAX_ADVANCE_TAX_REMINDER
    }

    async fn execute(
        &self,
        _ctx: JobContext,
        payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let fy_label = payload
            .get("fy_label")
            .and_then(|v| v.as_str())
            .unwrap_or("FY2025-26")
            .to_owned();
        validate_fy_label(&fy_label).map_err(|e| AppError::Validation(e.to_string()))?;
        let today = payload
            .get("as_of_date_ist")
            .and_then(|v| v.as_str())
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .unwrap_or_else(|| Utc::now().date_naive());
        let pan_entity_id = payload
            .get("pan_entity_id")
            .and_then(|v| v.as_str())
            .and_then(|s| Uuid::parse_str(s).ok())
            .unwrap_or(DEFAULT_PRIMARY_ENTITY_UUID);

        let repo = TaxPgRepository::new(self.db.clone());
        let challans = repo.list_challans(pan_entity_id, &fy_label).await?;
        let total_paid_paise = challans
            .iter()
            .fold(0_i64, |acc, c| acc.saturating_add(c.amount_paise));
        let est_tax_paise = payload
            .get("estimated_annual_tax_paise")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let mut paid_by_q = [0_i64; 4];
        for c in &challans {
            let idx = usize::from(c.quarter.clamp(1, 4) - 1);
            for slot in &mut paid_by_q[idx..] {
                *slot = slot.saturating_add(c.amount_paise);
            }
        }
        let adv = estimate_advance_tax_and_interest(&AdvanceTaxInput {
            non_cg_tax_paise: est_tax_paise,
            cg_tax_by_quarter_paise: [0, 0, 0, 0],
            cg_tax_after_mar15_paise: 0,
            tds_tcs_credit_paise: 0,
            cumulative_paid_by_due_date_paise: paid_by_q,
            total_paid_by_mar31_paise: total_paid_paise,
            sec_234b_months: 1,
        })
        .map_err(|e| AppError::Internal(e.to_string()))?;

        let fy_start_year = fy_label
            .strip_prefix("FY")
            .and_then(|s| s.split('-').next())
            .and_then(|y| y.parse::<i32>().ok())
            .unwrap_or_else(|| today.year());
        let due_dates = [
            (1_u8, NaiveDate::from_ymd_opt(fy_start_year, 6, 15)),
            (2_u8, NaiveDate::from_ymd_opt(fy_start_year, 9, 15)),
            (3_u8, NaiveDate::from_ymd_opt(fy_start_year, 12, 15)),
            (4_u8, NaiveDate::from_ymd_opt(fy_start_year + 1, 3, 15)),
        ];
        let mut upcoming_quarter = None;
        for (q, date_opt) in due_dates {
            if let Some(due) = date_opt {
                let delta = (due - today).num_days();
                if (0..=15).contains(&delta) {
                    upcoming_quarter = Some((q, due.to_string(), delta));
                    let _ = self
                        .notifier
                        .send(&Notification {
                            title: format!("Advance tax Q{q} due in {delta} day(s) ({due})"),
                            message: format!(
                                "Total paid so far for {fy_label}: {total_paid_paise} paise (est. 234B/234C interest: {} paise)",
                                adv.total_interest_paise
                            ),
                            severity: NotifySeverity::Info,
                        })
                        .await;
                }
            }
        }

        Ok(json!({
            "fy_label": fy_label,
            "total_paid_paise": total_paid_paise,
            "total_interest_paise": adv.total_interest_paise,
            "upcoming_quarter": upcoming_quarter,
        }))
    }
}
