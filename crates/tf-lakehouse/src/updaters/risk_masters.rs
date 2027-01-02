//! Automated updaters #4 (NCL SPAN `.spn` XML `s` + `i1..i5`), #5 (NSE/BSE daily MWPL +
//! F&O ban CSV), and #6 (monthly `qtyfreeze` + `fo_mktlots` with 2-of-3 broker consensus fallback
//! across Dhan/Zerodha/Fyers) (`tf-p1-f7-t3`).

use std::collections::BTreeMap;

use app_core::{AppError, AppResult};
use quick_xml::Reader;
use quick_xml::events::Event;
use serde::{Deserialize, Serialize};
use tf_core::BrokerId;

/// Exact required SPAN risk-array scenario count per underlying (`16` `<ra>` values).
pub const SPAN_SCENARIO_COUNT: usize = 16;
/// Stale SPAN fallback margin buffer (`+15%` = `1_500 bps`) for `1–2 d` stale `.spn` files.
pub const SPAN_STALE_1_TO_2D_BUFFER_BPS: u16 = 1_500;
/// MWPL soft-ban threshold (`>= 85%` = `8_500 bps`) when morning ban CSV passes `08:45 IST`.
pub const MWPL_SOFT_BAN_THRESHOLD_BPS: u16 = 8_500;
/// Lot/freeze delta threshold (`>= 20%` = `2_000 bps`) flagging `requires_governance_regate = true`.
pub const LOT_DELTA_REGATE_THRESHOLD_BPS: u16 = 2_000;

/// Parsed 16-scenario SPAN risk array for one underlying (`<ra>` values scaled to integer paise).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpanUnderlyingScenarios {
    /// Underlying symbol (e.g. `NIFTY`).
    pub underlying: String,
    /// Exact `16` SPAN loss/gain scenarios in integer paise.
    pub scenarios_paise: [i64; SPAN_SCENARIO_COUNT],
}

/// Action decided from SPAN file staleness age (`0 d` fresh, `1–2 d` `+15%`, `> 2 d` `P0` hard stop).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanFreshnessPolicy {
    /// Fresh same-day SPAN (`0` buffer).
    Fresh,
    /// `1–2 d` stale SPAN — apply `+15%` (`1_500 bps`) conservative buffer.
    StaleApply15PctBuffer {
        /// Additional margin buffer in bps (`1_500`).
        buffer_bps: u16,
    },
    /// `> 2 d` stale SPAN — `P0` hard trading stop.
    StaleHardStopP0,
}

/// Evaluate NCL SPAN staleness policy by age in trading days.
#[must_use]
pub const fn evaluate_span_freshness(age_days: u32) -> SpanFreshnessPolicy {
    match age_days {
        0 => SpanFreshnessPolicy::Fresh,
        1..=2 => SpanFreshnessPolicy::StaleApply15PctBuffer {
            buffer_bps: SPAN_STALE_1_TO_2D_BUFFER_BPS,
        },
        _ => SpanFreshnessPolicy::StaleHardStopP0,
    }
}

/// Parse NCL SPAN `.spn` XML (`quick-xml`) validating strictly `16` `<ra>` scenarios per `<pf>`.
pub fn parse_ncl_span_xml(xml: &[u8]) -> AppResult<Vec<SpanUnderlyingScenarios>> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(true);

    let mut out = Vec::new();
    let mut current_underlying: Option<String> = None;
    let mut current_ra: Vec<i64> = Vec::new();
    let mut in_pf_code = false;
    let mut in_ra = false;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => match e.name().as_ref() {
                "pf" => {
                    current_underlying = None;
                    current_ra.clear();
                }
                "pfCode" => in_pf_code = true,
                "a" => in_ra = true,
                _ => {}
            },
            Ok(Event::Text(t)) => {
                let s = t.as_ref().trim().to_string();
                if in_pf_code {
                    current_underlying = Some(s);
                } else if in_ra {
                    // Parse integer rupees or decimal into exact paise without f64
                    let paise = parse_rupees_to_paise(&s).ok_or_else(|| {
                        AppError::Validation(format!("invalid SPAN <a/> numeric value: {s}"))
                    })?;
                    current_ra.push(paise);
                }
            }
            Ok(Event::End(e)) => match e.name().as_ref() {
                "pfCode" => in_pf_code = false,
                "a" => in_ra = false,
                "pf" => {
                    let sym = current_underlying
                        .take()
                        .ok_or_else(|| AppError::Validation("SPAN <pf> missing <pfCode>".into()))?;
                    if current_ra.len() != SPAN_SCENARIO_COUNT {
                        return Err(AppError::Validation(format!(
                            "SPAN underlying '{sym}' expected {SPAN_SCENARIO_COUNT} scenarios, got {}",
                            current_ra.len()
                        )));
                    }
                    let mut arr = [0_i64; SPAN_SCENARIO_COUNT];
                    arr.copy_from_slice(&current_ra);
                    out.push(SpanUnderlyingScenarios {
                        underlying: sym,
                        scenarios_paise: arr,
                    });
                    current_ra.clear();
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(AppError::Validation(format!(
                    "NCL SPAN XML parse error: {e}"
                )));
            }
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
}

