//! Decision Ledger Multi-Period & 8-Dimension Exact-Integer Journal Rollups (`tf-p3-f7-t5`, `m0022`).
//!
//! Strictly integer `Paise(i64)` / `bps` / `i128` intermediates matching `journal_period_rollups`:
//! - 4 periods: `DAILY`, `WEEKLY`, `MONTHLY`, `YEARLY`
//! - 2 calendars: `CALENDAR` (Jan 1–Dec 31 IST) and `INDIAN_FY` (Apr 1–Mar 31 IST)
//! - 8+ grouping dimensions: `ALL`, `BROKER`, `STRATEGY`, `SYMBOL`, `REGIME`,
//!   `DAY_OF_WEEK`, `HOUR_IST`, `SIDE`, `PLAYBOOK_TAG`, `MISTAKE_TAG`.

use std::collections::BTreeMap;

use chrono::{Datelike, Duration as ChronoDuration, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use tf_core::fixed_point::Paise;

/// Calendar basis (`CALENDAR` Jan–Dec vs `INDIAN_FY` Apr–Mar IST).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CalendarMode {
    /// Standard Jan 1 – Dec 31 calendar year.
    Calendar,
    /// Indian Financial Year Apr 1 – Mar 31 IST (`FY2025-26`).
    IndianFy,
}

/// Period granularity matching `m0022` `journal_period_rollups.period_type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PeriodType {
    /// Single trading day (`YYYY-MM-DD`).
    Daily,
    /// ISO week (`YYYY-Www`).
    Weekly,
    /// Calendar month (`YYYY-MM`).
    Monthly,
    /// Full calendar year (`YYYY`) or Indian FY (`FY2025-26`).
    Yearly,
}

/// Grouping dimension matching `m0022` `journal_period_rollups.group_by_dim` (11 total axes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GroupByDim {
    /// Unsegmented total.
    All,
    /// Broker (`DHAN`, `ZERODHA`, `FYERS`).
    Broker,
    /// Strategy ID.
    Strategy,
    /// Underlying symbol.
    Symbol,
    /// Market segment (`EQ`, `FNO`, `COM`).
    Segment,
    /// Regime label.
    Regime,
    /// Day of week (`MON..SUN`).
    DayOfWeek,
    /// IST hour bucket (`09..23`).
    HourIst,
    /// Trade side (`LONG`, `SHORT`).
    Side,
    /// Operator playbook tag.
    PlaybookTag,
    /// Operator mistake tag.
    MistakeTag,
}

impl GroupByDim {
    /// All 10 core dimensions (`Broker..MistakeTag`) plus `All` matching `m0022`.
    pub const ALL_DIMS: [Self; 11] = [
        Self::All,
        Self::Broker,
        Self::Strategy,
        Self::Symbol,
        Self::Segment,
        Self::Regime,
        Self::DayOfWeek,
        Self::HourIst,
        Self::Side,
        Self::PlaybookTag,
        Self::MistakeTag,
    ];
}

