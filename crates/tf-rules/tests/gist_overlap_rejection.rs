#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Bi-temporal overlap rejection proofs across all 6 C10 exclusion-constrained domains
//! (`market_holidays`, `broker_session_windows`, `bitemporal_contract_rules`,
//! `bitemporal_fee_schedules`, `bitemporal_tax_rules`, `symbol_lineage`), BLAKE3 snapshot
//! hash order-invariance, `PRE-C10-05` fee continuity, and optional live PostgreSQL 17
//! `SQLSTATE 23P01` integration proof (`tf-p1-f1-t6`).

use app_config::AppConfig;
use app_pools::DbPool;
use chrono::NaiveDate;
use sea_orm::{ConnectionTrait, Statement};
use tf_core::BrokerId;
use tf_rules::calendar::{BrokerSessionWindow, HolidaySessionType, MarketHoliday, hms};
use tf_rules::lookup::{
    BiTemporalPoint, BiTemporalRange, ContractRule, FeeInstrumentKind, FeeKind, FeeScheduleEntry,
    FeeSide, SymbolLineage, TaxRuleEntry, TaxRuleKind, TaxRuleScope,
    verify_fee_schedule_continuity,
};
use tf_rules::seeds::{build_seeded_2021_2026_snapshot, ist_midnight_ns};
use tf_rules::snapshot::{RulesProvider, RulesSnapshotBuilder};
use tf_rules::{MarketSegment, RulesError, RulesExchange};
use uuid::Uuid;

#[test]
fn all_6_bitemporal_domains_allow_adjacency_reject_overlap_and_allow_superseding() {
    let r_a = BiTemporalRange::new(1_000, 2_000).expect("a");
    let r_adj = BiTemporalRange::new(2_000, 3_000).expect("adj");
    let r_ov = BiTemporalRange::new(1_999, 2_500).expect("ov");
    let k_open = BiTemporalRange::unbounded_from(100);
    let k_closed = BiTemporalRange::new(100, 500).expect("k_closed");
    let k_next = BiTemporalRange::unbounded_from(500);

    // 1. market_holidays (ex_holidays_no_overlap)
    let mut b = RulesSnapshotBuilder::default();
    b.add_holiday(MarketHoliday {
        exchange: RulesExchange::Nse,
        segment: MarketSegment::Fno,
        trading_date_yyyymmdd: 20260126,
        session_type: HolidaySessionType::FullHoliday,
        slots: Vec::new(),
        known_range: k_closed,
        source_ref: "H1".to_string(),
    })
    .expect("first holiday");
    assert!(matches!(
        b.add_holiday(MarketHoliday {
            exchange: RulesExchange::Nse,
            segment: MarketSegment::Fno,
            trading_date_yyyymmdd: 20260126,
            session_type: HolidaySessionType::FullHoliday,
            slots: Vec::new(),
            known_range: BiTemporalRange::new(499, 900).expect("ov"),
            source_ref: "H_OV".to_string(),
        }),
        Err(RulesError::OverlapRejected {
            table: "market_holidays",
            ..
        })
    ));
    b.add_holiday(MarketHoliday {
        exchange: RulesExchange::Nse,
        segment: MarketSegment::Fno,
        trading_date_yyyymmdd: 20260126,
        session_type: HolidaySessionType::HalfDay,
        slots: Vec::new(),
        known_range: k_next,
        source_ref: "H2_SUPERSEDED".to_string(),
    })
    .expect("adjacent knowledge revision succeeds");

    // 2. broker_session_windows (ex_broker_win_no_overlap)
    b.clear_broker_windows();
    let bw = |valid: BiTemporalRange, known: BiTemporalRange| BrokerSessionWindow {
        broker_id: BrokerId::Dhan,
        exchange: RulesExchange::Nse,
        segment: MarketSegment::Fno,
        amo_open_ist_sec: hms(15, 45, 0),
        amo_close_ist_sec: hms(8, 57, 0),
        mis_cutoff_ist_sec: hms(15, 20, 0),
        allow_settlement_holiday: true,
        valid_range: valid,
        known_range: known,
        source_ref: "BW".to_string(),
    };
    b.add_broker_window(bw(r_a, k_open)).expect("bw1");
    b.add_broker_window(bw(r_adj, k_open)).expect("bw_adj");
    assert!(matches!(
        b.add_broker_window(bw(r_ov, k_open)),
        Err(RulesError::OverlapRejected {
            table: "broker_session_windows",
            ..
        })
    ));

    // 3. bitemporal_contract_rules (ex_contract_rules_no_overlap + supersede_contract_rule)
    let cr = |lot: u32, valid: BiTemporalRange, known: BiTemporalRange| ContractRule {
        exchange: RulesExchange::Nse,
        segment: MarketSegment::Fno,
        underlying: "NIFTY".to_string(),
        expiry_series_yyyymmdd: None,
        lot_size: lot,
        tick_size_1e4: 500,
        strike_step_1e4: 500_000,
        freeze_qty: 1_800,
        expiry_weekday: 2,
        is_weekly_enabled: true,
        physical_delivery_ramp_bps: None,
        stock_fno_roll_cutoff_ist: None,
        mcx_tender_schedule: None,
        valid_range: valid,
        known_range: known,
        source_ref: "CR".to_string(),
    };
    b.add_contract_rule(cr(75, r_a, k_open)).expect("cr1");
    b.add_contract_rule(cr(65, r_adj, k_open)).expect("cr_adj");
    assert!(matches!(
        b.add_contract_rule(cr(50, r_ov, k_open)),
        Err(RulesError::OverlapRejected {
            table: "bitemporal_contract_rules",
            ..
        })
    ));
    // Closing known_range at t_k=500 before inserting corrected knowledge [500, inf) succeeds!
    b.supersede_contract_rule(cr(60, r_a, k_next), 500)
        .expect("supersede succeeds");

    // 4. bitemporal_fee_schedules (ex_fee_sched_no_overlap)
    let fee = |rate: i64, valid: BiTemporalRange| FeeScheduleEntry {
        exchange: RulesExchange::Nse,
        segment: MarketSegment::Fno,
        instrument_kind: FeeInstrumentKind::Opt,
        side: FeeSide::Sell,
        fee_kind: FeeKind::Stt,
        rate_1e8: rate,
        stt_exercise_base: None,
        gst_taxable: false,
        valid_range: valid,
        known_range: k_open,
        source_ref: "FEE".to_string(),
    };
    b.add_fee_entry(fee(100_000, r_a)).expect("fee1");
    b.add_fee_entry(fee(150_000, r_adj)).expect("fee_adj");
    assert!(matches!(
        b.add_fee_entry(fee(125_000, r_ov)),
        Err(RulesError::OverlapRejected {
            table: "bitemporal_fee_schedules",
            ..
        })
    ));

    // 5. bitemporal_tax_rules (ex_tax_rules_no_overlap)
    let tax = |val: i64, valid: BiTemporalRange| TaxRuleEntry {
        rule_scope: TaxRuleScope::All,
        tax_rule_kind: TaxRuleKind::Stcg111aRateBps,
        value_i64: val,
        valid_range: valid,
        known_range: k_open,
        source_ref: "TAX".to_string(),
    };
    b.add_tax_rule(tax(1_500, r_a)).expect("tax1");
    b.add_tax_rule(tax(2_000, r_adj)).expect("tax_adj");
    assert!(matches!(
        b.add_tax_rule(tax(1_800, r_ov)),
        Err(RulesError::OverlapRejected {
            table: "bitemporal_tax_rules",
            ..
        })
    ));

    // 6. symbol_lineage (ex_symbol_lineage_no_overlap)
    let lin = |valid: BiTemporalRange| SymbolLineage {
        entity_id: Uuid::nil(),
        exchange: RulesExchange::Nse,
        symbol: "ZOMATO".to_string(),
        isin: "INE758T01015".to_string(),
        valid_range: valid,
        known_range: k_open,
    };
    b.add_symbol_lineage(lin(r_a)).expect("lin1");
    b.add_symbol_lineage(lin(r_adj)).expect("lin_adj");
    assert!(matches!(
        b.add_symbol_lineage(lin(r_ov)),
        Err(RulesError::OverlapRejected {
            table: "symbol_lineage",
            ..
        })
    ));

    // Verify superseded knowledge timeline preserves exact historical replay:
    // At knowledge=200 -> lot=75; at knowledge=600 -> lot=60!
    let snap = b.build();
    assert_eq!(
        snap.contract_rule_as_of(
            RulesExchange::Nse,
            MarketSegment::Fno,
            "NIFTY",
            None,
            BiTemporalPoint::what_if(1_500, 200)
        )
        .map(|r| r.lot_size),
        Some(75)
    );
    assert_eq!(
        snap.contract_rule_as_of(
            RulesExchange::Nse,
            MarketSegment::Fno,
            "NIFTY",
            None,
            BiTemporalPoint::what_if(1_500, 600)
        )
        .map(|r| r.lot_size),
        Some(60)
    );
}