fn parse_rupees_to_paise(s: &str) -> Option<i64> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (neg, body) = match trimmed.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, trimmed.strip_prefix('+').unwrap_or(trimmed)),
    };
    let (whole_s, frac_s) = body.split_once('.').unwrap_or((body, ""));
    let whole: i64 = whole_s.parse().ok()?;
    let mut frac = 0_i64;
    for (idx, b) in frac_s.bytes().take(2).enumerate() {
        if !b.is_ascii_digit() {
            return None;
        }
        let mult = if idx == 0 { 10 } else { 1 };
        frac += i64::from(b - b'0') * mult;
    }
    let abs_paise = whole.checked_mul(100)?.checked_add(frac)?;
    Some(if neg { -abs_paise } else { abs_paise })
}

/// F&O ban status emitted by Updater #5.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FnoBanKind {
    /// Hard exchange F&O ban (fresh positions forbidden).
    FnoBan,
    /// Conservative morning fallback ban when CSV passed `08:45 IST` and `MWPL >= 85%`.
    SoftBanMwpl85,
}

/// Parse `fo_secban_{DDMMYYYY}.csv` into banned symbols, or if delayed past `08:45 IST` carry
/// forward yesterday's bans plus `SoftBanMwpl85` for any symbol with `mwpl_bps >= 8_500`.
#[must_use]
pub fn resolve_daily_fno_bans(
    today_csv: Option<&str>,
    yesterday_bans: &[String],
    mwpl_bps_by_symbol: &BTreeMap<String, u16>,
    past_0845_ist: bool,
) -> BTreeMap<String, FnoBanKind> {
    let mut bans = BTreeMap::new();
    if let Some(csv_text) = today_csv {
        for line in csv_text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty()
                || trimmed.starts_with("Securities in Ban")
                || trimmed.starts_with("Sr")
            {
                continue;
            }
            let sym = trimmed
                .split(',')
                .next_back()
                .unwrap_or_default()
                .trim()
                .to_ascii_uppercase();
            if !sym.is_empty()
                && sym
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'&')
            {
                bans.insert(sym, FnoBanKind::FnoBan);
            }
        }
        return bans;
    }

    if past_0845_ist {
        for sym in yesterday_bans {
            bans.insert(sym.to_ascii_uppercase(), FnoBanKind::FnoBan);
        }
        for (sym, &mwpl_bps) in mwpl_bps_by_symbol {
            if mwpl_bps >= MWPL_SOFT_BAN_THRESHOLD_BPS {
                bans.entry(sym.to_ascii_uppercase())
                    .or_insert(FnoBanKind::SoftBanMwpl85);
            }
        }
    }
    bans
}

/// Lot/freeze consensus report from Updater #6.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LotConsensusResult {
    /// Underlying symbol.
    pub symbol: String,
    /// Agreed lot size (2-of-3 consensus across Dhan/Zerodha/Fyers when XLS drifts).
    pub agreed_lot_size: u32,
    /// `true` iff `|new - old| / old >= 20%`, requiring approval gates re-gating (`circular_impact_reports`).
    pub requires_governance_regate: bool,
    /// Percentage delta in integer bps.
    pub delta_bps: u32,
}