/// Sealed trade record feeding deterministic integer rollup aggregation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedTradeRollupInput {
    /// Civil trade date in IST.
    pub trade_date_ist: NaiveDate,
    /// IST hour (`0..=23`).
    pub hour_ist: u8,
    /// Execution mode (`LIVE`, `PAPER`, `SHADOW`).
    pub mode: String,
    /// Broker name (`DHAN`, `ZERODHA`, `FYERS`).
    pub broker: String,
    /// Strategy ID.
    pub strategy_id: String,
    /// Symbol.
    pub symbol: String,
    /// Market segment (`EQ`, `FNO`, `COM`).
    #[serde(default)]
    pub segment: String,
    /// Regime label.
    pub regime: String,
    /// Side (`LONG` or `SHORT`).
    pub side: String,
    /// Operator playbook tag (`UNTAGGED` if none).
    pub tag: String,
    /// Operator mistake tag (`NONE` if none).
    #[serde(default)]
    pub mistake_tag: String,
    /// Gross realized PnL (`paise`).
    pub gross_pnl_paise: Paise,
    /// Total statutory charges (`paise >= 0`).
    pub total_fees_paise: Paise,
    /// Total L5 slippage (`paise`).
    pub total_slippage_paise: Paise,
    /// Net PnL (`gross - fees`, `paise`).
    pub net_pnl_paise: Paise,
    /// Entry efficiency (`0..=10_000` bps).
    pub entry_efficiency_bps: i32,
    /// Exit efficiency (`0..=10_000` bps).
    pub exit_efficiency_bps: i32,
    /// Hold duration in seconds.
    pub hold_secs: i32,
    /// Optional edge ratio (`bps >= 0`).
    #[serde(default)]
    pub edge_ratio_bps: i32,
    /// Skipped signal count associated with this day/group.
    #[serde(default)]
    pub skipped_signal_count: i32,
    /// Blocked winning opportunities (`paise >= 0`).
    #[serde(default)]
    pub winners_blocked_paise: i64,
    /// Dodged losing opportunities (`paise >= 0`).
    #[serde(default)]
    pub losses_dodged_paise: i64,
}

/// Materialized row matching `m0022` `journal_period_rollups` constraints verbatim.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalPeriodRollupRow {
    /// Calendar basis (`CALENDAR` or `INDIAN_FY`).
    pub calendar_mode: CalendarMode,
    /// Period granularity.
    pub period_type: PeriodType,
    /// Canonical period key (`2026-04-01`, `2026-W14`, `2026-04`, `FY2026-27`, `2026`).
    pub period_key: String,
    /// Inclusive period start date.
    pub period_start_date: NaiveDate,
    /// Inclusive period end date.
    pub period_end_date: NaiveDate,
    /// Mode (`LIVE`, `PAPER`, `SHADOW`).
    pub mode: String,
    /// Grouping dimension.
    pub group_by_dim: GroupByDim,
    /// Grouping value.
    pub group_by_val: String,
    /// Total closed trades (`win + loss + breakeven`).
    pub trade_count: i32,
    /// Winning trade count (`net > 0`).
    pub win_count: i32,
    /// Losing trade count (`net < 0`).
    pub loss_count: i32,
    /// Breakeven trade count (`net == 0`).
    pub breakeven_count: i32,
    /// Win rate in integer bps (`0..=10_000`).
    pub win_rate_bps: i32,
    /// Sum of gross PnL (`paise`).
    pub gross_pnl_paise: i64,
    /// Sum of fees (`paise >= 0`).
    pub total_fees_paise: i64,
    /// Sum of slippage (`paise`).
    pub total_slippage_paise: i64,
    /// Sum of net PnL (`gross - fees`, `paise`).
    pub net_pnl_paise: i64,
    /// Profit factor in integer bps (`gross_wins * 10_000 / abs_gross_losses`, capped `999_999`).
    pub profit_factor_bps: i32,
    /// Expectancy per trade in integer paise (`net_pnl / trade_count`).
    pub expectancy_paise: i64,
    /// Expectancy R in bps (`mean(net_pnl) * 10_000 / max(mean_loss, 1)`).
    pub expectancy_r_bps: i32,
    /// Annualized integer Sharpe × 100 (float-free `i128` isqrt).
    pub sharpe_100x: i32,
    /// Annualized integer Sortino × 100 (float-free `i128` isqrt).
    pub sortino_100x: i32,
    /// Peak-to-trough max drawdown in exact integer paise (`>= 0`).
    pub max_drawdown_paise: i64,
    /// Peak-to-trough max drawdown in bps (`>= 0`).
    pub max_drawdown_bps: i32,
    /// Mean entry efficiency (`0..=10_000` bps).
    pub avg_entry_efficiency_bps: i32,
    /// Mean exit efficiency (`0..=10_000` bps).
    pub avg_exit_efficiency_bps: i32,
    /// Mean edge ratio (`bps >= 0`).
    pub avg_edge_ratio_bps: i32,
    /// Mean hold seconds.
    pub avg_hold_secs: i32,
    /// Total skipped signals in period.
    pub skipped_signal_count: i32,
    /// Blocked winning opportunities (`paise >= 0`).
    pub winners_blocked_paise: i64,
    /// Dodged losing opportunities (`paise >= 0`).
    pub losses_dodged_paise: i64,
}

