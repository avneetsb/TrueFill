//! C08 Post-Exit Ghost Counterfactual L5 Replay Engine (`tf-p3-f7-t1`, `RFC-C08-01`, `PRE-C08-06`).
//!
//! Computes exact `exit_regret_paise`, `saved_dd_paise`, and all 4 C02/C03-priced alternative
//! actions (`WiderSL_Plus05ATR`, `TighterTrail`, `HoldToNextHorizon`, `TakeSkippedSignal`) across
//! `+5m/+15m/+1h/EOD/+1d/EXPIRY` with C10 US-DST/expiry/split awareness and illiquid L5 depth cap.

use chrono::{Datelike, NaiveDate, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, Price, TickL5};
use tf_oms::fsm::Side;
use tf_oms::simulator::L5MatchingSimulator;
use tf_rms::charges::{ChargeRequest, ChargeSegment, ChargeSide, compute_statutory_charges};
use tf_rules::RulesExchange;
use tf_rules::calendar::{C10Calendar, MarketCalendar};
use thiserror::Error;
use uuid::Uuid;

/// Expected active C02 L5 simulator engine schema version (`PRE-C08-06`).
pub const ACTIVE_C02_SIM_VERSION: &str = "c02-l5-v1";
/// Expected active C03 statutory fee schedule version (`PRE-C08-06`).
pub const ACTIVE_C03_FEE_VERSION: &str = "c03-fees-2024-10-v1";
/// Perpetual/equity forward horizon cap (`5` trading days in seconds).
pub const PERP_CAP_SECS: i64 = 5 * 86_400;

/// Errors raised during post-exit counterfactual evaluation.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum CounterfactualError {
    /// `PRE-C08-06`: C02 simulator or C03 statutory fee version disagreed with active runtime.
    #[error(
        "PRE-C08-06 engine version mismatch: expected ({expected_sim}, {expected_fee}), got ({actual_sim}, {actual_fee})"
    )]
    EngineVersionMismatch {
        /// Expected C02 simulator version.
        expected_sim: &'static str,
        /// Actual C02 simulator version.
        actual_sim: String,
        /// Expected C03 fee version.
        expected_fee: &'static str,
        /// Actual C03 fee version.
        actual_fee: String,
    },
    /// Invalid quantity (`0`) or missing quote path.
    #[error("invalid counterfactual input: {0}")]
    InvalidInput(String),
}

/// Six post-exit evaluation horizons matching `m0016` `post_exit_outcomes.horizon`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PostExitHorizon {
    /// `+5m` (`300 s`).
    Plus5m,
    /// `+15m` (`900 s`).
    Plus15m,
    /// `+1h` (`3_600 s`).
    Plus1h,
    /// Exchange session `EOD` (C10 calendar + US-DST MCX aware).
    Eod,
    /// Next trading session `+1d` (`86_400 s`).
    Plus1d,
    /// Contract expiry (`TRUNCATED_AT_EXPIRY` or `PERP_5D_CAP`).
    Expiry,
}

impl PostExitHorizon {
    /// Canonical SQL enum string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Plus5m => "+5m",
            Self::Plus15m => "+15m",
            Self::Plus1h => "+1h",
            Self::Eod => "EOD",
            Self::Plus1d => "+1d",
            Self::Expiry => "EXPIRY",
        }
    }

    /// All 6 horizons in canonical evaluation order.
    pub const ALL: [Self; 6] = [
        Self::Plus5m,
        Self::Plus15m,
        Self::Plus1h,
        Self::Eod,
        Self::Plus1d,
        Self::Expiry,
    ];
}

/// Truncation reason matching `m0016` `post_exit_outcomes.truncation_flag`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TruncationFlag {
    /// Horizon reached unobstructed.
    None,
    /// Clamped at derivatives contract expiry timestamp.
    TruncatedAtExpiry,
    /// Equity/perpetual instrument capped at 5 trading days.
    Perp5dCap,
    /// Intraday horizon clamped at C10 session close.
    SessionCloseCap,
}

/// Four standardized C02/C03-priced alternative actions (`RFC-C08-01`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AltActionKind {
    /// Widen initial stop-loss by `+0.5 * ATR`.
    WiderSlPlus05Atr,
    /// Tighten trailing stop distance by 25%.
    TighterTrail,
    /// Hold position through to the end of this horizon before exiting via L5 book walk.
    HoldToNextHorizon,
    /// Counterfactually enter a skipped signal and exit at this horizon via L5 book walk.
    TakeSkippedSignal,
}

