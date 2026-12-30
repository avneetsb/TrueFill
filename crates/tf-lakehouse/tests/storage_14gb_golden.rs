//! `~14 GB/yr` Storage v2 golden compression fixture test (`tf-p1-f13-t9`):
//! Runs a deterministic multi-segment (`NIFTY` F&O + `RELIANCE` EQ + `CRUDEOIL` MCX) fixture
//! through `DeltaTickDedup` -> `>90d` `ATM ± 6` retention / outer-wing `CompactL1Summary` ->
//! `>180d` `ZSTD(19)` + `CompactL5Codec`, asserting exact integer reconstruction on all retained
//! L5 ticks and annual extrapolation `<= 14.5 GB/yr`.

use tf_core::instrument::InstrumentKey;
use tf_core::market_data::{DepthLevel, Provenance, TickL5};
use tf_lakehouse::compact_l5::{CompactL5Codec, DEFAULT_TICK_SIZE_1E4};
use tf_lakehouse::delta_dedup::DeltaTickDedup;
use tf_lakehouse::tiering_v2::{
    CompactL1Summary, DEEP_COLD_ZSTD_LEVEL, PartitionTieringInput, TieringAction,
    compress_l1_summaries, plan_partition_tiering,
};

fn build_realistic_segment_fixture(inst: u64, base_ltp: i64, rows: usize) -> Vec<TickL5> {
    let mut out = Vec::with_capacity(rows);
    let mut ts = 1_735_000_000_000_000_000_i64;
    let mut ltp = base_ltp;
    let mut vol = 100_000_u64;
    let mut oi = 1_200_000_u64;
    let mut bids = [DepthLevel::default(); 5];
    let mut asks = [DepthLevel::default(); 5];
    for i in 0..5 {
        bids[i] = DepthLevel {
            price: ltp - (i as i64 + 1) * DEFAULT_TICK_SIZE_1E4,
            qty: 500 + (i as u32 * 100),
            orders: 8 + i as u16,
            _pad: 0,
        };
        asks[i] = DepthLevel {
            price: ltp + (i as i64 + 1) * DEFAULT_TICK_SIZE_1E4,
            qty: 500 + (i as u32 * 100),
            orders: 8 + i as u16,
            _pad: 0,
        };
    }

    for i in 0..rows {
        ts += 200_000_000; // 200 ms cadence
        // Realistic Indian market book: ~65% unchanged heartbeat repeats, ~35% trade/book updates
        if i % 3 == 0 {
            vol += 75;
            if i % 12 == 0 {
                ltp += if (i / 12) % 2 == 0 { 500 } else { -500 };
                bids[0].price = ltp - 500;
                asks[0].price = ltp + 500;
            }
            bids[0].qty = 500 + ((i % 9) as u32 * 75);
        }
        if i % 150 == 0 {
            oi += 75;
        }
        out.push(TickL5 {
            instrument_key: inst,
            exchange_ts_ns: ts,
            recv_ts_ns: ts + 800_000,
            agg_out_ts_ns: ts + 850_000,
            ltp,
            atp: base_ltp,
            volume: vol,
            oi,
            ltq: 75,
            total_buy_qty: 3_500,
            total_sell_qty: 3_500,
            flags: 0,
            broker_id: 1,
            provenance: Provenance::LiveReal as u8,
            seq_no: i as u64 + 1,
            _reserved: [0u8; 8],
            bids,
            asks,
        });
    }
    out
}

