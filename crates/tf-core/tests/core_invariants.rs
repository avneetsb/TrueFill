#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! 7-group property and golden verification suite for `tf-core` (`tf-p0-f2-t8`).

use core::mem::{align_of, size_of};

use proptest::prelude::*;
use tf_core::time::{mcx_close_ist, nse_session_bounds, parse_yyyy_mm_dd, parse_yyyymmdd};
use tf_core::{
    BrokerId, BrokerTag18, ClientOrderId, DepthLevel, Exchange, InstrumentId, InstrumentKey,
    InstrumentKind, MoneyError, OrderIntent, Paise, Price, Provenance, SecretString,
    SecretStringExt, Segment, TickL5, cashflow_paise, decode_broker_tag, encode_broker_tag,
    round_half_even_i128, round_half_up_u128,
};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    // 1. Fixed-point rounding monotonicity and unbiased half-even symmetry
    #[test]
    fn prop_rounding_monotonic_and_unbiased(
        a in 0u64..1_000_000_000u64,
        b in 0u64..1_000_000_000u64,
        den in 1u64..10_000u64,
        sym in -1_000_000_000i64..1_000_000_000i64,
    ) {
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        let r_lo = round_half_up_u128(u128::from(lo), u128::from(den)).unwrap();
        let r_hi = round_half_up_u128(u128::from(hi), u128::from(den)).unwrap();
        prop_assert!(r_lo <= r_hi);

        let pos = round_half_even_i128(i128::from(sym), i128::from(den)).unwrap();
        let neg = round_half_even_i128(-i128::from(sym), i128::from(den)).unwrap();
        prop_assert_eq!(pos.0 + neg.0, 0);
    }

    // 3. InstrumentId parse/format roundtrip & InstrumentKey determinism
    #[test]
    fn prop_instrument_id_roundtrip_and_key_determinism(
        strike_steps in 1i64..5_000i64,
        is_call in any::<bool>(),
        day in 1u32..28u32,
        month in 1u32..12u32,
        year in 2024u32..2035u32,
    ) {
        let exp = year * 10_000 + month * 100 + day;
        let strike = strike_steps * 500_000;
        let kind = if is_call { InstrumentKind::Ce } else { InstrumentKind::Pe };
        let id = InstrumentId::new(Exchange::Nfo, "NIFTY", Segment::Opt, Some(exp), strike, kind).unwrap();
        let formatted = id.to_string();
        let reparsed: InstrumentId = formatted.parse().unwrap();
        prop_assert_eq!(&id, &reparsed);
        prop_assert_eq!(id.key(), reparsed.key());
        prop_assert_eq!(id.key(), InstrumentKey::from_canonical_str(&formatted));
    }

    // 5. ClientOrderId <-> BrokerTag18 bijection across modes/days/strategies/seq
    #[test]
    fn prop_order_id_broker_tag_bijection(
        mode_idx in 0u8..26u8,
        day_5 in 0u32..=99_999u32,
        strategy_2 in 0u8..=99u8,
        seq_8 in 0u32..=99_999_999u32,
    ) {
        let mode = (b'A' + mode_idx) as char;
        let id = ClientOrderId::from_parts(mode, day_5, strategy_2, seq_8).unwrap();
        let tag = encode_broker_tag(&id);
        let parsed_tag: BrokerTag18 = tag.as_str().parse().unwrap();
        prop_assert_eq!(parsed_tag, tag);
        let decoded = decode_broker_tag(&parsed_tag).unwrap();
        prop_assert_eq!(decoded, id);
    }

    // 6. SecretString redaction for arbitrary TEST_ONLY_ suffixes
    #[test]
    fn prop_secret_string_redacted(suffix in "[a-zA-Z0-9_-]{8,32}") {
        let raw = format!("TEST_ONLY_{suffix}");
        let secret = SecretString::new(&raw);
        let dbg = format!("{secret:?}");
        let disp = format!("{secret}");
        prop_assert!(!dbg.contains(&raw));
        prop_assert!(!disp.contains(&raw));
        prop_assert!(dbg.contains("[REDACTED]"));
        prop_assert_eq!(disp, "[REDACTED]");
        prop_assert!(secret.ct_eq(&SecretString::new(&raw)));
        prop_assert!(!secret.ct_eq(&SecretString::new("TEST_ONLY_different")));
    }
}

// 2. cashflow_paise overflow rejection on i64::MAX boundaries
#[test]
fn cashflow_overflow_rejected() {
    assert_eq!(
        cashflow_paise(i64::MAX, 2, Price(0), Price(i64::MAX)),
        Err(MoneyError::Overflow)
    );
    assert_eq!(
        cashflow_paise(1, 100, Price(10_000), Price(10_500)),
        Ok(Paise(500))
    );
}

// 4. TickL5 256 B / align(128) / zeroed reserved bytes
#[test]
fn tick_l5_layout_and_discriminants() {
    assert_eq!(size_of::<TickL5>(), 256);
    assert_eq!(align_of::<TickL5>(), 128);
    assert_eq!(size_of::<DepthLevel>(), 16);
    let t = TickL5::default();
    assert_eq!(t._reserved, [0u8; 8]);
    assert_eq!(BrokerId::Dhan as u8, 1);
    assert_eq!(BrokerId::Zerodha as u8, 2);
    assert_eq!(BrokerId::Fyers as u8, 3);
    assert_eq!(BrokerId::Sim as u8, 255);
    assert_eq!(Provenance::LiveReal as u8, 1);
    assert_eq!(OrderIntent::EmergencyFlatten as u8, 3);
}

// 7. Time strict parsing and US-DST spring-forward / fall-back transitions
#[test]
fn time_strict_rejection_and_us_dst_transitions() {
    for bad in [
        "2026-13-01",
        "2026-02-29",
        "2026-1-01",
        "not-a-date",
        "20260230",
    ] {
        assert!(parse_yyyy_mm_dd(bad).is_err() && parse_yyyymmdd(bad).is_err());
    }
    // US DST 2026: starts Sun 2026-03-08, ends Sun 2026-11-01
    let before_spring = parse_yyyy_mm_dd("2026-03-06").unwrap();
    let after_spring = parse_yyyy_mm_dd("2026-03-09").unwrap();
    let before_fall = parse_yyyy_mm_dd("2026-10-30").unwrap();
    let after_fall = parse_yyyy_mm_dd("2026-11-02").unwrap();

    assert_eq!(
        mcx_close_ist(before_spring).unwrap().ist_hms().unwrap(),
        (23, 55, 0)
    );
    assert_eq!(
        mcx_close_ist(after_spring).unwrap().ist_hms().unwrap(),
        (23, 30, 0)
    );
    assert_eq!(
        mcx_close_ist(before_fall).unwrap().ist_hms().unwrap(),
        (23, 30, 0)
    );
    assert_eq!(
        mcx_close_ist(after_fall).unwrap().ist_hms().unwrap(),
        (23, 55, 0)
    );

    let (open, close) = nse_session_bounds(after_spring).unwrap();
    assert_eq!(open.ist_hms().unwrap(), (9, 15, 0));
    assert_eq!(close.ist_hms().unwrap(), (15, 30, 0));
}