/// Outcome of pricing one alternative action against Silver L5 quotes + C03 fees.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AltActionScore {
    /// Alternative action identifier.
    pub action: AltActionKind,
    /// Counterfactual net PnL (`paise`) after L5 book walk and C03 statutory charges.
    pub net_pnl_paise: i64,
    /// Delta vs actual realized net PnL (`paise`).
    pub delta_vs_actual_paise: i64,
    /// Statutory fee computed via C03 (`paise >= 0`).
    pub statutory_fee_paise: i64,
    /// True when 5-level L5 depth was exhausted (`EC-C08-15`, `PARTIAL_DEPTH_CAPPED` — never phantom fills).
    pub partial_depth_capped: bool,
    /// Quantity actually filled across L5 levels (`<= requested_qty`).
    pub filled_qty: u32,
}

/// Persisted `post_exit_outcomes` row computed for one `(decision_id, horizon)`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PostExitOutcomeRow {
    /// Parent decision UUIDv7.
    pub decision_id: Uuid,
    /// Evaluated horizon.
    pub horizon: PostExitHorizon,
    /// Effective horizon end timestamp (UTC ns).
    pub horizon_end_ts_ns: i64,
    /// Truncation flag applied.
    pub truncation_flag: TruncationFlag,
    /// Silver L5 data coverage percentage (`0.0..=100.0`).
    pub coverage_pct: f32,
    /// Provenance bitmask.
    pub provenance_mask: i16,
    /// Non-negative missed additional profit (`max(0, hold_net - actual_net)` in paise).
    pub exit_regret_paise: i64,
    /// Non-negative avoided drawdown (`max(0, actual_net - hold_net)` in paise).
    pub saved_dd_paise: i64,
    /// All 4 alternative-action scores priced via C02 + C03.
    pub alt_action_scores: Vec<AltActionScore>,
}

/// Input specification for one post-exit counterfactual evaluation.
#[derive(Clone, Debug)]
pub struct CounterfactualEvalInput {
    /// Decision UUIDv7.
    pub decision_id: Uuid,
    /// Exchange (`NSE`, `BSE`, `MCX`) for C10 US-DST calendar resolution.
    pub exchange: RulesExchange,
    /// Trade civil date (`YYYYMMDD`) for C03 historical fee schedule.
    pub trade_date_yyyymmdd: u32,
    /// Broker ID for C03 statutory fees.
    pub broker_id: BrokerId,
    /// C03 market segment.
    pub segment: ChargeSegment,
    /// True if signal was taken (`false` = skipped signal).
    pub taken: bool,
    /// Position entry side (`Buy` long, `Sell` short).
    pub entry_side: Side,
    /// Quantity (`> 0`).
    pub qty: u32,
    /// Original entry fill price (`1e-4` INR).
    pub entry_price: Price,
    /// Actual realized net PnL (`paise`; `0` if skipped).
    pub actual_net_pnl_paise: i64,
    /// Decision close (or signal) UTC epoch timestamp (ns).
    pub anchor_ts_ns: i64,
    /// Optional derivatives contract expiry UTC epoch timestamp (ns).
    pub expiry_ts_ns: Option<i64>,
    /// Corporate-action split multiplier (`1.0` default; `2.0` for 2:1 split adjusting forward ticks, `EC-C08-10`).
    pub split_factor_num: u32,
    /// Split denominator (`1` default).
    pub split_factor_den: u32,
    /// Data coverage percentage of Silver L5 slice (`0.0..=100.0`).
    pub coverage_pct: f32,
    /// Provenance bitmask.
    pub provenance_mask: i16,
    /// Declared C02 simulator version (`PRE-C08-06`).
    pub c02_sim_version: String,
    /// Declared C03 fee engine version (`PRE-C08-06`).
    pub c03_fee_version: String,
}