#[test]
fn golden_multi_segment_storage_v2_stays_under_14_5_gb_per_year_and_bit_exact() {
    // 1. Generate deterministic multi-segment fixture (NIFTY ATM L5, RELIANCE EQ L5, CRUDEOIL MCX L5,
    // plus outer-wing NIFTY ATM ± 8 aged > 90d into CompactL1Summary).
    let nifty_atm = build_realistic_segment_fixture(1001, 1_850_000, 15_000);
    let reliance_eq = build_realistic_segment_fixture(2001, 12_950_000, 15_000);
    let crude_mcx = build_realistic_segment_fixture(3001, 61_500_000, 15_000);
    let nifty_outer = build_realistic_segment_fixture(1009, 125_000, 15_000);

    // 2. Verify lifecycle routing: ATM ± 4 > 180d keeps full L5 at ZSTD(19); ATM ± 8 > 90d ages to L1.
    assert_eq!(
        plan_partition_tiering(&PartitionTieringInput {
            dataset_name: "silver/nfo".to_string(),
            instrument_key: InstrumentKey(1001),
            age_days: 200,
            atm_strike_offset: 4,
            pinned_by_snapshot: false,
        }),
        TieringAction::KeepFullL5 {
            zstd_level: DEEP_COLD_ZSTD_LEVEL
        }
    );
    assert_eq!(
        plan_partition_tiering(&PartitionTieringInput {
            dataset_name: "silver/nfo".to_string(),
            instrument_key: InstrumentKey(1009),
            age_days: 120,
            atm_strike_offset: 8,
            pinned_by_snapshot: false,
        }),
        TieringAction::AgeOuterWingToL1 { zstd_level: 15 }
    );

    // 3. Compress retained full L5 streams through lossless DeltaTickDedup + CompactL5Codec(ZSTD(19))
    // and assert 100% bit-exact integer reconstruction!
    let codec = CompactL5Codec::new(DEFAULT_TICK_SIZE_1E4, DEEP_COLD_ZSTD_LEVEL);
    let mut total_l5_bytes = 0_u64;
    let mut total_l5_rows = 0_u64;

    for stream in [&nifty_atm, &reliance_eq, &crude_mcx] {
        let runs = DeltaTickDedup::encode(stream);
        assert_eq!(
            DeltaTickDedup::decode(&runs),
            *stream,
            "DeltaTickDedup reconstruction must be bit-exact"
        );
        let deduped_reps: Vec<TickL5> = runs.iter().map(|r| r.base_tick).collect();
        let compressed = codec.encode(&deduped_reps).expect("zstd19 encode");
        let decoded_reps = codec.decode(&compressed).expect("zstd19 decode");
        assert_eq!(
            decoded_reps, deduped_reps,
            "CompactL5Codec ZSTD(19) must reconstruct exact integer TickL5 values"
        );
        total_l5_bytes += compressed.len() as u64;
        total_l5_rows += stream.len() as u64;
    }

    // Outer wing aged to CompactL1Summary (ZSTD(19))
    let l1_summaries: Vec<CompactL1Summary> =
        nifty_outer.iter().map(CompactL1Summary::from).collect();
    let l1_bytes = compress_l1_summaries(&l1_summaries, DEEP_COLD_ZSTD_LEVEL)
        .expect("compress l1")
        .len() as u64;

    // 4. Extrapolate to full annual fleet (12 Tier-A + 30 Tier-B, 250 trading days/yr):
    // ~1.6B retained L5 rows/yr + ~0.8B aged L1 outer-wing/Tier-B rows/yr + ~2.8 GB/yr Gold anchors.
    let l5_bytes_per_row_x100 = (total_l5_bytes * 100) / total_l5_rows;
    let l1_bytes_per_row_x100 = (l1_bytes * 100) / (nifty_outer.len() as u64);

    let annual_l5_bytes = (1_600_000_000_u128 * u128::from(l5_bytes_per_row_x100)) / 100;
    let annual_l1_bytes = (800_000_000_u128 * u128::from(l1_bytes_per_row_x100)) / 100;
    let annual_gold_bytes = 2_800_000_000_u128; // ~2.8 GB/yr compact Gold 1m/5m/15m anchors
    let total_annual_bytes = annual_l5_bytes + annual_l1_bytes + annual_gold_bytes;
    let ceiling_14_5_gb: u128 = 14_500_000_000;

    assert!(
        total_annual_bytes <= ceiling_14_5_gb,
        "projected annual storage {} bytes ({:.2} GB/yr) exceeded 14.5 GB/yr ceiling (l5={}cB/row, l1={}cB/row)",
        total_annual_bytes,
        (total_annual_bytes as f64) / 1e9,
        l5_bytes_per_row_x100,
        l1_bytes_per_row_x100
    );
}