/// Resolve canonical `(period_key, period_start_date, period_end_date)` for a civil IST date.
#[must_use]
pub fn resolve_period_bounds(
    date: NaiveDate,
    calendar_mode: CalendarMode,
    period_type: PeriodType,
) -> (String, NaiveDate, NaiveDate) {
    match period_type {
        PeriodType::Daily => (date.format("%Y-%m-%d").to_string(), date, date),
        PeriodType::Weekly => {
            let iso = date.iso_week();
            let days_from_mon = i64::from(date.weekday().num_days_from_monday());
            let start = date - ChronoDuration::days(days_from_mon);
            let end = start + ChronoDuration::days(6);
            (format!("{:04}-W{:02}", iso.year(), iso.week()), start, end)
        }
        PeriodType::Monthly => {
            let start = NaiveDate::from_ymd_opt(date.year(), date.month(), 1).unwrap_or(date);
            let (ny, nm) = if date.month() == 12 {
                (date.year() + 1, 1)
            } else {
                (date.year(), date.month() + 1)
            };
            let end =
                NaiveDate::from_ymd_opt(ny, nm, 1).map_or(date, |d| d - ChronoDuration::days(1));
            (
                format!("{:04}-{:02}", date.year(), date.month()),
                start,
                end,
            )
        }
        PeriodType::Yearly => match calendar_mode {
            CalendarMode::Calendar => {
                let y = date.year();
                let start = NaiveDate::from_ymd_opt(y, 1, 1).unwrap_or(date);
                let end = NaiveDate::from_ymd_opt(y, 12, 31).unwrap_or(date);
                (format!("{y:04}"), start, end)
            }
            CalendarMode::IndianFy => {
                let fy_start_year = if date.month() >= 4 {
                    date.year()
                } else {
                    date.year() - 1
                };
                let fy_end_year = fy_start_year + 1;
                let start = NaiveDate::from_ymd_opt(fy_start_year, 4, 1).unwrap_or(date);
                let end = NaiveDate::from_ymd_opt(fy_end_year, 3, 31).unwrap_or(date);
                (
                    format!("FY{fy_start_year:04}-{:02}", fy_end_year % 100),
                    start,
                    end,
                )
            }
        },
    }
}

fn dow_label(w: Weekday) -> &'static str {
    match w {
        Weekday::Mon => "MON",
        Weekday::Tue => "TUE",
        Weekday::Wed => "WED",
        Weekday::Thu => "THU",
        Weekday::Fri => "FRI",
        Weekday::Sat => "SAT",
        Weekday::Sun => "SUN",
    }
}

fn dim_value(trade: &SealedTradeRollupInput, dim: GroupByDim) -> String {
    match dim {
        GroupByDim::All => "ALL".to_string(),
        GroupByDim::Broker => trade.broker.clone(),
        GroupByDim::Strategy => trade.strategy_id.clone(),
        GroupByDim::Symbol => trade.symbol.clone(),
        GroupByDim::Segment => {
            if trade.segment.is_empty() {
                match trade.broker.as_str() {
                    "ZERODHA" => "EQ".to_string(),
                    "FYERS" => "COM".to_string(),
                    _ => "FNO".to_string(),
                }
            } else {
                trade.segment.clone()
            }
        }
        GroupByDim::Regime => trade.regime.clone(),
        GroupByDim::DayOfWeek => dow_label(trade.trade_date_ist.weekday()).to_string(),
        GroupByDim::HourIst => format!("{:02}", trade.hour_ist),
        GroupByDim::Side => trade.side.clone(),
        GroupByDim::PlaybookTag => {
            if trade.tag.is_empty() {
                "UNTAGGED".to_string()
            } else {
                trade.tag.clone()
            }
        }
        GroupByDim::MistakeTag => {
            if trade.mistake_tag.is_empty() {
                "NONE".to_string()
            } else {
                trade.mistake_tag.clone()
            }
        }
    }
}