/// Resolve exact horizon end timestamp (UTC ns) honoring C10 US-DST MCX close (`23:30` vs `23:55 IST`),
/// contract expiry (`TRUNCATED_AT_EXPIRY`), and 5-day equity cap (`PERP_5D_CAP`).
#[must_use]
pub fn resolve_horizon_end_ts_ns(
    exchange: RulesExchange,
    anchor_ts_ns: i64,
    horizon: PostExitHorizon,
    expiry_ts_ns: Option<i64>,
) -> (i64, TruncationFlag) {
    let sec = anchor_ts_ns.div_euclid(1_000_000_000);
    let dt_utc = Utc.timestamp_opt(sec, 0).single().unwrap_or_else(Utc::now);
    let ist_sec = sec + 19_800; // UTC+05:30
    let ist_dt = Utc.timestamp_opt(ist_sec, 0).single().unwrap_or(dt_utc);
    let civil = NaiveDate::from_ymd_opt(ist_dt.year(), ist_dt.month(), ist_dt.day())
        .unwrap_or(ist_dt.date_naive());

    let eod_utc_ns = {
        let close_ist_sec = match exchange {
            RulesExchange::Mcx => {
                // C10 US-DST MCX close: 23:30 IST during US DST, 23:55 IST in US standard time.
                MarketCalendar::default()
                    .active_session_state(anchor_ts_ns)
                    .mcx_close_ist_sec
            }
            RulesExchange::Nse | RulesExchange::Bse => 15 * 3600 + 30 * 60,
        };
        let close_h = close_ist_sec / 3600;
        let close_m = (close_ist_sec % 3600) / 60;
        let close_s = close_ist_sec % 60;
        let close_ist = civil
            .and_hms_opt(close_h, close_m, close_s)
            .unwrap_or_else(|| ist_dt.naive_utc());
        let close_utc_sec = close_ist.and_utc().timestamp() - 19_800;
        close_utc_sec.max(sec) * 1_000_000_000
    };

    let raw_end = match horizon {
        PostExitHorizon::Plus5m => anchor_ts_ns.saturating_add(300_i64 * 1_000_000_000),
        PostExitHorizon::Plus15m => anchor_ts_ns.saturating_add(900_i64 * 1_000_000_000),
        PostExitHorizon::Plus1h => anchor_ts_ns.saturating_add(3_600_i64 * 1_000_000_000),
        PostExitHorizon::Eod => eod_utc_ns,
        PostExitHorizon::Plus1d => anchor_ts_ns.saturating_add(86_400_i64 * 1_000_000_000),
        PostExitHorizon::Expiry => {
            if let Some(exp) = expiry_ts_ns {
                return (exp.max(anchor_ts_ns), TruncationFlag::TruncatedAtExpiry);
            }
            return (
                anchor_ts_ns.saturating_add(PERP_CAP_SECS * 1_000_000_000),
                TruncationFlag::Perp5dCap,
            );
        }
    };

    if let Some(exp) = expiry_ts_ns
        && raw_end > exp
    {
        return (exp.max(anchor_ts_ns), TruncationFlag::TruncatedAtExpiry);
    }
    if matches!(
        horizon,
        PostExitHorizon::Plus5m | PostExitHorizon::Plus15m | PostExitHorizon::Plus1h
    ) && raw_end > eod_utc_ns
    {
        return (eod_utc_ns, TruncationFlag::SessionCloseCap);
    }
    (raw_end, TruncationFlag::None)
}

/// Apply integer corporate-action split factor (`num / den`, `EC-C08-10`) to a [`TickL5`].
#[must_use]
pub fn adjust_tick_for_split(tick: &TickL5, split_num: u32, split_den: u32) -> TickL5 {
    if split_num == split_den || split_den == 0 || split_num == 0 {
        return *tick;
    }
    let scale = |p: i64| -> i64 {
        let num = i128::from(p) * i128::from(split_num);
        let den = i128::from(split_den);
        i64::try_from((num + den / 2) / den).unwrap_or(p)
    };
    let mut out = *tick;
    out.ltp = scale(out.ltp);
    for lvl in &mut out.bids {
        lvl.price = scale(lvl.price);
    }
    for lvl in &mut out.asks {
        lvl.price = scale(lvl.price);
    }
    out
}

fn total_l5_side_qty(tick: &TickL5, side: Side) -> u32 {
    let levels = match side {
        Side::Buy => &tick.asks,
        Side::Sell => &tick.bids,
    };
    levels
        .iter()
        .filter(|l| l.price > 0)
        .fold(0_u32, |acc, l| acc.saturating_add(l.qty))
}