/// Cross-vote lot size across 3 broker masters (`Dhan`, `Zerodha`, `Fyers`) requiring at least
/// 2-of-3 agreement, and flag `>= 20%` (`2_000 bps`) changes for `requires_governance_regate`.
pub fn resolve_lot_size_consensus(
    symbol: &str,
    prior_lot_size: u32,
    broker_votes: &[(BrokerId, u32)],
) -> AppResult<LotConsensusResult> {
    let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
    for &(_, lot) in broker_votes {
        if lot > 0 {
            *counts.entry(lot).or_insert(0) += 1;
        }
    }
    let agreed = counts
        .into_iter()
        .find(|&(_, c)| c >= 2)
        .map(|(lot, _)| lot)
        .ok_or_else(|| {
            AppError::Conflict(format!(
                "no 2-of-3 broker lot-size consensus reached for {symbol}"
            ))
        })?;
    let delta_bps = if prior_lot_size == 0 {
        0
    } else {
        let diff = u64::from(agreed.abs_diff(prior_lot_size));
        ((diff * 10_000) / u64::from(prior_lot_size)) as u32
    };
    Ok(LotConsensusResult {
        symbol: symbol.to_string(),
        agreed_lot_size: agreed,
        requires_governance_regate: delta_bps >= u32::from(LOT_DELTA_REGATE_THRESHOLD_BPS),
        delta_bps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn span_ban_and_lot_consensus() {
        // 1. Parse valid 16-scenario NCL SPAN XML and reject 15-scenario XML.
        let mut vals = String::new();
        for i in 1..=16 {
            vals.push_str(&format!("<a>{}.00</a>", i * 100));
        }
        let xml = format!("<spanFile><pf><pfCode>NIFTY</pfCode><ra>{vals}</ra></pf></spanFile>");
        let parsed = parse_ncl_span_xml(xml.as_bytes()).expect("parse span");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].underlying, "NIFTY");
        assert_eq!(parsed[0].scenarios_paise[0], 10_000);
        assert_eq!(parsed[0].scenarios_paise[15], 160_000);

        let bad_xml = b"<spanFile><pf><pfCode>NIFTY</pfCode><ra><a>100</a></ra></pf></spanFile>";
        assert!(parse_ncl_span_xml(bad_xml).is_err());

        assert_eq!(evaluate_span_freshness(0), SpanFreshnessPolicy::Fresh);
        assert_eq!(
            evaluate_span_freshness(2),
            SpanFreshnessPolicy::StaleApply15PctBuffer { buffer_bps: 1_500 }
        );
        assert_eq!(
            evaluate_span_freshness(3),
            SpanFreshnessPolicy::StaleHardStopP0
        );

        // 2. Morning F&O ban CSV delay past 08:45 IST carries forward yesterday + SOFT_BAN >= 85% MWPL.
        let mut mwpl = BTreeMap::new();
        mwpl.insert("SAIL".to_string(), 8_900);
        mwpl.insert("RELIANCE".to_string(), 4_200);
        let fallback_bans = resolve_daily_fno_bans(None, &["ZEEL".to_string()], &mwpl, true);
        assert_eq!(fallback_bans.get("ZEEL"), Some(&FnoBanKind::FnoBan));
        assert_eq!(fallback_bans.get("SAIL"), Some(&FnoBanKind::SoftBanMwpl85));
        assert!(!fallback_bans.contains_key("RELIANCE"));

        // 3. 2-of-3 broker lot consensus flags >= 20% delta for re-gate.
        let lot = resolve_lot_size_consensus(
            "NIFTY",
            50,
            &[
                (BrokerId::Dhan, 75),
                (BrokerId::Zerodha, 75),
                (BrokerId::Fyers, 50),
            ],
        )
        .expect("2-of-3 consensus");
        assert_eq!(lot.agreed_lot_size, 75);
        assert!(lot.requires_governance_regate);
        assert_eq!(lot.delta_bps, 5_000);
    }
}
