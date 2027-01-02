//! PostgreSQL 17 persistence & NATS JetStream event publisher for all 5 data readiness `m0022` tables
//! (`data_coverage_daily`, `data_coverage_gaps`, `option_chain_health_daily`,
//! `pipeline_readiness_gates`, `feed_quality_anomalies_daily`) via `app-pools::DbPool` (`ARCH-05`).

use app_events::{EventPublisher, publish_event};
use app_pools::DbPool;
use app_pools::sea_orm::{ConnectionTrait, Statement};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::coverage::ProvenanceMixBps;
use crate::dto::ReadinessSnapshot;
use crate::error::AnalyticsError;
use crate::gaps::{BackfillStatus, BackfillStrategy, GapKind, GapSeverity};

/// NATS subject emitted when 4-stage readiness evaluations refresh.
pub const SUBJECT_READINESS_UPDATED: &str = "tf.analytics.readiness.updated";
/// NATS subject emitted when a new gap is detected.
pub const SUBJECT_GAP_DETECTED: &str = "tf.analytics.gap.detected";

/// Persisted `m0022` `data_coverage_daily` record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PgCoverageDailyRow {
    /// Trading date.
    pub trade_date: NaiveDate,
    /// Exchange (`NSE`, `BSE`, `MCX`).
    pub exchange: String,
    /// Segment (`EQ`, `FNO`, `COM`, `AGRI`).
    pub segment: String,
    /// Underlying symbol or `__TIER_C_AGG__`.
    pub underlying: String,
    /// Tier (`TIER_A_FULL_L5`, `TIER_B_1S_L1`, `TIER_C_1M_BARS`).
    pub tier: String,
    /// Broker ID (`0..=3`).
    pub broker_id: i16,
    /// Expected continuous session duration (seconds).
    pub expected_session_secs: i32,
    /// Present unique seconds (`<= expected_session_secs`).
    pub present_secs: i32,
    /// Coverage bps (`0..=10_000`).
    pub coverage_bps: i32,
    /// Exact 5-bucket provenance mix (`sum == 10_000`).
    pub provenance: ProvenanceMixBps,
    /// Row count.
    pub row_count: i64,
    /// Parquet file count.
    pub parquet_file_count: i32,
    /// Compressed bytes.
    pub parquet_bytes: i64,
    /// Corrupt files count.
    pub corrupt_files: i32,
    /// 32-byte rules snapshot BLAKE3 hash.
    pub rules_snapshot_hash: [u8; 32],
}

/// Persisted `m0022` `data_coverage_gaps` record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PgGapRow {
    /// Gap UUID.
    pub gap_id: Uuid,
    /// Trading date.
    pub trade_date: NaiveDate,
    /// Exchange (`NSE`, `BSE`, `MCX`).
    pub exchange: String,
    /// Segment (`EQ`, `FNO`, `COM`, `AGRI`).
    pub segment: String,
    /// Underlying symbol.
    pub underlying: String,
    /// Optional numeric `InstrumentKey`.
    pub instrument_key: Option<i64>,
    /// Inclusive start timestamp (UTC ns).
    pub gap_start_ts_ns: i64,
    /// Exclusive end timestamp (UTC ns).
    pub gap_end_ts_ns: i64,
    /// Duration (seconds, `> 0`).
    pub duration_secs: i32,
    /// Gap kind (`m0022` 10-value enum).
    pub gap_kind: String,
    /// Severity (`P0`, `P1`, `P2`, `INFO`).
    pub severity: String,
    /// Backfill strategy.
    pub backfill_strategy: String,
    /// Backfill status.
    pub backfill_status: String,
    /// Optional job ID.
    pub backfill_job_id: Option<Uuid>,
    /// Plain-English description.
    pub detail_text: String,
}