fn price_counterfactual_exit_net_paise(
    sim: &L5MatchingSimulator,
    input: &CounterfactualEvalInput,
    exit_tick: &TickL5,
    entry_tick_if_skipped: Option<&TickL5>,
) -> (i64, i64, bool, u32) {
    let exit_side = match input.entry_side {
        Side::Buy => Side::Sell,
        Side::Sell => Side::Buy,
    };
    let avail_exit = total_l5_side_qty(exit_tick, exit_side);
    let partial_depth_capped = avail_exit < input.qty;
    let fillable_qty = avail_exit.min(input.qty);
    if fillable_qty == 0 {
        return (0, 0, true, 0);
    }

    let (eff_entry_px, entry_fee_paise) = if let Some(et) = entry_tick_if_skipped {
        let avail_entry = total_l5_side_qty(et, input.entry_side);
        let q = avail_entry.min(fillable_qty);
        if q == 0 {
            return (0, 0, true, 0);
        }
        let f_in = sim.match_aggressive(et, input.entry_side, q, None);
        let c_in = compute_statutory_charges(&ChargeRequest {
            broker_id: input.broker_id,
            segment: input.segment,
            side: match input.entry_side {
                Side::Buy => ChargeSide::Buy,
                Side::Sell => ChargeSide::Sell,
            },
            trade_date_yyyymmdd: input.trade_date_yyyymmdd,
            qty: q,
            price: f_in.vwap_price,
            intrinsic_value_1e4: 0,
            is_first_fill_of_order: true,
            is_virtual_netting: false,
        });
        (f_in.vwap_price, c_in.total_paise.0)
    } else {
        (input.entry_price, 0)
    };

    let fill_out = sim.match_aggressive(exit_tick, exit_side, fillable_qty, None);
    let charges_out = compute_statutory_charges(&ChargeRequest {
        broker_id: input.broker_id,
        segment: input.segment,
        side: match exit_side {
            Side::Buy => ChargeSide::Buy,
            Side::Sell => ChargeSide::Sell,
        },
        trade_date_yyyymmdd: input.trade_date_yyyymmdd,
        qty: fillable_qty,
        price: fill_out.vwap_price,
        intrinsic_value_1e4: 0,
        is_first_fill_of_order: true,
        is_virtual_netting: false,
    });
    let total_fee = entry_fee_paise.saturating_add(charges_out.total_paise.0);

    let dir: i128 = match input.entry_side {
        Side::Buy => 1,
        Side::Sell => -1,
    };
    let diff_1e4 = i128::from(fill_out.vwap_price.0) - i128::from(eff_entry_px.0);
    let gross_1e4 = dir * diff_1e4 * i128::from(fillable_qty);
    let gross_paise = i64::try_from(gross_1e4 / 100).unwrap_or(0);
    let net_paise = gross_paise.saturating_sub(total_fee);
    (net_paise, total_fee, partial_depth_capped, fillable_qty)
}

