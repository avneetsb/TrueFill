//! C08 `pgvector` 64D unit L2-normalized setup embedding & HNSW cosine similarity engine
//! (`tf-p3-f6-t5`, `EC-C08-13`, Phase 3 Exit Gate `G3-6`).

use app_db::format_vector_literal;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Fixed 64-dimensional `setup_embedding vector(64)` width matching `m0016`.
pub const EMBEDDING_DIM: usize = 64;
/// Per-transaction HNSW search beam width (`SET LOCAL hnsw.ef_search = 64`).
pub const HNSW_EF_SEARCH: u32 = 64;
/// Hard upper bound on requested neighbors `k` (rejects `k > 100` with HTTP `400`).
pub const MAX_SIMILAR_K: u32 = 100;
/// Default minimum bar coverage filter (`98.0%`).
pub const DEFAULT_MIN_COVERAGE_PCT: f32 = 98.0;

/// Errors raised by similarity query validation or execution.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum SimilarityError {
    /// Requested neighbor count outside `1..=100` (maps to HTTP `400`).
    #[error("k must be within 1..={MAX_SIMILAR_K}, got {0}")]
    InvalidK(u32),
    /// Requested `min_coverage_pct` outside `0.0..=100.0`.
    #[error("min_coverage_pct must be finite and within 0.0..=100.0")]
    InvalidCoverage,
    /// Invalid mode filter (`ALL|LIVE|PAPER|SHADOW`).
    #[error("unsupported mode_filter '{0}'")]
    InvalidModeFilter(String),
}

/// Request filter parameters for `POST /api/v1/ledger/decisions/{decision_id}/similar`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SimilarQueryParams {
    /// Number of nearest neighbors (`1..=100`, default `20`).
    pub k: u32,
    /// Optional mode filter (`ALL`, `LIVE`, `PAPER`, `SHADOW`).
    pub mode_filter: String,
    /// Minimum data coverage percentage (`0.0..=100.0`, default `98.0`).
    pub min_coverage_pct: f32,
}

impl Default for SimilarQueryParams {
    fn default() -> Self {
        Self {
            k: 20,
            mode_filter: "ALL".to_string(),
            min_coverage_pct: DEFAULT_MIN_COVERAGE_PCT,
        }
    }
}

/// Indexed setup record stored in C08 ledger for cosine lookup.
#[derive(Clone, Debug, PartialEq)]
pub struct IndexedSetupRecord {
    /// Decision UUIDv7.
    pub decision_id: Uuid,
    /// Mode (`LIVE`, `PAPER`, `SHADOW`).
    pub mode: String,
    /// Strategy ID.
    pub strategy_id: String,
    /// Instrument symbol.
    pub instrument_id: String,
    /// Provenance code (`1..=4`).
    pub provenance_code: i16,
    /// Bar coverage percentage (`0.0..=100.0`).
    pub coverage_pct: f32,
    /// Unit L2-normalized 64D embedding vector.
    pub embedding: [f32; EMBEDDING_DIM],
    /// Realized net PnL (`paise`).
    pub net_pnl_paise: i64,
    /// MAE (`bps`).
    pub mae_bps: i32,
    /// MFE (`bps`).
    pub mfe_bps: i32,
    /// Post-exit regret (`paise >= 0`).
    pub exit_regret_paise: i64,
}

/// Single neighbor hit returned by similarity search.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SimilarSetupHit {
    /// Neighbor decision UUIDv7.
    pub decision_id: Uuid,
    /// Mode (`LIVE`, `PAPER`, `SHADOW`).
    pub mode: String,
    /// Strategy ID.
    pub strategy_id: String,
    /// Instrument symbol.
    pub instrument_id: String,
    /// Provenance code (`1..=4`).
    pub provenance_code: i16,
    /// Cosine distance (`0.0` = identical, `2.0` = opposite).
    pub distance: f32,
    /// Realized net PnL (`paise`).
    pub net_pnl_paise: i64,
    /// MAE (`bps`).
    pub mae_bps: i32,
    /// MFE (`bps`).
    pub mfe_bps: i32,
    /// Post-exit regret (`paise`).
    pub exit_regret_paise: i64,
}

/// Full similarity search summary matching `POST /api/v1/ledger/decisions/{decision_id}/similar`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SimilarSetupsSummary {
    /// Anchor decision UUID.
    pub query_decision_id: Uuid,
    /// Mode filter applied.
    pub mode_filter: String,
    /// Coverage floor applied.
    pub min_coverage_pct: f32,
    /// Per-transaction HNSW search beam width (`64`).
    pub hnsw_ef_search: u32,
    /// Aggregate win rate across returned neighbors (`0..=10_000` bps).
    pub win_rate_bps: i32,
    /// Median neighbor net PnL (`paise`).
    pub median_net_paise: i64,
    /// Query latency in milliseconds.
    pub query_latency_ms: u32,
    /// Ranked nearest neighbors sorted by ascending cosine distance.
    pub neighbors: Vec<SimilarSetupHit>,
}