/// Upsert a `data_coverage_daily` rollup row into PostgreSQL 17.
pub async fn upsert_coverage_daily(
    db: &DbPool,
    row: &PgCoverageDailyRow,
) -> Result<(), AnalyticsError> {
    if row.provenance.sum() != 10_000 {
        return Err(AnalyticsError::InvalidCoverageBps(
            row.provenance.sum().max(0) as u32,
        ));
    }
    let backend = db.conn().get_database_backend();
    let stmt = Statement::from_sql_and_values(
        backend,
        r#"
        INSERT INTO data_coverage_daily (
            trade_date, exchange, segment, underlying, tier, broker_id,
            expected_session_secs, present_secs, coverage_bps,
            live_real_bps, hist_real_bps, backfill_synth_bps, full_synth_bps, missing_bps,
            row_count, parquet_file_count, parquet_bytes, corrupt_files, rules_snapshot_hash
        ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19)
        ON CONFLICT (trade_date, exchange, segment, underlying) DO UPDATE SET
            tier = EXCLUDED.tier,
            broker_id = EXCLUDED.broker_id,
            expected_session_secs = EXCLUDED.expected_session_secs,
            present_secs = EXCLUDED.present_secs,
            coverage_bps = EXCLUDED.coverage_bps,
            live_real_bps = EXCLUDED.live_real_bps,
            hist_real_bps = EXCLUDED.hist_real_bps,
            backfill_synth_bps = EXCLUDED.backfill_synth_bps,
            full_synth_bps = EXCLUDED.full_synth_bps,
            missing_bps = EXCLUDED.missing_bps,
            row_count = EXCLUDED.row_count,
            parquet_file_count = EXCLUDED.parquet_file_count,
            parquet_bytes = EXCLUDED.parquet_bytes,
            corrupt_files = EXCLUDED.corrupt_files,
            rules_snapshot_hash = EXCLUDED.rules_snapshot_hash,
            scanned_at = now()
        "#,
        [
            row.trade_date.into(),
            row.exchange.clone().into(),
            row.segment.clone().into(),
            row.underlying.clone().into(),
            row.tier.clone().into(),
            row.broker_id.into(),
            row.expected_session_secs.into(),
            row.present_secs.into(),
            row.coverage_bps.into(),
            row.provenance.live_real_bps.into(),
            row.provenance.hist_real_bps.into(),
            row.provenance.backfill_synth_bps.into(),
            row.provenance.full_synth_bps.into(),
            row.provenance.missing_bps.into(),
            row.row_count.into(),
            row.parquet_file_count.into(),
            row.parquet_bytes.into(),
            row.corrupt_files.into(),
            row.rules_snapshot_hash.to_vec().into(),
        ],
    );
    db.conn()
        .execute_raw(stmt)
        .await
        .map_err(|e| AnalyticsError::Store(e.to_string()))?;
    Ok(())
}