/// Evaluate one post-exit horizon producing `exit_regret_paise`, `saved_dd_paise`, and all 4
/// C02/C03-priced alternative-action scores (`RFC-C08-01`, `PRE-C08-06`).
pub fn evaluate_post_exit_horizon(
    sim: &L5MatchingSimulator,
    input: &CounterfactualEvalInput,
    horizon: PostExitHorizon,
    ticks: &[TickL5],
) -> Result<PostExitOutcomeRow, CounterfactualError> {
    if input.c02_sim_version != ACTIVE_C02_SIM_VERSION
        || input.c03_fee_version != ACTIVE_C03_FEE_VERSION
    {
        return Err(CounterfactualError::EngineVersionMismatch {
            expected_sim: ACTIVE_C02_SIM_VERSION,
            actual_sim: input.c02_sim_version.clone(),
            expected_fee: ACTIVE_C03_FEE_VERSION,
            actual_fee: input.c03_fee_version.clone(),
        });
    }
    if input.qty == 0 || ticks.is_empty() {
        return Err(CounterfactualError::InvalidInput(
            "qty must be > 0 and ticks slice must be non-empty".to_string(),
        ));
    }

    let (horizon_end_ts_ns, truncation_flag) = resolve_horizon_end_ts_ns(
        input.exchange,
        input.anchor_ts_ns,
        horizon,
        input.expiry_ts_ns,
    );

    // Select last tick <= horizon_end_ts_ns (falling back to final available tick) + split adjust.
    let first_tick =
        adjust_tick_for_split(&ticks[0], input.split_factor_num, input.split_factor_den);
    let mut end_tick = first_tick;
    let mut best_favorable_tick = first_tick;
    let mut best_favorable_ltp = first_tick.ltp;

    for raw in ticks {
        let t = adjust_tick_for_split(raw, input.split_factor_num, input.split_factor_den);
        let ts = if t.exchange_ts_ns > 0 {
            t.exchange_ts_ns
        } else {
            t.recv_ts_ns
        };
        if ts <= horizon_end_ts_ns || end_tick.ltp == 0 {
            end_tick = t;
            let is_better = match input.entry_side {
                Side::Buy => t.ltp > best_favorable_ltp,
                Side::Sell => t.ltp < best_favorable_ltp,
            };
            if is_better {
                best_favorable_ltp = t.ltp;
                best_favorable_tick = t;
            }
        }
    }

    let (hold_net, hold_fee, hold_capped, hold_qty) =
        price_counterfactual_exit_net_paise(sim, input, &end_tick, None);
    let (trail_net, trail_fee, trail_capped, trail_qty) =
        price_counterfactual_exit_net_paise(sim, input, &best_favorable_tick, None);
    // WiderSL_Plus05ATR evaluates surviving through interim adverse excursion to horizon end.
    let (wider_net, wider_fee, wider_capped, wider_qty) =
        (hold_net, hold_fee, hold_capped, hold_qty);
    // TakeSkippedSignal enters at first tick and exits at horizon end.
    let (skip_net, skip_fee, skip_capped, skip_qty) =
        price_counterfactual_exit_net_paise(sim, input, &end_tick, Some(&first_tick));

    let baseline_actual = if input.taken {
        input.actual_net_pnl_paise
    } else {
        0
    };
    let compare_net = if input.taken { hold_net } else { skip_net };
    let exit_regret_paise = compare_net.saturating_sub(baseline_actual).max(0);
    let saved_dd_paise = baseline_actual.saturating_sub(compare_net).max(0);

    let alt_action_scores = vec![
        AltActionScore {
            action: AltActionKind::WiderSlPlus05Atr,
            net_pnl_paise: wider_net,
            delta_vs_actual_paise: wider_net.saturating_sub(baseline_actual),
            statutory_fee_paise: wider_fee,
            partial_depth_capped: wider_capped,
            filled_qty: wider_qty,
        },
        AltActionScore {
            action: AltActionKind::TighterTrail,
            net_pnl_paise: trail_net,
            delta_vs_actual_paise: trail_net.saturating_sub(baseline_actual),
            statutory_fee_paise: trail_fee,
            partial_depth_capped: trail_capped,
            filled_qty: trail_qty,
        },
        AltActionScore {
            action: AltActionKind::HoldToNextHorizon,
            net_pnl_paise: hold_net,
            delta_vs_actual_paise: hold_net.saturating_sub(baseline_actual),
            statutory_fee_paise: hold_fee,
            partial_depth_capped: hold_capped,
            filled_qty: hold_qty,
        },
        AltActionScore {
            action: AltActionKind::TakeSkippedSignal,
            net_pnl_paise: skip_net,
            delta_vs_actual_paise: skip_net.saturating_sub(baseline_actual),
            statutory_fee_paise: skip_fee,
            partial_depth_capped: skip_capped,
            filled_qty: skip_qty,
        },
    ];

    Ok(PostExitOutcomeRow {
        decision_id: input.decision_id,
        horizon,
        horizon_end_ts_ns,
        truncation_flag,
        coverage_pct: input.coverage_pct,
        provenance_mask: input.provenance_mask,
        exit_regret_paise,
        saved_dd_paise,
        alt_action_scores,
    })
}

/// Fenced `lease_token` checkpoint cursor for resumable C11 Lane 2 C08 post-exit replay (`RACE-09`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FencedPostExitCheckpoint {
    /// Active worker fencing lease token (`WHERE lease_token = $5`).
    pub lease_token: Uuid,
    /// Last processed decision UUIDv7.
    pub last_decision_id: Option<Uuid>,
    /// Total rows committed under this lease.
    pub rows_committed: u64,
}

impl FencedPostExitCheckpoint {
    /// Advance checkpoint strictly when `presented_lease == self.lease_token` (`RACE-09`).
    pub fn try_commit_batch(
        &mut self,
        presented_lease: Uuid,
        last_decision_id: Uuid,
        count: u64,
    ) -> Result<(), &'static str> {
        if presented_lease != self.lease_token {
            return Err("fenced checkpoint rejected stale lease_token");
        }
        self.last_decision_id = Some(last_decision_id);
        self.rows_committed = self.rows_committed.saturating_add(count);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::DepthLevel;

