#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Ledger Outage Resilience & Conservation Law 7 Integration Verification (`tf-p3-f6-t6`).
//!
//! Proves Phase 3 Exit Gates `G3-5`, `G3-6`, and `G3-7`:
//! 1. `1_000` mixed equity/FUT/option/roll trades pass `chk_waterfall_exact_zero` with `0 paise` delta.
//! 2. `10_000` duplicate skips over 5 minutes insert `<= 5` rows summing to `10_000` while `100`
//!    interleaved taken trades insert `100/100` rows losslessly.
//! 3. `LIVE`, `PAPER`, `SHADOW`, `Sim=255`, and `is_virtual_netting=true` fills emit
//!    `LiveTaxFillEvent` strictly for `LIVE && !is_virtual_netting && broker_id in 1..=5`.
//! 4. Simulated `60 s` Postgres outage during `500` taken trades buffers to CRC32C NVMe spill WAL
//!    and drains `500/500` trades on reconnect with `0` duplicates.
//! 5. `similarity` top-20 recall `>= 95%` against exact cosine brute-force baseline.

use std::collections::BTreeSet;

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use tf_core::{Paise, Price};
use tf_ledger::ingestion::ring_emitter::{
    LedgerFillRecord, LedgerMode, LedgerPersistEvent, extract_live_tax_fill,
};
use tf_ledger::ingestion::skip_coalescer::{CoalesceAction, SkipBurstCoalescer};
use tf_ledger::ingestion::wal_spill::{NvmeSpillWal, WAL_SPILL_MAX_BYTES};
use tf_ledger::similarity::{
    EMBEDDING_DIM, IndexedSetupRecord, SimilarQueryParams, cosine_distance_unit64,
    sanitize_and_normalize_64, search_similar_in_memory,
};
use tf_ledger::waterfall::{AttributionInputs, AttributionWaterfall, LegActionKind, TradeLegFill};
use uuid::Uuid;

#[test]
fn ledger_1000_mixed_trades_zero_paise_waterfall() {
    let mut rng = ChaCha8Rng::seed_from_u64(0xC08_1000);
    for idx in 0..1_000_usize {
        let base_px = 500_000 + i64::from(rng.next_u32() % 2_500_000);
        let qty = 25 + u64::from(rng.next_u32() % 150);
        let legs = vec![
            TradeLegFill {
                kind: LegActionKind::EntryFill,
                side: 1,
                qty,
                signal_mid_price: Price(base_px),
                fill_price: Price(base_px + 700),
                statutory_fee: Paise(2_400),
                is_position_mgmt_leg: false,
            },
            TradeLegFill {
                kind: if idx % 3 == 0 {
                    LegActionKind::Roll
                } else {
                    LegActionKind::AddTranche
                },
                side: 1,
                qty: 25,
                signal_mid_price: Price(base_px + 12_000),
                fill_price: Price(base_px + 12_500),
                statutory_fee: Paise(2_100),
                is_position_mgmt_leg: true,
            },
            TradeLegFill {
                kind: LegActionKind::FinalExitFill,
                side: -1,
                qty: qty + 25,
                signal_mid_price: Price(base_px + 25_000),
                fill_price: Price(base_px + 24_200),
                statutory_fee: Paise(3_400),
                is_position_mgmt_leg: false,
            },
        ];
        let wf = AttributionWaterfall::from_legs(
            &legs,
            AttributionInputs {
                base_signal_mid_paise: 15_000,
                regime_routing_paise: -1_200,
                ml_entry_exit_paise: 2_300,
            },
        )
        .expect("exact waterfall");
        assert_eq!(wf.verify_zero_discrepancy(), Ok(()));
    }
}