/// Upsert a `data_coverage_gaps` row respecting the `(exchange, segment, underlying, start, end)` uniqueness key.
#[allow(clippy::too_many_arguments)]
pub async fn upsert_gap(
    db: &DbPool,
    gap_id: Uuid,
    trade_date: NaiveDate,
    exchange: &str,
    segment: &str,
    underlying: &str,
    instrument_key: Option<i64>,
    gap_start_ts_ns: i64,
    gap_end_ts_ns: i64,
    duration_secs: i32,
    gap_kind: GapKind,
    severity: GapSeverity,
    strategy: BackfillStrategy,
    status: BackfillStatus,
    detail_text: &str,
) -> Result<(), AnalyticsError> {
    let backend = db.conn().get_database_backend();
    let stmt = Statement::from_sql_and_values(
        backend,
        r#"
        INSERT INTO data_coverage_gaps (
            gap_id, trade_date, exchange, segment, underlying, instrument_key,
            gap_start_ts_ns, gap_end_ts_ns, duration_secs, gap_kind, severity,
            backfill_strategy, backfill_status, detail_text
        ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
        ON CONFLICT (exchange, segment, underlying, gap_start_ts_ns, gap_end_ts_ns) DO UPDATE SET
            severity = EXCLUDED.severity,
            backfill_strategy = EXCLUDED.backfill_strategy,
            detail_text = EXCLUDED.detail_text
        "#,
        [
            gap_id.into(),
            trade_date.into(),
            exchange.to_string().into(),
            segment.to_string().into(),
            underlying.to_string().into(),
            instrument_key.into(),
            gap_start_ts_ns.into(),
            gap_end_ts_ns.into(),
            duration_secs.max(1).into(),
            gap_kind.as_sql().to_string().into(),
            severity.as_sql().to_string().into(),
            strategy.as_sql().to_string().into(),
            status.as_sql().to_string().into(),
            detail_text.to_string().into(),
        ],
    );
    db.conn()
        .execute_raw(stmt)
        .await
        .map_err(|e| AnalyticsError::Store(e.to_string()))?;
    Ok(())
}

/// Atomically transition a gap from `OPEN`/`FAILED` -> `QUEUED`.
/// Returns `Ok(true)` if transitioned, `Ok(false)` if already queued/running/resolved.
pub async fn transition_gap_backfill_queued(
    db: &DbPool,
    gap_id: Uuid,
    job_id: Uuid,
) -> Result<bool, AnalyticsError> {
    let backend = db.conn().get_database_backend();
    let res = db
        .conn()
        .execute_raw(Statement::from_sql_and_values(
            backend,
            r#"
            UPDATE data_coverage_gaps
            SET backfill_status = 'QUEUED', backfill_job_id = $2
            WHERE gap_id = $1 AND backfill_status IN ('OPEN', 'FAILED')
            "#,
            [gap_id.into(), job_id.into()],
        ))
        .await
        .map_err(|e| AnalyticsError::Store(e.to_string()))?;
    Ok(res.rows_affected() > 0)
}

/// Mark a gap resolved (`RESOLVED_REAL` or `RESOLVED_SYNTH`) or failed.
pub async fn update_gap_backfill_status(
    db: &DbPool,
    gap_id: Uuid,
    status: BackfillStatus,
) -> Result<(), AnalyticsError> {
    let backend = db.conn().get_database_backend();
    let resolved_clause = matches!(
        status,
        BackfillStatus::ResolvedReal | BackfillStatus::ResolvedSynth
    );
    let sql = if resolved_clause {
        "UPDATE data_coverage_gaps SET backfill_status = $2, resolved_at = now() WHERE gap_id = $1"
    } else {
        "UPDATE data_coverage_gaps SET backfill_status = $2 WHERE gap_id = $1"
    };
    db.conn()
        .execute_raw(Statement::from_sql_and_values(
            backend,
            sql,
            [gap_id.into(), status.as_sql().to_string().into()],
        ))
        .await
        .map_err(|e| AnalyticsError::Store(e.to_string()))?;
    Ok(())
}

/// Query gaps from `data_coverage_gaps` with optional status/severity/symbol filters.
pub async fn list_gaps(
    db: &DbPool,
    status: Option<&str>,
    severity: Option<&str>,
    underlying: Option<&str>,
) -> Result<Vec<PgGapRow>, AnalyticsError> {
    let backend = db.conn().get_database_backend();
    let rows = db
        .conn()
        .query_all_raw(Statement::from_sql_and_values(
            backend,
            r#"
            SELECT gap_id, trade_date, exchange, segment, underlying, instrument_key,
                   gap_start_ts_ns, gap_end_ts_ns, duration_secs, gap_kind, severity,
                   backfill_strategy, backfill_status, backfill_job_id, detail_text
            FROM data_coverage_gaps
            WHERE ($1::text IS NULL OR backfill_status = $1)
              AND ($2::text IS NULL OR severity = $2)
              AND ($3::text IS NULL OR underlying = $3)
            ORDER BY trade_date DESC, gap_start_ts_ns DESC
            LIMIT 200
            "#,
            [
                status.map(|s| s.to_ascii_uppercase()).into(),
                severity.map(|s| s.to_ascii_uppercase()).into(),
                underlying.map(|s| s.to_ascii_uppercase()).into(),
            ],
        ))
        .await
        .map_err(|e| AnalyticsError::Store(e.to_string()))?;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let Ok(gap_id) = r.try_get::<Uuid>("", "gap_id") else {
            continue;
        };
        let Ok(trade_date) = r.try_get::<NaiveDate>("", "trade_date") else {
            continue;
        };
        out.push(PgGapRow {
            gap_id,
            trade_date,
            exchange: r.try_get("", "exchange").unwrap_or_default(),
            segment: r.try_get("", "segment").unwrap_or_default(),
            underlying: r.try_get("", "underlying").unwrap_or_default(),
            instrument_key: r.try_get("", "instrument_key").ok().flatten(),
            gap_start_ts_ns: r.try_get("", "gap_start_ts_ns").unwrap_or(0),
            gap_end_ts_ns: r.try_get("", "gap_end_ts_ns").unwrap_or(0),
            duration_secs: r.try_get("", "duration_secs").unwrap_or(0),
            gap_kind: r.try_get("", "gap_kind").unwrap_or_default(),
            severity: r.try_get("", "severity").unwrap_or_default(),
            backfill_strategy: r.try_get("", "backfill_strategy").unwrap_or_default(),
            backfill_status: r.try_get("", "backfill_status").unwrap_or_default(),
            backfill_job_id: r.try_get("", "backfill_job_id").ok().flatten(),
            detail_text: r.try_get("", "detail_text").unwrap_or_default(),
        });
    }
    Ok(out)
}