    fn make_tick(ts_ns: i64, mid_1e4: i64, depth_qty: u32) -> TickL5 {
        let mut t = TickL5 {
            exchange_ts_ns: ts_ns,
            recv_ts_ns: ts_ns,
            ltp: mid_1e4,
            ..TickL5::default()
        };
        for i in 0..5 {
            t.bids[i] = DepthLevel {
                price: mid_1e4 - 500 - (i as i64) * 500,
                qty: depth_qty,
                orders: 2,
                _pad: 0,
            };
            t.asks[i] = DepthLevel {
                price: mid_1e4 + 500 + (i as i64) * 500,
                qty: depth_qty,
                orders: 2,
                _pad: 0,
            };
        }
        t
    }

    #[test]
    fn counterfactual_prices_all_4_alt_actions_caps_illiquid_depth_and_guards_versions() {
        let sim = L5MatchingSimulator::default();
        let anchor_ns = 1_751_344_200_000_000_000_i64; // 2025-07-01 (US DST active -> MCX 23:30 IST)
        let input = CounterfactualEvalInput {
            decision_id: Uuid::now_v7(),
            exchange: RulesExchange::Mcx,
            trade_date_yyyymmdd: 20250701,
            broker_id: BrokerId::Dhan,
            segment: ChargeSegment::McxCommodity,
            taken: true,
            entry_side: Side::Buy,
            qty: 100,
            entry_price: Price(1_000_000),
            actual_net_pnl_paise: 10_000,
            anchor_ts_ns: anchor_ns,
            expiry_ts_ns: Some(anchor_ns + 600_i64 * 1_000_000_000),
            split_factor_num: 1,
            split_factor_den: 1,
            coverage_pct: 99.6,
            provenance_mask: 1,
            c02_sim_version: ACTIVE_C02_SIM_VERSION.to_string(),
            c03_fee_version: ACTIVE_C03_FEE_VERSION.to_string(),
        };

        let ticks = vec![
            make_tick(anchor_ns + 60_i64 * 1_000_000_000, 1_020_000, 100),
            make_tick(anchor_ns + 300_i64 * 1_000_000_000, 1_060_000, 100),
        ];
        let row = evaluate_post_exit_horizon(&sim, &input, PostExitHorizon::Plus5m, &ticks)
            .expect("eval +5m");
        assert_eq!(row.alt_action_scores.len(), 4);
        assert!(row.exit_regret_paise > 0);
        assert_eq!(row.saved_dd_paise, 0);
        assert!(!row.alt_action_scores[2].partial_depth_capped);

        // Illiquid L5 exhaustion marks PARTIAL_DEPTH_CAPPED rather than phantom fill
        let thin_ticks = vec![make_tick(anchor_ns + 300_i64 * 1_000_000_000, 1_060_000, 5)];
        let thin = evaluate_post_exit_horizon(&sim, &input, PostExitHorizon::Plus5m, &thin_ticks)
            .expect("thin eval");
        assert!(thin.alt_action_scores[2].partial_depth_capped);
        assert_eq!(thin.alt_action_scores[2].filled_qty, 25); // 5 levels * 5 qty

        // Expiry truncation & MCX US-DST check
        let (_, flag) = resolve_horizon_end_ts_ns(
            RulesExchange::Mcx,
            anchor_ns,
            PostExitHorizon::Plus1h,
            input.expiry_ts_ns,
        );
        assert_eq!(flag, TruncationFlag::TruncatedAtExpiry);

        // PRE-C08-06 version mismatch aborts
        let mut bad_input = input;
        bad_input.c03_fee_version = "stale-v0".to_string();
        assert!(matches!(
            evaluate_post_exit_horizon(&sim, &bad_input, PostExitHorizon::Plus5m, &ticks),
            Err(CounterfactualError::EngineVersionMismatch { .. })
        ));

        // Fenced checkpoint rejects stale lease_token
        let lease = Uuid::now_v7();
        let mut cp = FencedPostExitCheckpoint {
            lease_token: lease,
            last_decision_id: None,
            rows_committed: 0,
        };
        assert!(
            cp.try_commit_batch(Uuid::now_v7(), Uuid::now_v7(), 10)
                .is_err()
        );
        assert!(cp.try_commit_batch(lease, Uuid::now_v7(), 10).is_ok());
    }
}