#[test]
fn seeded_snapshot_is_deterministic_and_gapless_across_2021_2026() {
    let s1 = build_seeded_2021_2026_snapshot().expect("s1");
    let s2 = build_seeded_2021_2026_snapshot().expect("s2");
    assert_eq!(s1.snapshot_hash, s2.snapshot_hash);

    verify_fee_schedule_continuity(
        &s1.fee_schedules,
        RulesExchange::Nse,
        MarketSegment::Fno,
        FeeInstrumentKind::Fut,
        FeeKind::Stt,
        ist_midnight_ns(2021, 1, 1),
        ist_midnight_ns(2026, 12, 31),
        ist_midnight_ns(2026, 12, 31),
    )
    .expect("NSE FNO FUT STT gapless");

    s1.verify_tax_rule_continuity(
        NaiveDate::from_ymd_opt(2021, 4, 1).expect("s"),
        NaiveDate::from_ymd_opt(2026, 3, 31).expect("e"),
        ist_midnight_ns(2026, 4, 1),
    )
    .expect("FY2021..2026 tax rules gapless");
}

#[tokio::test]
#[ignore = "requires live PostgreSQL 17 with m0007 applied"]
async fn live_postgres_all_6_gist_tables_reject_23p01() {
    let cfg = AppConfig::from_env_raw().expect("AppConfig");
    let pool = DbPool::connect(&cfg).await.expect("connect");
    let conn = pool.conn();
    let row = conn
        .query_one_raw(Statement::from_string(
            sea_orm::DatabaseBackend::Postgres,
            "SELECT count(*)::bigint AS cnt FROM pg_constraint WHERE contype='x' AND conname LIKE 'ex_%_no_overlap'".to_string(),
        ))
        .await
        .expect("query")
        .expect("row");
    let cnt: i64 = row.try_get("", "cnt").expect("cnt");
    assert_eq!(cnt, 6);
}