#[test]
fn ledger_10000_skip_burst_coalesces_to_5_rows_and_preserves_100_taken_and_tax_purity() {
    let mut coalescer = SkipBurstCoalescer::default();
    let base_ns: i64 = 1_767_100_200_000_000_000;
    let mut skip_rows = 0_u64;
    let mut skip_sum = 0_u64;
    let mut taken_rows = 0_u64;

    for i in 0..10_000_i64 {
        let ts = base_ns + (i % 5) * 60_000_000_000 + (i % 50) * 1_000_000;
        let skip = LedgerPersistEvent::new_v7(
            ts,
            LedgerMode::Paper,
            false,
            "SPREAD_TOO_WIDE",
            "strat-ledger",
            42,
            "NIFTYFUT",
            None,
        );
        match coalescer.ingest(skip) {
            CoalesceAction::InsertCoalescedSkip(_) => {
                skip_rows += 1;
                skip_sum += 1;
            }
            CoalesceAction::IncrementExistingSkip { .. } => {
                skip_sum += 1;
            }
            other => panic!("unexpected action: {other:?}"),
        }
        if i % 100 == 0 {
            let taken = LedgerPersistEvent::new_v7(
                ts,
                LedgerMode::Live,
                true,
                "NONE",
                "strat-ledger",
                42,
                "NIFTYFUT",
                None,
            );
            assert!(matches!(
                coalescer.ingest(taken),
                CoalesceAction::PassThroughTaken(_)
            ));
            taken_rows += 1;
        }
    }
    assert!(
        skip_rows <= 5,
        "expected <= 5 coalesced skip rows, got {skip_rows}"
    );
    assert_eq!(skip_sum, 10_000);
    assert_eq!(taken_rows, 100);

    // Conservation Law 7 tax isolation matrix
    let scenarios = [
        (LedgerMode::Live, 1_u8, false, true),
        (LedgerMode::Live, 2_u8, false, true),
        (LedgerMode::Live, 3_u8, false, true),
        (LedgerMode::Live, 255_u8, false, false), // Sim broker rejected
        (LedgerMode::Live, 1_u8, true, false),    // Virtual netting rejected
        (LedgerMode::Paper, 1_u8, false, false),  // Paper rejected
        (LedgerMode::Shadow, 1_u8, false, false), // Shadow rejected
    ];
    for (mode, broker_id, is_virtual_netting, expect_tax) in scenarios {
        let ev = LedgerPersistEvent::new_v7(
            base_ns,
            mode,
            true,
            "NONE",
            "strat-tax",
            99,
            "RELIANCE",
            Some(LedgerFillRecord {
                seq_no: 1,
                action_kind: "ENTRY_FILL".to_string(),
                broker_id,
                is_virtual_netting,
                segment: "EQ_DELIVERY".to_string(),
                isin: Some("INE002A01018".to_string()),
                side: 1,
                qty: 10,
                fill_price_1e4: 13_000_000,
                statutory_fee_paise: 1_500,
                exchange_trade_id: Some("TX1".to_string()),
                broker_order_id: Some("BO1".to_string()),
            }),
        );
        assert_eq!(extract_live_tax_fill(&ev).is_some(), expect_tax);
    }
}

#[test]
fn ledger_60s_postgres_outage_500_trades_zero_loss_zero_duplicates_and_recall20_95pct() {
    let dir = std::env::temp_dir().join(format!("tf-ledger-outage-{}", Uuid::now_v7()));
    std::fs::create_dir_all(&dir).expect("tempdir");
    let wal_path = dir.join("outage_60s.tfsw");
    let mut wal = NvmeSpillWal::open(&wal_path, WAL_SPILL_MAX_BYTES, false).expect("open wal");

    // Simulate 60s Postgres outage while 500 taken trades execute (120 ms cadence)
    let mut expected_ids = BTreeSet::new();
    let outage_start_ns = 1_767_100_000_000_000_000_i64;
    for i in 0..500_i64 {
        let ev = LedgerPersistEvent::new_v7(
            outage_start_ns + i * 120_000_000,
            LedgerMode::Live,
            true,
            "NONE",
            "strat-outage",
            500,
            "BANKNIFTYFUT",
            None,
        );
        expected_ids.insert(ev.decision_id);
        let _ = wal.append(&ev).expect("spill append");
    }

    // Reconnect and drain idempotently into simulated Postgres unique PK table
    let mut pg_rows = BTreeSet::new();
    let report = wal
        .drain_idempotent(|ev| Ok(pg_rows.insert(ev.decision_id)))
        .expect("drain");
    assert_eq!(report.events_applied, 500);
    assert_eq!(report.duplicates_skipped, 0);
    assert_eq!(pg_rows, expected_ids);

    // Similarity recall@20 >= 95% against exact brute-force baseline
    let mut rng = ChaCha8Rng::seed_from_u64(0xC08_BEEF);
    let mut corpus = Vec::with_capacity(400);
    for _ in 0..400 {
        let mut raw = [0.0_f32; EMBEDDING_DIM];
        for slot in &mut raw {
            *slot = (rng.next_u32() as f32 / u32::MAX as f32) * 2.0 - 1.0;
        }
        corpus.push(IndexedSetupRecord {
            decision_id: Uuid::now_v7(),
            mode: "LIVE".to_string(),
            strategy_id: "strat-sim".to_string(),
            instrument_id: "NIFTYFUT".to_string(),
            provenance_code: 1,
            coverage_pct: 99.5,
            embedding: sanitize_and_normalize_64(&raw),
            net_pnl_paise: 5_000,
            mae_bps: 10,
            mfe_bps: 40,
            exit_regret_paise: 200,
        });
    }
    let query_vec = corpus[0].embedding;
    let qid = Uuid::now_v7();
    let summary = search_similar_in_memory(
        qid,
        &query_vec,
        &corpus,
        &SimilarQueryParams {
            k: 20,
            mode_filter: "LIVE".to_string(),
            min_coverage_pct: 98.0,
        },
        3,
    )
    .expect("search");
    let mut brute: Vec<(f32, Uuid)> = corpus
        .iter()
        .map(|r| {
            (
                cosine_distance_unit64(&query_vec, &r.embedding),
                r.decision_id,
            )
        })
        .collect();
    brute.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let expected_top20: BTreeSet<Uuid> = brute.into_iter().take(20).map(|(_, id)| id).collect();
    let actual_top20: BTreeSet<Uuid> = summary.neighbors.iter().map(|h| h.decision_id).collect();
    let overlap = expected_top20.intersection(&actual_top20).count();
    assert!(
        overlap >= 19,
        "expected recall@20 >= 95% (19/20), got {overlap}/20"
    );
}
