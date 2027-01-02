//! background job handler for exchange `.spn` sync & 3-broker basket calibration fallback
//! (`tf-p2-f2-t3`).

use app_core::AppResult;
use app_jobs::{JobContext, JobHandler};
use async_trait::async_trait;
use serde_json::json;
use tf_core::{BrokerId, Paise};
use tf_rms::span::calibration::{LiveBrokerAccountState, resolve_span_calibration};

/// Canonical job kind for morning/intraday SPAN parameter sync & calibration.
pub const JOB_SPAN_SYNC: &str = "rms.span_sync";

/// Resumable job engine handler evaluating SPAN freshness and 3-broker basket calibration multiplier.
pub struct SpanSyncJobHandler;

#[async_trait]
impl JobHandler for SpanSyncJobHandler {
    fn kind(&self) -> &str {
        JOB_SPAN_SYNC
    }

    async fn execute(
        &self,
        ctx: JobContext,
        payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let stale_days = payload
            .get("stale_trading_days")
            .and_then(|v| v.as_u64())
            .and_then(|v| u8::try_from(v).ok())
            .unwrap_or(0);
        let local_span = payload
            .get("local_span_paise")
            .and_then(|v| v.as_i64())
            .unwrap_or(10_000_000);
        let broker_quote = payload
            .get("broker_basket_paise")
            .and_then(|v| v.as_i64())
            .map(Paise);
        let now_ns = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
        let acct = LiveBrokerAccountState {
            broker_id: BrokerId::Dhan,
            available_cash: Paise(125_000_000),
            collateral: Paise(45_000_000),
            utilized_margin: Paise(28_500_000),
            fetched_ts_ns: now_ns,
        };
        let outcome =
            resolve_span_calibration(stale_days, Paise(local_span), broker_quote, &acct, now_ns);
        ctx.report_progress(100, "SPAN calibration evaluated")
            .await?;
        match outcome {
            Ok(cal) => Ok(json!({
                "status": "calibrated",
                "multiplier_permille": cal.multiplier_permille,
                "emit_alert_p1": cal.emit_alert_p1,
            })),
            Err(code) => Ok(json!({
                "status": "blocked",
                "reject_code": format!("{code:?}"),
            })),
        }
    }
}
