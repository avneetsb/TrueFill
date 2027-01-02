#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Integration tests for Decision Ledger Decision Replay, HNSW Similarity, Tagging, Export, and
//! `/api/v1/journal/*` Rollup/Comparison OpenAPI routes (`tf-p3-f6-t5`, `tf-p3-f7-t4`, `tf-p3-f7-t7`).

use api_gateway::build_phase2_test_gateway;
use api_gateway::journal::{
    JournalCalendarRespDto, JournalRollupsRespDto, ModelComparisonRespDto,
    PatchJournalTradeTagsRespDto, RlEvolutionRespDto, SUBJECT_JOURNAL_ROLLUPS_UPDATED,
    StrategyComparisonRespDto, TimingCounterfactualRespDto,
};
use api_gateway::ledger::{
    DecisionReplayDto, LatestPostMortemDto, LedgerDecisionPageDto, LedgerDecisionRowDto,
    LedgerExportHandleDto, SEEDED_DECISION_ID, SimilarDecisionsRespDto,
};
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use tower::ServiceExt;

async fn read_json<T: serde::de::DeserializeOwned>(resp: axum::response::Response) -> T {
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    serde_json::from_slice(&bytes).expect("valid json response")
}

#[tokio::test]
async fn ledger_replay_api_covers_decisions_replay_similar_immutable_tags_postmortem_and_exports() {
    let gw = build_phase2_test_gateway().expect("test gateway");
    let key = gw.config.owner_api_key.expose();

    // 1. GET /api/v1/ledger/decisions
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/ledger/decisions?limit=10")
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let page: LedgerDecisionPageDto = read_json(resp).await;
    assert!(page.items.len() >= 3);

    // 2. GET /api/v1/ledger/decisions/{id}/replay?include_ghost_ticks=true
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!(
                    "/api/v1/ledger/decisions/{SEEDED_DECISION_ID}/replay?include_ghost_ticks=true"
                ))
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let replay: DecisionReplayDto = read_json(resp).await;
    assert_eq!(replay.waterfall.discrepancy_paise, 0);
    assert!(!replay.ghost_ticks.is_empty());
    assert!(!replay.post_exit_outcomes.is_empty());

    // 3. POST /api/v1/ledger/decisions/{id}/similar — valid k=20 succeeds; k=101 returns 400
    let resp_ok = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!(
                    "/api/v1/ledger/decisions/{SEEDED_DECISION_ID}/similar"
                ))
                .header("x-api-key", key)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"k":20,"mode_filter":"PAPER","min_coverage_pct":98.0}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_ok.status(), StatusCode::OK);
    let sim: SimilarDecisionsRespDto = read_json(resp_ok).await;
    assert_eq!(sim.hnsw_ef_search, 64);
    assert!(!sim.neighbors.is_empty());

    let resp_bad = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!(
                    "/api/v1/ledger/decisions/{SEEDED_DECISION_ID}/similar"
                ))
                .header("x-api-key", key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"k":101}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_bad.status(), StatusCode::BAD_REQUEST);

    // 4. PATCH .../tags — financial override rejected with 403; tag-only succeeds
    let resp_403 = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!(
                    "/api/v1/ledger/decisions/{SEEDED_DECISION_ID}/tags"
                ))
                .header("x-api-key", key)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"operator_tags":["tamper"],"net_pnl_paise":999999}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_403.status(), StatusCode::FORBIDDEN);

    let resp_tags = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!(
                    "/api/v1/ledger/decisions/{SEEDED_DECISION_ID}/tags"
                ))
                .header("x-api-key", key)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"operator_tags":["A+","trend"],"operator_notes":"Reviewed"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_tags.status(), StatusCode::OK);
    let updated: LedgerDecisionRowDto = read_json(resp_tags).await;
    assert_eq!(updated.operator_tags, vec!["A+", "trend"]);

    // 5. GET /api/v1/ledger/postmortems/latest
    let resp_pm = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/ledger/postmortems/latest")
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_pm.status(), StatusCode::OK);
    let pm: LatestPostMortemDto = read_json(resp_pm).await;
    assert!(pm.hallucination_guard_passed);

    // 6. POST /api/v1/ledger/exports
    let resp_exp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/ledger/exports")
                .header("x-api-key", key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"format":"PARQUET","mode_filter":"ALL"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_exp.status(), StatusCode::OK);
    let exp: LedgerExportHandleDto = read_json(resp_exp).await;
    assert_eq!(exp.sha256_hex.len(), 64);
    assert_eq!(exp.format, "PARQUET");
}

#[tokio::test]
async fn journal_api_serves_rollups_calendar_timing_comparisons_rl_evolution_and_tags() {
    let gw = build_phase2_test_gateway().expect("test gateway");
    let key = gw.config.owner_api_key.expose();

    // 1. GET /api/v1/journal/rollups (FY yearly vs broker dim)
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/journal/rollups?period=yearly&calendar=fy&group_by=broker")
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let rollups: JournalRollupsRespDto = read_json(resp).await;
    assert!(!rollups.rows.is_empty());
    for row in &rollups.rows {
        assert_eq!(
            row.gross_pnl_paise - row.total_fees_paise,
            row.net_pnl_paise
        );
    }

    // 2. GET /api/v1/journal/calendar
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/journal/calendar")
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let cal: JournalCalendarRespDto = read_json(resp).await;
    assert_eq!(cal.days.len(), 3);

    // 3. GET /api/v1/journal/trades/{id}/timing-counterfactual
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!(
                    "/api/v1/journal/trades/{SEEDED_DECISION_ID}/timing-counterfactual"
                ))
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let tc: TimingCounterfactualRespDto = read_json(resp).await;
    assert!(tc.compact_row_bytes <= 108);
    assert_eq!(tc.entry_curve.len(), 10);
    assert_eq!(tc.exit_curve.len(), 13);
    assert!(tc.exit_curve.iter().any(|p| p.stopped_out));

    // 4. GET /api/v1/journal/comparisons/models & strategies & rl-evolution
    let resp_m = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/journal/comparisons/models")
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_m.status(), StatusCode::OK);
    let models: ModelComparisonRespDto = read_json(resp_m).await;
    assert!(models.rows.iter().any(|r| r.is_rule_only_baseline));

    let resp_s = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/journal/comparisons/strategies")
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_s.status(), StatusCode::OK);
    let strats: StrategyComparisonRespDto = read_json(resp_s).await;
    assert_eq!(strats.rows.len(), 2);
    assert!(strats.rows[0].net_pnl_paise >= strats.rows[1].net_pnl_paise);

    let resp_rl = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/journal/rl-evolution")
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_rl.status(), StatusCode::OK);
    let rl: RlEvolutionRespDto = read_json(resp_rl).await;
    assert_eq!(rl.snapshots.len(), 2);

    // 5. PATCH /api/v1/journal/trades/{id}/tags emits tf.journal.rollups.updated
    let resp_pt = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/journal/trades/{SEEDED_DECISION_ID}/tags"))
                .header("x-api-key", key)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"playbook_tags":["ORB"],"mistake_tags":[],"notes":"Good follow-through"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_pt.status(), StatusCode::OK);
    let pt: PatchJournalTradeTagsRespDto = read_json(resp_pt).await;
    assert!(pt.rollup_refresh_emitted);
    let evs = gw.events.events.lock().await;
    assert!(
        evs.iter()
            .any(|(subj, _)| subj == SUBJECT_JOURNAL_ROLLUPS_UPDATED)
    );
}