/// Insert immutable 4-stage readiness evaluations into `pipeline_readiness_gates`.
pub async fn insert_readiness_gates(
    db: &DbPool,
    run_kind: &str,
    verdicts: &[ReadinessSnapshot],
    open_p0_gaps: i32,
    float16_sat_clips: i32,
) -> Result<(), AnalyticsError> {
    let backend = db.conn().get_database_backend();
    for snap in verdicts {
        let checks_json =
            serde_json::to_value(&snap.checks).map_err(|e| AnalyticsError::Store(e.to_string()))?;
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            INSERT INTO pipeline_readiness_gates (
                eval_id, run_kind, stage, status, gate_checks_json,
                blocking_reasons, open_p0_gaps, float16_sat_clips,
                snapshot_hash, evaluated_at, expires_at
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
            "#,
            [
                snap.eval_id.into(),
                run_kind.to_string().into(),
                snap.stage.as_sql().to_string().into(),
                snap.verdict.as_sql().to_string().into(),
                checks_json.into(),
                snap.blocking_reasons.clone().into(),
                open_p0_gaps.max(0).into(),
                float16_sat_clips.max(0).into(),
                snap.snapshot_hash.to_vec().into(),
                snap.evaluated_at.into(),
                snap.expires_at.into(),
            ],
        );
        db.conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AnalyticsError::Store(e.to_string()))?;
    }
    Ok(())
}

/// Measure actual combined heap + index PostgreSQL footprint across all 5 data readiness `m0022` tables.
pub async fn measure_analytics_pg_footprint_bytes(db: &DbPool) -> Result<u64, AnalyticsError> {
    let backend = db.conn().get_database_backend();
    let row = db
        .conn()
        .query_one_raw(Statement::from_string(
            backend,
            r#"
            SELECT COALESCE(SUM(pg_total_relation_size(c.oid)), 0)::bigint AS total_bytes
            FROM pg_class c
            JOIN pg_namespace n ON n.oid = c.relnamespace
            WHERE n.nspname = 'public'
              AND c.relname IN (
                  'data_coverage_daily',
                  'data_coverage_gaps',
                  'option_chain_health_daily',
                  'pipeline_readiness_gates',
                  'feed_quality_anomalies_daily'
              )
            "#
            .to_string(),
        ))
        .await
        .map_err(|e| AnalyticsError::Store(e.to_string()))?;

    let bytes = row
        .and_then(|r| r.try_get::<i64>("", "total_bytes").ok())
        .unwrap_or(0)
        .max(0) as u64;
    Ok(bytes)
}

/// Publish `tf.analytics.readiness.updated` event envelope via NATS JetStream.
pub async fn publish_readiness_updated(
    events: &dyn EventPublisher,
    run_kind: &str,
    snap: &ReadinessSnapshot,
) -> Result<(), AnalyticsError> {
    let payload = serde_json::json!({
        "eval_id": snap.eval_id,
        "run_kind": run_kind,
        "stage": snap.stage.as_sql(),
        "status": snap.verdict.as_sql(),
        "blocking_reasons": snap.blocking_reasons,
        "snapshot_hash": blake3::Hash::from_bytes(snap.snapshot_hash).to_hex().to_string(),
        "expires_at_ns": snap.expires_at.timestamp_nanos_opt().unwrap_or(0),
    });
    let _ = publish_event(events, SUBJECT_READINESS_UPDATED, Uuid::now_v7(), payload)
        .await
        .map_err(|e| AnalyticsError::Store(e.to_string()))?;
    Ok(())
}

/// Publish `tf.analytics.gap.detected` event envelope via NATS JetStream.
#[allow(clippy::too_many_arguments)]
pub async fn publish_gap_detected(
    events: &dyn EventPublisher,
    gap_id: Uuid,
    trade_date: NaiveDate,
    exchange: &str,
    underlying: &str,
    gap_kind: GapKind,
    severity: GapSeverity,
    duration_secs: i32,
    strategy: BackfillStrategy,
) -> Result<(), AnalyticsError> {
    let payload = serde_json::json!({
        "gap_id": gap_id,
        "trade_date": trade_date.to_string(),
        "exchange": exchange,
        "underlying": underlying,
        "gap_kind": gap_kind.as_sql(),
        "severity": severity.as_sql(),
        "duration_secs": duration_secs,
        "backfill_strategy": strategy.as_sql(),
    });
    let _ = publish_event(events, SUBJECT_GAP_DETECTED, Uuid::now_v7(), payload)
        .await
        .map_err(|e| AnalyticsError::Store(e.to_string()))?;
    Ok(())
}