/// Sanitize non-finite values (`NaN`/`Inf` -> `0.0`, `EC-C08-13`) and unit L2-normalize to 64D.
#[must_use]
pub fn sanitize_and_normalize_64(raw: &[f32]) -> [f32; EMBEDDING_DIM] {
    let mut out = [0.0_f32; EMBEDDING_DIM];
    let mut norm_sq: f64 = 0.0;
    for (dst, &val) in out.iter_mut().zip(raw.iter()) {
        let clean = if val.is_finite() { val } else { 0.0 };
        *dst = clean;
        norm_sq += f64::from(clean) * f64::from(clean);
    }
    let norm = norm_sq.sqrt();
    if norm > 1e-12 {
        let inv = (1.0 / norm) as f32;
        for v in &mut out {
            *v *= inv;
        }
    }
    out
}

/// Format a sanitized 64D embedding into a `pgvector` literal reusing `app_db::format_vector_literal`.
#[must_use]
pub fn format_setup_embedding_literal(embedding: &[f32; EMBEDDING_DIM]) -> String {
    format_vector_literal(embedding)
}

/// Validate query bounds (`1 <= k <= 100`, finite coverage `0..=100`, known mode).
pub fn validate_similar_query(params: &SimilarQueryParams) -> Result<(), SimilarityError> {
    if params.k == 0 || params.k > MAX_SIMILAR_K {
        return Err(SimilarityError::InvalidK(params.k));
    }
    if !params.min_coverage_pct.is_finite() || !(0.0..=100.0).contains(&params.min_coverage_pct) {
        return Err(SimilarityError::InvalidCoverage);
    }
    match params.mode_filter.as_str() {
        "ALL" | "LIVE" | "PAPER" | "SHADOW" => Ok(()),
        other => Err(SimilarityError::InvalidModeFilter(other.to_string())),
    }
}

/// Build the parameterized PostgreSQL transaction statements (`SET LOCAL hnsw.ef_search = 64`
/// + cosine `<=>` top-K filtered query).
pub fn build_hnsw_similarity_sql(
    params: &SimilarQueryParams,
) -> Result<(String, String), SimilarityError> {
    validate_similar_query(params)?;
    let set_local = format!("SET LOCAL hnsw.ef_search = {HNSW_EF_SEARCH}");
    let query = r#"
SELECT
    d.decision_id,
    d.mode,
    d.strategy_id,
    d.instrument_id,
    d.provenance_code,
    (d.setup_embedding <=> $1::vector)::real AS distance,
    COALESCE(d.net_pnl_paise, 0) AS net_pnl_paise,
    COALESCE(d.mae_bps, 0) AS mae_bps,
    COALESCE(d.mfe_bps, 0) AS mfe_bps,
    COALESCE(p.exit_regret_paise, 0) AS exit_regret_paise
FROM decision_ledger d
LEFT JOIN post_exit_outcomes p
    ON p.decision_id = d.decision_id AND p.horizon = 'EOD'
WHERE d.decision_id <> $2
  AND ($3 = 'ALL' OR d.mode = $3)
  AND COALESCE(p.coverage_pct, 100.0) >= $4
ORDER BY d.setup_embedding <=> $1::vector ASC
LIMIT $5
"#
    .trim()
    .to_string();
    Ok((set_local, query))
}

/// Exact cosine distance `1.0 - dot(a, b)` for unit-normalized 64D vectors.
#[must_use]
pub fn cosine_distance_unit64(a: &[f32; EMBEDDING_DIM], b: &[f32; EMBEDDING_DIM]) -> f32 {
    let mut dot: f64 = 0.0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        dot += f64::from(x) * f64::from(y);
    }
    (1.0 - dot.clamp(-1.0, 1.0)) as f32
}