/// Exact integer floor square root over `u128` (100% float-free `ARCH-09`).
const fn isqrt_u128(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x = 1_u128 << ((128 - n.leading_zeros()).div_ceil(2));
    loop {
        let next = (x + n / x) / 2;
        if next >= x {
            return x;
        }
        x = next;
    }
}

#[derive(Default)]
struct RollupAcc {
    start: Option<NaiveDate>,
    end: Option<NaiveDate>,
    trade_count: i32,
    win_count: i32,
    loss_count: i32,
    breakeven_count: i32,
    gross_pnl_i128: i128,
    fees_i128: i128,
    slip_i128: i128,
    net_pnl_i128: i128,
    sum_pos_net_i128: i128,
    sum_neg_net_abs_i128: i128,
    running_equity_i128: i128,
    peak_equity_i128: i128,
    max_dd_i128: i128,
    sum_entry_eff: i128,
    sum_exit_eff: i128,
    sum_edge_ratio: i128,
    sum_hold_secs: i128,
    skipped_signal_count: i32,
    winners_blocked_i128: i128,
    losses_dodged_i128: i128,
    nets: Vec<i128>,
}

/// Compute exact deterministic integer rollups across the requested calendar, period, and dimension.
#[must_use]
pub fn compute_period_rollups(
    trades: &[SealedTradeRollupInput],
    calendar_mode: CalendarMode,
    period_type: PeriodType,
    dim: GroupByDim,
) -> Vec<JournalPeriodRollupRow> {
    let mut grouped: BTreeMap<(String, String, String), RollupAcc> = BTreeMap::new();

    for t in trades {
        let (period_key, start, end) =
            resolve_period_bounds(t.trade_date_ist, calendar_mode, period_type);
        let val = dim_value(t, dim);
        let acc = grouped
            .entry((period_key, t.mode.clone(), val))
            .or_default();
        acc.start = Some(start);
        acc.end = Some(end);
        acc.trade_count += 1;
        let net = i128::from(t.gross_pnl_paise.0) - i128::from(t.total_fees_paise.0.max(0));
        if net > 0 {
            acc.win_count += 1;
            acc.sum_pos_net_i128 += net;
        } else if net < 0 {
            acc.loss_count += 1;
            acc.sum_neg_net_abs_i128 += -net;
        } else {
            acc.breakeven_count += 1;
        }
        acc.gross_pnl_i128 += i128::from(t.gross_pnl_paise.0);
        acc.fees_i128 += i128::from(t.total_fees_paise.0.max(0));
        acc.slip_i128 += i128::from(t.total_slippage_paise.0);
        acc.net_pnl_i128 += net;
        acc.running_equity_i128 += net;
        if acc.running_equity_i128 > acc.peak_equity_i128 {
            acc.peak_equity_i128 = acc.running_equity_i128;
        }
        let dd = acc.peak_equity_i128 - acc.running_equity_i128;
        if dd > acc.max_dd_i128 {
            acc.max_dd_i128 = dd;
        }
        acc.sum_entry_eff += i128::from(t.entry_efficiency_bps.clamp(0, 10_000));
        acc.sum_exit_eff += i128::from(t.exit_efficiency_bps.clamp(0, 10_000));
        acc.sum_edge_ratio += i128::from(t.edge_ratio_bps.max(0));
        acc.sum_hold_secs += i128::from(t.hold_secs.max(0));
        acc.skipped_signal_count = acc
            .skipped_signal_count
            .saturating_add(t.skipped_signal_count.max(0));
        acc.winners_blocked_i128 += i128::from(t.winners_blocked_paise.max(0));
        acc.losses_dodged_i128 += i128::from(t.losses_dodged_paise.max(0));
        acc.nets.push(net);
    }

    let mut rows = Vec::with_capacity(grouped.len());
    for ((period_key, mode, group_by_val), acc) in grouped {
        let count_i128 = i128::from(acc.trade_count.max(1));
        let win_rate_bps =
            i32::try_from((i128::from(acc.win_count) * 10_000) / count_i128).unwrap_or(0);
        let profit_factor_bps = if acc.sum_neg_net_abs_i128 > 0 {
            let pf = (acc.sum_pos_net_i128 * 10_000) / acc.sum_neg_net_abs_i128;
            i32::try_from(pf.min(999_999)).unwrap_or(999_999)
        } else if acc.sum_pos_net_i128 > 0 {
            999_999
        } else {
            0
        };
        let mean = acc.net_pnl_i128 / count_i128;
        let avg_loss = if acc.loss_count > 0 {
            (acc.sum_neg_net_abs_i128 / i128::from(acc.loss_count)).max(1)
        } else {
            mean.abs().max(1)
        };
        let expectancy_r_bps = i32::try_from((mean * 10_000) / avg_loss).unwrap_or(0);
        let mut var_sum: u128 = 0;
        let mut down_sum: u128 = 0;
        for &n in &acc.nets {
            let d = n - mean;
            let ds = d.unsigned_abs();
            var_sum = var_sum.saturating_add(ds.saturating_mul(ds));
            if n < 0 {
                let ns = n.unsigned_abs();
                down_sum = down_sum.saturating_add(ns.saturating_mul(ns));
            }
        }
        let std_dev = isqrt_u128(var_sum / (count_i128.unsigned_abs().max(1)));
        let down_dev = isqrt_u128(down_sum / (count_i128.unsigned_abs().max(1)));
        let ann_sqrt = 1581_i128; // sqrt(250) * 100
        let sharpe_100x = if std_dev > 0 {
            i32::try_from((mean * ann_sqrt) / (std_dev as i128)).unwrap_or(0)
        } else {
            0
        };
        let sortino_100x = if down_dev > 0 {
            i32::try_from((mean * ann_sqrt) / (down_dev as i128)).unwrap_or(0)
        } else {
            0
        };
        let denom_dd = acc
            .peak_equity_i128
            .abs()
            .max(acc.gross_pnl_i128.abs())
            .max(1);
        let max_drawdown_bps = i32::try_from((acc.max_dd_i128 * 10_000) / denom_dd).unwrap_or(0);
        rows.push(JournalPeriodRollupRow {
            calendar_mode,
            period_type,
            period_key,
            period_start_date: acc.start.unwrap_or(NaiveDate::MIN),
            period_end_date: acc.end.unwrap_or(NaiveDate::MIN),
            mode,
            group_by_dim: dim,
            group_by_val,
            trade_count: acc.trade_count,
            win_count: acc.win_count,
            loss_count: acc.loss_count,
            breakeven_count: acc.breakeven_count,
            win_rate_bps,
            gross_pnl_paise: i64::try_from(acc.gross_pnl_i128).unwrap_or(0),
            total_fees_paise: i64::try_from(acc.fees_i128).unwrap_or(0),
            total_slippage_paise: i64::try_from(acc.slip_i128).unwrap_or(0),
            net_pnl_paise: i64::try_from(acc.net_pnl_i128).unwrap_or(0),
            profit_factor_bps,
            expectancy_paise: i64::try_from(mean).unwrap_or(0),
            expectancy_r_bps,
            sharpe_100x,
            sortino_100x,
            max_drawdown_paise: i64::try_from(acc.max_dd_i128).unwrap_or(0),
            max_drawdown_bps,
            avg_entry_efficiency_bps: i32::try_from(acc.sum_entry_eff / count_i128).unwrap_or(0),
            avg_exit_efficiency_bps: i32::try_from(acc.sum_exit_eff / count_i128).unwrap_or(0),
            avg_edge_ratio_bps: i32::try_from(acc.sum_edge_ratio / count_i128).unwrap_or(0),
            avg_hold_secs: i32::try_from(acc.sum_hold_secs / count_i128).unwrap_or(0),
            skipped_signal_count: acc.skipped_signal_count,
            winners_blocked_paise: i64::try_from(acc.winners_blocked_i128).unwrap_or(0),
            losses_dodged_paise: i64::try_from(acc.losses_dodged_i128).unwrap_or(0),
        });
    }
    rows
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
mod tests {
    use super::*;

    fn trade(
        y: i32,
        m: u32,
        d: u32,
        hour: u8,
        broker: &str,
        strat: &str,
        sym: &str,
        regime: &str,
        side: &str,
        tag: &str,
        gross: i64,
        fees: i64,
    ) -> SealedTradeRollupInput {
        SealedTradeRollupInput {
            trade_date_ist: NaiveDate::from_ymd_opt(y, m, d).expect("date"),
            hour_ist: hour,
            mode: "LIVE".to_string(),
            broker: broker.to_string(),
            strategy_id: strat.to_string(),
            symbol: sym.to_string(),
            segment: "FNO".to_string(),
            regime: regime.to_string(),
            side: side.to_string(),
            tag: tag.to_string(),
            mistake_tag: "NONE".to_string(),
            gross_pnl_paise: Paise(gross),
            total_fees_paise: Paise(fees),
            total_slippage_paise: Paise(450),
            net_pnl_paise: Paise(gross - fees),
            entry_efficiency_bps: 7_800,
            exit_efficiency_bps: 8_100,
            hold_secs: 420,
            edge_ratio_bps: 24_000,
            skipped_signal_count: 0,
            winners_blocked_paise: 0,
            losses_dodged_paise: 0,
        }
    }

    #[test]
    fn indian_fy_vs_calendar_boundaries_and_8_dimension_zero_paise_reconciliation() {
        // March 31, 2026 belongs to FY2025-26; April 1, 2026 belongs to FY2026-27;
        // both belong to Calendar year 2026!
        let trades = vec![
            trade(
                2026, 3, 31, 10, "DHAN", "s1", "NIFTY", "TREND", "LONG", "ORB", 50_000, 3_200,
            ),
            trade(
                2026, 4, 1, 11, "ZERODHA", "s2", "RELIANCE", "RANGE", "SHORT", "VWAP", -15_000,
                2_100,
            ),
            trade(
                2026, 4, 2, 14, "FYERS", "s1", "CRUDEOIL", "VOL_HIGH", "LONG", "BREAKOUT", 80_000,
                4_500,
            ),
        ];

        let fy_rows = compute_period_rollups(
            &trades,
            CalendarMode::IndianFy,
            PeriodType::Yearly,
            GroupByDim::All,
        );
        assert_eq!(fy_rows.len(), 2);
        assert_eq!(fy_rows[0].period_key, "FY2025-26");
        assert_eq!(fy_rows[1].period_key, "FY2026-27");

        let cal_rows = compute_period_rollups(
            &trades,
            CalendarMode::Calendar,
            PeriodType::Yearly,
            GroupByDim::All,
        );
        assert_eq!(cal_rows.len(), 1);
        assert_eq!(cal_rows[0].period_key, "2026");
        let total_net = cal_rows[0].net_pnl_paise;
        assert_eq!(
            total_net,
            (50_000 - 3_200) + (-15_000 - 2_100) + (80_000 - 4_500)
        );

        // Exact zero-paise reconciliation across ALL 8 dimensions!
        for dim in GroupByDim::ALL_DIMS {
            let rows =
                compute_period_rollups(&trades, CalendarMode::Calendar, PeriodType::Yearly, dim);
            let sum_net: i64 = rows.iter().map(|r| r.net_pnl_paise).sum();
            let sum_trades: i32 = rows.iter().map(|r| r.trade_count).sum();
            assert_eq!(sum_net, total_net, "dimension {dim:?} net mismatch");
            assert_eq!(sum_trades, 3, "dimension {dim:?} count mismatch");
            for r in &rows {
                assert_eq!(
                    r.win_count + r.loss_count + r.breakeven_count,
                    r.trade_count
                );
                assert_eq!(r.gross_pnl_paise - r.total_fees_paise, r.net_pnl_paise);
            }
        }
    }
}