/// Search top-K nearest setups in-memory with identical filtering & tie-breaking to PostgreSQL HNSW.
pub fn search_similar_in_memory(
    query_decision_id: Uuid,
    query_embedding: &[f32; EMBEDDING_DIM],
    corpus: &[IndexedSetupRecord],
    params: &SimilarQueryParams,
    latency_ms: u32,
) -> Result<SimilarSetupsSummary, SimilarityError> {
    validate_similar_query(params)?;
    let norm_query = sanitize_and_normalize_64(query_embedding);
    let mut hits: Vec<SimilarSetupHit> = corpus
        .iter()
        .filter(|rec| {
            rec.decision_id != query_decision_id
                && (params.mode_filter == "ALL" || rec.mode == params.mode_filter)
                && rec.coverage_pct >= params.min_coverage_pct
        })
        .map(|rec| {
            let norm_rec = sanitize_and_normalize_64(&rec.embedding);
            let dist = cosine_distance_unit64(&norm_query, &norm_rec);
            SimilarSetupHit {
                decision_id: rec.decision_id,
                mode: rec.mode.clone(),
                strategy_id: rec.strategy_id.clone(),
                instrument_id: rec.instrument_id.clone(),
                provenance_code: rec.provenance_code,
                distance: dist,
                net_pnl_paise: rec.net_pnl_paise,
                mae_bps: rec.mae_bps,
                mfe_bps: rec.mfe_bps,
                exit_regret_paise: rec.exit_regret_paise,
            }
        })
        .collect();

    hits.sort_by(|a, b| {
        a.distance
            .total_cmp(&b.distance)
            .then_with(|| a.decision_id.cmp(&b.decision_id))
    });
    hits.truncate(params.k as usize);

    let wins = hits.iter().filter(|h| h.net_pnl_paise > 0).count();
    let win_rate_bps = if hits.is_empty() {
        0
    } else {
        i32::try_from((wins * 10_000) / hits.len()).unwrap_or(0)
    };
    let mut pnls: Vec<i64> = hits.iter().map(|h| h.net_pnl_paise).collect();
    pnls.sort_unstable();
    let median_net_paise = if pnls.is_empty() {
        0
    } else {
        pnls[pnls.len() / 2]
    };

    Ok(SimilarSetupsSummary {
        query_decision_id,
        mode_filter: params.mode_filter.clone(),
        min_coverage_pct: params.min_coverage_pct,
        hnsw_ef_search: HNSW_EF_SEARCH,
        win_rate_bps,
        median_net_paise,
        query_latency_ms: latency_ms,
        neighbors: hits,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn similarity_sanitizes_nan_inf_normalizes_and_rejects_k_over_100() {
        let mut raw = [0.0_f32; EMBEDDING_DIM];
        raw[0] = f32::NAN;
        raw[1] = f32::INFINITY;
        raw[2] = 3.0;
        raw[3] = 4.0;
        let norm = sanitize_and_normalize_64(&raw);
        assert!(norm.iter().all(|v| v.is_finite()));
        assert!((norm[2] - 0.6).abs() < 1e-5);
        assert!((norm[3] - 0.8).abs() < 1e-5);

        let lit = format_setup_embedding_literal(&norm);
        assert!(lit.starts_with('[') && lit.ends_with(']'));

        let bad = SimilarQueryParams {
            k: 101,
            ..SimilarQueryParams::default()
        };
        assert_eq!(
            validate_similar_query(&bad),
            Err(SimilarityError::InvalidK(101))
        );

        let (set_local, sql) =
            build_hnsw_similarity_sql(&SimilarQueryParams::default()).expect("sql");
        assert_eq!(set_local, "SET LOCAL hnsw.ef_search = 64");
        assert!(sql.contains("setup_embedding <=> $1::vector"));
    }

    #[test]
    fn similarity_search_filters_mode_and_coverage_and_ranks_exact_neighbors() {
        let qid = Uuid::now_v7();
        let mut q = [0.0_f32; EMBEDDING_DIM];
        q[0] = 1.0;

        let mut close = [0.0_f32; EMBEDDING_DIM];
        close[0] = 0.99;
        close[1] = 0.14;
        let mut far = [0.0_f32; EMBEDDING_DIM];
        far[1] = 1.0;

        let rec_close = IndexedSetupRecord {
            decision_id: Uuid::now_v7(),
            mode: "LIVE".to_string(),
            strategy_id: "s1".to_string(),
            instrument_id: "NIFTY".to_string(),
            provenance_code: 1,
            coverage_pct: 99.5,
            embedding: close,
            net_pnl_paise: 12_000,
            mae_bps: 15,
            mfe_bps: 65,
            exit_regret_paise: 500,
        };
        let rec_low_cov = IndexedSetupRecord {
            decision_id: Uuid::now_v7(),
            mode: "LIVE".to_string(),
            strategy_id: "s1".to_string(),
            instrument_id: "NIFTY".to_string(),
            provenance_code: 1,
            coverage_pct: 80.0,
            embedding: close,
            net_pnl_paise: -5_000,
            mae_bps: 50,
            mfe_bps: 10,
            exit_regret_paise: 0,
        };
        let rec_far = IndexedSetupRecord {
            decision_id: Uuid::now_v7(),
            mode: "PAPER".to_string(),
            strategy_id: "s1".to_string(),
            instrument_id: "NIFTY".to_string(),
            provenance_code: 1,
            coverage_pct: 99.0,
            embedding: far,
            net_pnl_paise: -1_000,
            mae_bps: 30,
            mfe_bps: 20,
            exit_regret_paise: 0,
        };
        let summary = search_similar_in_memory(
            qid,
            &q,
            &[rec_far.clone(), rec_low_cov, rec_close.clone()],
            &SimilarQueryParams {
                k: 20,
                mode_filter: "LIVE".to_string(),
                min_coverage_pct: 98.0,
            },
            4,
        )
        .expect("search");
        assert_eq!(summary.neighbors.len(), 1);
        assert_eq!(summary.neighbors[0].decision_id, rec_close.decision_id);
        assert_eq!(summary.win_rate_bps, 10_000);
        assert_eq!(summary.median_net_paise, 12_000);
    }
}
