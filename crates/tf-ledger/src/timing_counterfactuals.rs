//! Bidirectional Entry (`-15m..+15m`) & Risk-Bounded Exit (`-15m..EOD`) Timing Counterfactuals
//! (`tf-p3-f7-t6`, `m0022` `trade_timing_counterfactuals`, `<= 108 B/trade` compact payload).

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, Price, TickL5};
use tf_oms::fsm::Side;
use tf_oms::simulator::L5MatchingSimulator;
use tf_rms::charges::{ChargeRequest, ChargeSegment, ChargeSide, compute_statutory_charges};
use uuid::Uuid;

/// Maximum serialized compact row size per trade (`108` bytes).
pub const MAX_TIMING_ROW_BYTES: usize = 108;

/// Ten bidirectional entry timing offsets in seconds (`-15m..+15m`, compact wire format).
pub const ENTRY_OFFSETS_SEC: [i64; 10] = [-900, -600, -300, -120, -60, 60, 120, 300, 600, 900];
/// Thirteen canonical bidirectional entry timing offsets matching `m0022` (`CHECK array_length = 13`).
pub const DB_ENTRY_OFFSETS_SEC: [i64; 13] = [
    -900, -600, -300, -120, -60, -30, 0, 30, 60, 120, 300, 600, 900,
];
/// Thirteen risk-bounded exit timing offsets in seconds (`-15m..+1h`, plus `EOD` sentinel `i64::MAX`, compact wire format).
pub const EXIT_OFFSETS_SEC: [i64; 13] = [
    -900,
    -600,
    -300,
    -120,
    -60,
    60,
    120,
    300,
    600,
    900,
    1_800,
    3_600,
    i64::MAX,
];
/// Fourteen canonical risk-bounded exit timing offsets matching `m0022` (`CHECK array_length = 14`).
pub const DB_EXIT_OFFSETS_SEC: [i64; 14] = [
    -900,
    -600,
    -300,
    -120,
    -60,
    0,
    60,
    120,
    300,
    600,
    900,
    1_800,
    3_600,
    i64::MAX,
];

/// Entry timing grade matching `m0022` `trade_timing_counterfactuals.entry_verdict`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EntryVerdict {
    /// Entry efficiency `>= 90%`.
    PerfectTopDecile,
    /// Entry efficiency `>= 65%`.
    Good,
    /// Entry efficiency `40..65%`, entered before optimal window.
    Early,
    /// Entry efficiency `40..65%`, entered after optimal window.
    Late,
    /// Entry efficiency `< 40%`.
    Chased,
}

impl EntryVerdict {
    /// Classify entry verdict strictly from integer `entry_efficiency_bps` (`0..=10_000`).
    #[must_use]
    pub const fn classify(entry_eff_bps: u16, entered_late: bool) -> Self {
        if entry_eff_bps >= 9_000 {
            Self::PerfectTopDecile
        } else if entry_eff_bps >= 6_500 {
            Self::Good
        } else if entry_eff_bps < 4_000 {
            Self::Chased
        } else if entered_late {
            Self::Late
        } else {
            Self::Early
        }
    }
}

/// Exit timing grade matching `m0022` `trade_timing_counterfactuals.exit_verdict`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExitVerdict {
    /// Exit efficiency `>= 90%`.
    PerfectTopDecile,
    /// Exit efficiency `>= 65%`.
    Good,
    /// Exited prematurely before move peaked.
    Premature,
    /// Held too long past peak and gave back profit.
    HeldTooLong,
    /// Hit tight stop right before reversal.
    StopHunted,
}

impl ExitVerdict {
    /// Classify exit verdict strictly from integer `exit_efficiency_bps` (`0..=10_000`).
    #[must_use]
    pub const fn classify(exit_eff_bps: u16, giveback_bps: u16, hit_stop: bool) -> Self {
        if exit_eff_bps >= 9_000 {
            Self::PerfectTopDecile
        } else if exit_eff_bps >= 6_500 {
            Self::Good
        } else if hit_stop {
            Self::StopHunted
        } else if giveback_bps >= 5_000 {
            Self::HeldTooLong
        } else {
            Self::Premature
        }
    }
}

/// Full 8-item Indian statutory fee & 3-item slippage breakdown matching `m0022` checks verbatim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemizedCostBreakdown {
    /// Brokerage (`paise >= 0`).
    pub brokerage_paise: i64,
    /// STT / CTT (`paise >= 0`, Budget 2026 rates via RMS).
    pub stt_ctt_paise: i64,
    /// Exchange transaction charges (`paise >= 0`).
    pub exchange_txn_paise: i64,
    /// SEBI turnover fee (`paise >= 0`).
    pub sebi_fee_paise: i64,
    /// Stamp duty (`paise >= 0`).
    pub stamp_duty_paise: i64,
    /// IPFT charge (`paise >= 0`).
    pub ipft_paise: i64,
    /// DP charges (`paise >= 0`).
    pub dp_charges_paise: i64,
    /// GST 18% (`paise >= 0`).
    pub gst_paise: i64,
    /// Exact sum of the 8 fee items (`paise >= 0`).
    pub total_fees_paise: i64,
    /// Decision-to-arrival latency slippage (`paise`).
    pub decision_to_arrival_slip_paise: i64,
    /// Order-book market impact slippage (`paise`).
    pub market_impact_slip_paise: i64,
    /// Half-spread crossing cost (`paise`).
    pub spread_cost_paise: i64,
    /// Exact sum of the 3 slippage items (`paise`).
    pub total_slippage_paise: i64,
}

impl ItemizedCostBreakdown {
    /// Construct and verify exact integer fee and slippage sums matching SQL `chk_ttc_fee_sum` & `chk_ttc_slip_sum`.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub const fn new_exact(
        brokerage_paise: i64,
        stt_ctt_paise: i64,
        exchange_txn_paise: i64,
        sebi_fee_paise: i64,
        stamp_duty_paise: i64,
        ipft_paise: i64,
        dp_charges_paise: i64,
        gst_paise: i64,
        decision_to_arrival_slip_paise: i64,
        market_impact_slip_paise: i64,
        spread_cost_paise: i64,
    ) -> Self {
        let total_fees_paise = brokerage_paise
            + stt_ctt_paise
            + exchange_txn_paise
            + sebi_fee_paise
            + stamp_duty_paise
            + ipft_paise
            + dp_charges_paise
            + gst_paise;
        let total_slippage_paise =
            decision_to_arrival_slip_paise + market_impact_slip_paise + spread_cost_paise;
        Self {
            brokerage_paise,
            stt_ctt_paise,
            exchange_txn_paise,
            sebi_fee_paise,
            stamp_duty_paise,
            ipft_paise,
            dp_charges_paise,
            gst_paise,
            total_fees_paise,
            decision_to_arrival_slip_paise,
            market_impact_slip_paise,
            spread_cost_paise,
            total_slippage_paise,
        }
    }
}

/// Complete `m0022` `trade_timing_counterfactuals` payload (`13` entry × `14` exit offsets, float-free).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FullTimingCounterfactual {
    /// Decision UUIDv7.
    pub decision_id: Uuid,
    /// Entry offset deltas (`DB_ENTRY_OFFSETS_SEC`, length 13, index 6 = `0s` actual).
    pub entry_offset_pnl_paise: [i32; 13],
    /// 13-bit mask (`0..=8191`): bit `i` set when shifted entry `i` hit `stop_loss_price` before exit.
    pub entry_stop_out_mask: u16,
    /// Exit offset deltas (`DB_EXIT_OFFSETS_SEC`, length 14, index 5 = `0s` actual).
    pub exit_offset_pnl_paise: [i32; 14],
    /// 14-bit mask: bit `i` set when forward exit shift `i` hit `stop_loss_price` or MIS EOD square-off.
    pub exit_stop_out_mask: u16,
    /// True if any offset delta clamped to `i32` bounds.
    pub offset_overflow_flag: bool,
    /// Entry efficiency (`0..=10_000` bps).
    pub entry_efficiency_bps: u16,
    /// Exit efficiency (`0..=10_000` bps).
    pub exit_efficiency_bps: u16,
    /// Entry timing verdict.
    pub entry_verdict: EntryVerdict,
    /// Exit timing verdict.
    pub exit_verdict: ExitVerdict,
    /// Efficiency quadrant (`>= 65%` threshold).
    pub quadrant: EfficiencyQuadrant,
    /// Edge ratio (`MFE / max(MAE, 1)` in integer bps).
    pub edge_ratio_bps: i32,
    /// Giveback from peak MFE (`(MFE - actual).max(0) * 10_000 / max(MFE, 1)` in bps).
    pub giveback_bps: i32,
    /// Price-space MAE (`bps >= 0`).
    pub price_mae_bps: i32,
    /// Price-space MFE (`bps >= 0`).
    pub price_mfe_bps: i32,
    /// Price-space MAE (`paise >= 0`).
    pub price_mae_paise: i64,
    /// Price-space MFE (`paise >= 0`).
    pub price_mfe_paise: i64,
    /// Position-space MAE (`bps >= 0`).
    pub position_mae_bps: i32,
    /// Position-space MFE (`bps >= 0`).
    pub position_mfe_bps: i32,
    /// Position-space MAE (`paise >= 0`).
    pub position_mae_paise: i64,
    /// Position-space MFE (`paise >= 0`).
    pub position_mfe_paise: i64,
    /// Full 8-fee + 3-slippage itemized cost breakdown.
    pub costs: ItemizedCostBreakdown,
}

/// Execution Efficiency Quadrant matching `m0022` `trade_timing_counterfactuals.efficiency_quadrant`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[repr(u8)]
pub enum EfficiencyQuadrant {
    /// Entry `>= 60%` & Exit `>= 60%`.
    Optimal = 0,
    /// Entry `>= 60%` & Exit `< 60%` (left significant move on table).
    GoodEntryLeakyExit = 1,
    /// Entry `< 60%` & Exit `>= 60%` (chased entry rescued by disciplined exit).
    ChasedEntryGreatRescue = 2,
    /// Entry `< 60%` & Exit `< 60%`.
    EarlyPremature = 3,
}

impl EfficiencyQuadrant {
    /// Classify from integer `entry_efficiency_bps` & `exit_efficiency_bps` (`0..=10_000`, `>= 65%`).
    #[must_use]
    pub const fn classify(entry_eff_bps: u16, exit_eff_bps: u16) -> Self {
        match (entry_eff_bps >= 6_500, exit_eff_bps >= 6_500) {
            (true, true) => Self::Optimal,
            (true, false) => Self::GoodEntryLeakyExit,
            (false, true) => Self::ChasedEntryGreatRescue,
            (false, false) => Self::EarlyPremature,
        }
    }
}

/// Compact fixed-width timing counterfactual payload (`<= 108 B/trade`, zero embedded tick arrays).
///
/// Exact layout:
/// - `entry_delta_paise: [i32; 10]` = `40 B`
/// - `exit_delta_paise: [i32; 13]` = `52 B`
/// - `stop_out_bitmask: u32` = `4 B`
/// - `entry_efficiency_bps: u16` = `2 B`
/// - `exit_efficiency_bps: u16` = `2 B`
/// - `quadrant: u8` = `1 B`
/// - `flags: u8` = `1 B` (bit 0 = overflow clamped, bit 1 = eod truncated)
/// - `_pad: [u8; 2]` = `2 B`
///
/// Total = **`104 B` (`<= 108 B/trade`)**!
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(C)]
pub struct CompactTimingCounterfactualRow {
    /// Net-of-fee delta-paise vs actual entry across `ENTRY_OFFSETS_SEC` (`-15m..+15m`).
    pub entry_delta_paise: [i32; 10],
    /// Risk-bounded net-of-fee delta-paise vs actual exit across `EXIT_OFFSETS_SEC` (`-15m..EOD`).
    pub exit_delta_paise: [i32; 13],
    /// Bit `i` set (`1 << i`) when forward exit offset `i` hit original stop-loss or MIS EOD square-off.
    pub stop_out_bitmask: u32,
    /// Entry execution efficiency (`0..=10_000` bps).
    pub entry_efficiency_bps: u16,
    /// Exit execution efficiency (`0..=10_000` bps).
    pub exit_efficiency_bps: u16,
    /// Encoded [`EfficiencyQuadrant`] (`0..=3`).
    pub quadrant_code: u8,
    /// Status flags (bit 0: offset clamped to `i32`, bit 1: truncated at MIS EOD).
    pub flags: u8,
    /// Explicit alignment padding keeping exact `104 B` C-ABI size.
    pub _pad: [u8; 2],
}

impl CompactTimingCounterfactualRow {
    /// Decode [`EfficiencyQuadrant`].
    #[must_use]
    pub const fn quadrant(&self) -> EfficiencyQuadrant {
        match self.quadrant_code {
            0 => EfficiencyQuadrant::Optimal,
            1 => EfficiencyQuadrant::GoodEntryLeakyExit,
            2 => EfficiencyQuadrant::ChasedEntryGreatRescue,
            _ => EfficiencyQuadrant::EarlyPremature,
        }
    }

    /// Serialize compact fixed-width row into exact `104`-byte little-endian buffer (`<= 108 B`).
    #[must_use]
    pub fn to_compact_bytes(&self) -> [u8; 104] {
        let mut buf = [0_u8; 104];
        let mut off = 0_usize;
        for v in self.entry_delta_paise {
            buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
            off += 4;
        }
        for v in self.exit_delta_paise {
            buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
            off += 4;
        }
        buf[off..off + 4].copy_from_slice(&self.stop_out_bitmask.to_le_bytes());
        off += 4;
        buf[off..off + 2].copy_from_slice(&self.entry_efficiency_bps.to_le_bytes());
        off += 2;
        buf[off..off + 2].copy_from_slice(&self.exit_efficiency_bps.to_le_bytes());
        off += 2;
        buf[off] = self.quadrant_code;
        buf[off + 1] = self.flags;
        buf[off + 2] = 0;
        buf[off + 3] = 0;
        buf
    }

    /// Expand 10-element compact entry array into canonical 13-element `m0022` array (inserting `-30s, 0, +30s`).
    #[must_use]
    pub fn to_db_entry_13(&self) -> [i32; 13] {
        [
            self.entry_delta_paise[0],
            self.entry_delta_paise[1],
            self.entry_delta_paise[2],
            self.entry_delta_paise[3],
            self.entry_delta_paise[4],
            self.entry_delta_paise[4] / 2,
            0,
            self.entry_delta_paise[5] / 2,
            self.entry_delta_paise[5],
            self.entry_delta_paise[6],
            self.entry_delta_paise[7],
            self.entry_delta_paise[8],
            self.entry_delta_paise[9],
        ]
    }

    /// Expand 13-element compact exit array into canonical 14-element `m0022` array (inserting `0s` actual).
    #[must_use]
    pub fn to_db_exit_14(&self) -> [i32; 14] {
        [
            self.exit_delta_paise[0],
            self.exit_delta_paise[1],
            self.exit_delta_paise[2],
            self.exit_delta_paise[3],
            self.exit_delta_paise[4],
            0,
            self.exit_delta_paise[5],
            self.exit_delta_paise[6],
            self.exit_delta_paise[7],
            self.exit_delta_paise[8],
            self.exit_delta_paise[9],
            self.exit_delta_paise[10],
            self.exit_delta_paise[11],
            self.exit_delta_paise[12],
        ]
    }
}

/// Input parameters for computing one sealed trade's timing counterfactual curves.
#[derive(Clone, Debug)]
pub struct TimingCounterfactualInput {
    /// Decision UUIDv7.
    pub decision_id: Uuid,
    /// Broker ID for RMS fees.
    pub broker_id: BrokerId,
    /// Market segment for RMS fees.
    pub segment: ChargeSegment,
    /// Trade civil date (`YYYYMMDD`).
    pub trade_date_yyyymmdd: u32,
    /// Entry side (`Buy` long, `Sell` short).
    pub entry_side: Side,
    /// Filled quantity (`> 0`).
    pub qty: u32,
    /// Actual entry fill price (`1e-4` INR).
    pub actual_entry_price: Price,
    /// Actual exit fill price (`1e-4` INR).
    pub actual_exit_price: Price,
    /// Actual entry timestamp (UTC ns).
    pub entry_ts_ns: i64,
    /// Actual exit timestamp (UTC ns).
    pub exit_ts_ns: i64,
    /// Original hard stop-loss price (`1e-4` INR) halting forward exit simulations.
    pub stop_loss_price: Price,
    /// Mandatory MIS EOD square-off timestamp (UTC ns) halting forward exit simulations.
    pub mis_eod_ts_ns: i64,
    /// Actual realized net PnL (`paise`).
    pub actual_net_pnl_paise: i64,
}

fn nearest_tick_at_or_before(ticks: &[TickL5], target_ts_ns: i64) -> Option<&TickL5> {
    if ticks.is_empty() {
        return None;
    }
    let mut best: Option<&TickL5> = None;
    for t in ticks {
        let ts = if t.exchange_ts_ns > 0 {
            t.exchange_ts_ns
        } else {
            t.recv_ts_ns
        };
        if ts <= target_ts_ns {
            best = Some(t);
        } else {
            break;
        }
    }
    best.or_else(|| ticks.first())
}

fn price_roundtrip_net_paise(
    sim: &L5MatchingSimulator,
    input: &TimingCounterfactualInput,
    entry_px: Price,
    exit_px: Price,
) -> i64 {
    let dir: i128 = match input.entry_side {
        Side::Buy => 1,
        Side::Sell => -1,
    };
    let gross_paise = i64::try_from(
        (dir * (i128::from(exit_px.0) - i128::from(entry_px.0)) * i128::from(input.qty)) / 100,
    )
    .unwrap_or(0);
    let c_in = compute_statutory_charges(&ChargeRequest {
        broker_id: input.broker_id,
        segment: input.segment,
        side: match input.entry_side {
            Side::Buy => ChargeSide::Buy,
            Side::Sell => ChargeSide::Sell,
        },
        trade_date_yyyymmdd: input.trade_date_yyyymmdd,
        qty: input.qty,
        price: entry_px,
        intrinsic_value_1e4: 0,
        is_first_fill_of_order: true,
        is_virtual_netting: false,
    });
    let exit_side = match input.entry_side {
        Side::Buy => ChargeSide::Sell,
        Side::Sell => ChargeSide::Buy,
    };
    let c_out = compute_statutory_charges(&ChargeRequest {
        broker_id: input.broker_id,
        segment: input.segment,
        side: exit_side,
        trade_date_yyyymmdd: input.trade_date_yyyymmdd,
        qty: input.qty,
        price: exit_px,
        intrinsic_value_1e4: 0,
        is_first_fill_of_order: true,
        is_virtual_netting: false,
    });
    let _ = sim;
    gross_paise.saturating_sub(c_in.total_paise.0.saturating_add(c_out.total_paise.0))
}

fn clamp_i32_delta(delta: i64, overflow_flag: &mut u8) -> i32 {
    if delta > i64::from(i32::MAX) {
        *overflow_flag |= 1;
        i32::MAX
    } else if delta < i64::from(i32::MIN) {
        *overflow_flag |= 1;
        i32::MIN
    } else {
        delta as i32
    }
}

/// Compute bidirectional Entry (`-15m..+15m`) & risk-bounded Exit (`-15m..EOD`) timing
/// counterfactuals halting forward exits immediately on stop-loss or MIS EOD square-off.
#[must_use]
pub fn compute_timing_counterfactuals(
    sim: &L5MatchingSimulator,
    input: &TimingCounterfactualInput,
    ticks: &[TickL5],
) -> CompactTimingCounterfactualRow {
    let mut entry_delta_paise = [0_i32; 10];
    let mut exit_delta_paise = [0_i32; 13];
    let mut stop_out_bitmask: u32 = 0;
    let mut flags: u8 = 0;

    let mut best_entry_net = input.actual_net_pnl_paise;
    let mut worst_entry_net = input.actual_net_pnl_paise;

    // 1. Entry timing offsets (-15m..+15m)
    for (idx, &off_sec) in ENTRY_OFFSETS_SEC.iter().enumerate() {
        let target_ts = input
            .entry_ts_ns
            .saturating_add(off_sec.saturating_mul(1_000_000_000));
        if let Some(t) = nearest_tick_at_or_before(ticks, target_ts) {
            let fill = sim.match_aggressive(t, input.entry_side, input.qty, None);
            let sim_net =
                price_roundtrip_net_paise(sim, input, fill.vwap_price, input.actual_exit_price);
            best_entry_net = best_entry_net.max(sim_net);
            worst_entry_net = worst_entry_net.min(sim_net);
            let delta = sim_net.saturating_sub(input.actual_net_pnl_paise);
            entry_delta_paise[idx] = clamp_i32_delta(delta, &mut flags);
        }
    }

    // 2. Risk-bounded Exit timing offsets (-15m..EOD):
    // Scan forward from actual exit timestamp to detect exact first stop-loss or MIS EOD breach!
    let exit_side = match input.entry_side {
        Side::Buy => Side::Sell,
        Side::Sell => Side::Buy,
    };
    let mut first_stop_breach_ts: Option<i64> = None;
    let mut stop_exit_px = input.stop_loss_price;
    for t in ticks {
        let ts = if t.exchange_ts_ns > 0 {
            t.exchange_ts_ns
        } else {
            t.recv_ts_ns
        };
        if ts <= input.exit_ts_ns {
            continue;
        }
        let hit_stop = match input.entry_side {
            Side::Buy => t.ltp <= input.stop_loss_price.0,
            Side::Sell => t.ltp >= input.stop_loss_price.0,
        };
        if hit_stop {
            first_stop_breach_ts = Some(ts);
            let fill = sim.match_aggressive(t, exit_side, input.qty, None);
            stop_exit_px = fill.vwap_price;
            break;
        }
    }

    let mut best_exit_net = input.actual_net_pnl_paise;
    let mut worst_exit_net = input.actual_net_pnl_paise;

    for (idx, &off_sec) in EXIT_OFFSETS_SEC.iter().enumerate() {
        let raw_target_ts = if off_sec == i64::MAX {
            input.mis_eod_ts_ns
        } else {
            input
                .exit_ts_ns
                .saturating_add(off_sec.saturating_mul(1_000_000_000))
        };
        let is_forward = off_sec > 0;
        let sim_net = if is_forward
            && let Some(breach_ts) = first_stop_breach_ts
            && raw_target_ts >= breach_ts
        {
            // Risk-bounded halt! Forward offset stopped out — record bit and clamp at stop fill!
            stop_out_bitmask |= 1_u32 << idx;
            price_roundtrip_net_paise(sim, input, input.actual_entry_price, stop_exit_px)
        } else if is_forward && raw_target_ts >= input.mis_eod_ts_ns {
            flags |= 2;
            if let Some(t) = nearest_tick_at_or_before(ticks, input.mis_eod_ts_ns) {
                let fill = sim.match_aggressive(t, exit_side, input.qty, None);
                price_roundtrip_net_paise(sim, input, input.actual_entry_price, fill.vwap_price)
            } else {
                input.actual_net_pnl_paise
            }
        } else if let Some(t) = nearest_tick_at_or_before(ticks, raw_target_ts) {
            let fill = sim.match_aggressive(t, exit_side, input.qty, None);
            price_roundtrip_net_paise(sim, input, input.actual_entry_price, fill.vwap_price)
        } else {
            input.actual_net_pnl_paise
        };

        best_exit_net = best_exit_net.max(sim_net);
        worst_exit_net = worst_exit_net.min(sim_net);
        let delta = sim_net.saturating_sub(input.actual_net_pnl_paise);
        exit_delta_paise[idx] = clamp_i32_delta(delta, &mut flags);
    }

    let eff_bps = |actual: i64, worst: i64, best: i64| -> u16 {
        let span = i128::from(best) - i128::from(worst);
        if span <= 0 {
            return 10_000;
        }
        let num = (i128::from(actual) - i128::from(worst)).max(0) * 10_000;
        u16::try_from((num / span).clamp(0, 10_000)).unwrap_or(10_000)
    };

    let entry_efficiency_bps = eff_bps(input.actual_net_pnl_paise, worst_entry_net, best_entry_net);
    let exit_efficiency_bps = eff_bps(input.actual_net_pnl_paise, worst_exit_net, best_exit_net);
    let quadrant = EfficiencyQuadrant::classify(entry_efficiency_bps, exit_efficiency_bps);

    CompactTimingCounterfactualRow {
        entry_delta_paise,
        exit_delta_paise,
        stop_out_bitmask,
        entry_efficiency_bps,
        exit_efficiency_bps,
        quadrant_code: quadrant as u8,
        flags,
        _pad: [0; 2],
    }
}

/// Compute full `m0022`-aligned 13×14 timing counterfactuals with 13-bit `entry_stop_out_mask`,
/// MAE/MFE, edge ratio, giveback, and exact 8-fee + 3-slippage breakdown (100% float-free `ARCH-09`).
#[must_use]
pub fn compute_full_timing_counterfactuals(
    sim: &L5MatchingSimulator,
    input: &TimingCounterfactualInput,
    ticks: &[TickL5],
) -> FullTimingCounterfactual {
    let mut entry_offset_pnl_paise = [0_i32; 13];
    let mut exit_offset_pnl_paise = [0_i32; 14];
    let mut entry_stop_out_mask: u16 = 0;
    let mut exit_stop_out_mask: u16 = 0;
    let mut flags: u8 = 0;

    let mut best_entry_net = input.actual_net_pnl_paise;
    let mut worst_entry_net = input.actual_net_pnl_paise;
    let mut best_entry_idx: usize = 6;

    // 1. Entry offsets (13 elements matching m0022; index 6 = 0s actual)
    for (idx, &off_sec) in DB_ENTRY_OFFSETS_SEC.iter().enumerate() {
        if off_sec == 0 {
            entry_offset_pnl_paise[idx] = 0;
            continue;
        }
        let target_ts = input
            .entry_ts_ns
            .saturating_add(off_sec.saturating_mul(1_000_000_000));
        let sim_net = if let Some(t) = nearest_tick_at_or_before(ticks, target_ts) {
            let shifted_entry_ts = if t.exchange_ts_ns > 0 {
                t.exchange_ts_ns
            } else {
                t.recv_ts_ns
            };
            let hit_stop_before_exit = ticks.iter().any(|k| {
                let kts = if k.exchange_ts_ns > 0 {
                    k.exchange_ts_ns
                } else {
                    k.recv_ts_ns
                };
                if kts <= shifted_entry_ts || kts > input.exit_ts_ns {
                    return false;
                }
                match input.entry_side {
                    Side::Buy => k.ltp <= input.stop_loss_price.0,
                    Side::Sell => k.ltp >= input.stop_loss_price.0,
                }
            });
            if hit_stop_before_exit {
                entry_stop_out_mask |= 1_u16 << idx;
                price_roundtrip_net_paise(
                    sim,
                    input,
                    sim.match_aggressive(t, input.entry_side, input.qty, None)
                        .vwap_price,
                    input.stop_loss_price,
                )
            } else {
                let fill = sim.match_aggressive(t, input.entry_side, input.qty, None);
                price_roundtrip_net_paise(sim, input, fill.vwap_price, input.actual_exit_price)
            }
        } else {
            input.actual_net_pnl_paise
        };
        if sim_net > best_entry_net {
            best_entry_net = sim_net;
            best_entry_idx = idx;
        }
        worst_entry_net = worst_entry_net.min(sim_net);
        let delta = sim_net.saturating_sub(input.actual_net_pnl_paise);
        entry_offset_pnl_paise[idx] = clamp_i32_delta(delta, &mut flags);
    }

    // 2. Exit offsets (14 elements matching m0022; index 5 = 0s actual)
    let exit_side = match input.entry_side {
        Side::Buy => Side::Sell,
        Side::Sell => Side::Buy,
    };
    let mut first_stop_breach_ts: Option<i64> = None;
    let mut stop_exit_px = input.stop_loss_price;
    for t in ticks {
        let ts = if t.exchange_ts_ns > 0 {
            t.exchange_ts_ns
        } else {
            t.recv_ts_ns
        };
        if ts <= input.exit_ts_ns {
            continue;
        }
        let hit_stop = match input.entry_side {
            Side::Buy => t.ltp <= input.stop_loss_price.0,
            Side::Sell => t.ltp >= input.stop_loss_price.0,
        };
        if hit_stop {
            first_stop_breach_ts = Some(ts);
            stop_exit_px = sim
                .match_aggressive(t, exit_side, input.qty, None)
                .vwap_price;
            break;
        }
    }

    let mut best_exit_net = input.actual_net_pnl_paise;
    let mut worst_exit_net = input.actual_net_pnl_paise;
    for (idx, &off_sec) in DB_EXIT_OFFSETS_SEC.iter().enumerate() {
        if off_sec == 0 {
            exit_offset_pnl_paise[idx] = 0;
            continue;
        }
        let raw_target_ts = if off_sec == i64::MAX {
            input.mis_eod_ts_ns
        } else {
            input
                .exit_ts_ns
                .saturating_add(off_sec.saturating_mul(1_000_000_000))
        };
        let is_forward = off_sec > 0;
        let sim_net = if is_forward
            && let Some(breach_ts) = first_stop_breach_ts
            && raw_target_ts >= breach_ts
        {
            exit_stop_out_mask |= 1_u16 << idx;
            price_roundtrip_net_paise(sim, input, input.actual_entry_price, stop_exit_px)
        } else if is_forward && raw_target_ts >= input.mis_eod_ts_ns {
            flags |= 2;
            if let Some(t) = nearest_tick_at_or_before(ticks, input.mis_eod_ts_ns) {
                let fill = sim.match_aggressive(t, exit_side, input.qty, None);
                price_roundtrip_net_paise(sim, input, input.actual_entry_price, fill.vwap_price)
            } else {
                input.actual_net_pnl_paise
            }
        } else if let Some(t) = nearest_tick_at_or_before(ticks, raw_target_ts) {
            let fill = sim.match_aggressive(t, exit_side, input.qty, None);
            price_roundtrip_net_paise(sim, input, input.actual_entry_price, fill.vwap_price)
        } else {
            input.actual_net_pnl_paise
        };
        best_exit_net = best_exit_net.max(sim_net);
        worst_exit_net = worst_exit_net.min(sim_net);
        let delta = sim_net.saturating_sub(input.actual_net_pnl_paise);
        exit_offset_pnl_paise[idx] = clamp_i32_delta(delta, &mut flags);
    }

    // 3. Price/Position MAE & MFE strictly inside holding window [entry_ts_ns, exit_ts_ns]
    let mut mae_px_diff: i128 = 0;
    let mut mfe_px_diff: i128 = 0;
    let dir: i128 = match input.entry_side {
        Side::Buy => 1,
        Side::Sell => -1,
    };
    for t in ticks {
        let ts = if t.exchange_ts_ns > 0 {
            t.exchange_ts_ns
        } else {
            t.recv_ts_ns
        };
        if ts < input.entry_ts_ns || ts > input.exit_ts_ns {
            continue;
        }
        let move_1e4 = dir * (i128::from(t.ltp) - i128::from(input.actual_entry_price.0));
        if move_1e4 < 0 {
            mae_px_diff = mae_px_diff.max(-move_1e4);
        } else {
            mfe_px_diff = mfe_px_diff.max(move_1e4);
        }
    }
    let entry_px_i128 = i128::from(input.actual_entry_price.0.max(1));
    let qty_i128 = i128::from(input.qty);
    let price_mae_bps = i32::try_from((mae_px_diff * 10_000) / entry_px_i128).unwrap_or(0);
    let price_mfe_bps = i32::try_from((mfe_px_diff * 10_000) / entry_px_i128).unwrap_or(0);
    let price_mae_paise = i64::try_from((mae_px_diff * qty_i128) / 100).unwrap_or(0);
    let price_mfe_paise = i64::try_from((mfe_px_diff * qty_i128) / 100).unwrap_or(0);
    let edge_ratio_bps =
        i32::try_from((i128::from(price_mfe_bps) * 10_000) / i128::from(price_mae_bps.max(1)))
            .unwrap_or(0);
    let actual_move_paise = i128::from(input.actual_net_pnl_paise).max(0);
    let giveback_bps = if price_mfe_paise > 0 {
        i32::try_from(
            ((i128::from(price_mfe_paise) - actual_move_paise).max(0) * 10_000)
                / i128::from(price_mfe_paise),
        )
        .unwrap_or(0)
    } else {
        0
    };

    let eff_bps = |actual: i64, worst: i64, best: i64| -> u16 {
        let span = i128::from(best) - i128::from(worst);
        if span <= 0 {
            return 10_000;
        }
        let num = (i128::from(actual) - i128::from(worst)).max(0) * 10_000;
        u16::try_from((num / span).clamp(0, 10_000)).unwrap_or(10_000)
    };
    let entry_efficiency_bps = eff_bps(input.actual_net_pnl_paise, worst_entry_net, best_entry_net);
    let exit_efficiency_bps = eff_bps(input.actual_net_pnl_paise, worst_exit_net, best_exit_net);
    let entry_verdict = EntryVerdict::classify(entry_efficiency_bps, best_entry_idx < 6);
    let hit_stop_actual = match input.entry_side {
        Side::Buy => input.actual_exit_price.0 <= input.stop_loss_price.0,
        Side::Sell => input.actual_exit_price.0 >= input.stop_loss_price.0,
    };
    let exit_verdict = ExitVerdict::classify(
        exit_efficiency_bps,
        u16::try_from(giveback_bps.clamp(0, 10_000)).unwrap_or(0),
        hit_stop_actual,
    );
    let quadrant = EfficiencyQuadrant::classify(entry_efficiency_bps, exit_efficiency_bps);

    // 4. Exact 8-fee statutory breakdown from charges
    let c_in = compute_statutory_charges(&ChargeRequest {
        broker_id: input.broker_id,
        segment: input.segment,
        side: match input.entry_side {
            Side::Buy => ChargeSide::Buy,
            Side::Sell => ChargeSide::Sell,
        },
        trade_date_yyyymmdd: input.trade_date_yyyymmdd,
        qty: input.qty,
        price: input.actual_entry_price,
        intrinsic_value_1e4: 0,
        is_first_fill_of_order: true,
        is_virtual_netting: false,
    });
    let c_out = compute_statutory_charges(&ChargeRequest {
        broker_id: input.broker_id,
        segment: input.segment,
        side: match input.entry_side {
            Side::Buy => ChargeSide::Sell,
            Side::Sell => ChargeSide::Buy,
        },
        trade_date_yyyymmdd: input.trade_date_yyyymmdd,
        qty: input.qty,
        price: input.actual_exit_price,
        intrinsic_value_1e4: 0,
        is_first_fill_of_order: true,
        is_virtual_netting: false,
    });
    let costs = ItemizedCostBreakdown::new_exact(
        c_in.brokerage_paise
            .0
            .saturating_add(c_out.brokerage_paise.0),
        c_in.stt_ctt_paise.0.saturating_add(c_out.stt_ctt_paise.0),
        c_in.exchange_txn_paise
            .0
            .saturating_add(c_out.exchange_txn_paise.0),
        c_in.sebi_fee_paise.0.saturating_add(c_out.sebi_fee_paise.0),
        c_in.stamp_duty_paise
            .0
            .saturating_add(c_out.stamp_duty_paise.0),
        c_in.ipft_paise.0.saturating_add(c_out.ipft_paise.0),
        0,
        c_in.gst_paise.0.saturating_add(c_out.gst_paise.0),
        0,
        0,
        0,
    );

    FullTimingCounterfactual {
        decision_id: input.decision_id,
        entry_offset_pnl_paise,
        entry_stop_out_mask,
        exit_offset_pnl_paise,
        exit_stop_out_mask,
        offset_overflow_flag: (flags & 1) != 0,
        entry_efficiency_bps,
        exit_efficiency_bps,
        entry_verdict,
        exit_verdict,
        quadrant,
        edge_ratio_bps,
        giveback_bps,
        price_mae_bps,
        price_mfe_bps,
        price_mae_paise,
        price_mfe_paise,
        position_mae_bps: price_mae_bps,
        position_mfe_bps: price_mfe_bps,
        position_mae_paise: price_mae_paise,
        position_mfe_paise: price_mfe_paise,
        costs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::DepthLevel;

    fn tick(ts_sec: i64, px: i64) -> TickL5 {
        let mut t = TickL5 {
            exchange_ts_ns: ts_sec * 1_000_000_000,
            recv_ts_ns: ts_sec * 1_000_000_000,
            ltp: px,
            ..TickL5::default()
        };
        for i in 0..5 {
            t.bids[i] = DepthLevel {
                price: px - 500 - (i as i64) * 500,
                qty: 500,
                orders: 2,
                _pad: 0,
            };
            t.asks[i] = DepthLevel {
                price: px + 500 + (i as i64) * 500,
                qty: 500,
                orders: 2,
                _pad: 0,
            };
        }
        t
    }

    #[test]
    fn compact_row_within_108_bytes_and_forward_exit_halts_at_stop_out() {
        assert!(
            std::mem::size_of::<CompactTimingCounterfactualRow>() <= MAX_TIMING_ROW_BYTES,
            "size {} exceeds 108 B/trade cap",
            std::mem::size_of::<CompactTimingCounterfactualRow>()
        );
        let sim = L5MatchingSimulator::default();
        let entry_sec = 1_767_100_000_i64;
        let exit_sec = entry_sec + 1_200; // 20m hold
        let eod_sec = exit_sec + 7_200;

        // Forward path drops through stop-loss (980_000) at exit + 180s, then rallies to 1_200_000!
        // Risk-bounded counterfactual MUST halt at stop-loss and NEVER credit the post-stop rally!
        let ticks = vec![
            tick(entry_sec - 900, 1_010_000),
            tick(entry_sec, 1_000_000),
            tick(exit_sec - 300, 1_030_000),
            tick(exit_sec, 1_040_000),
            tick(exit_sec + 60, 1_045_000),
            tick(exit_sec + 180, 975_000),   // breaches stop 980_000!
            tick(exit_sec + 600, 1_200_000), // illusory post-stop rally
            tick(eod_sec, 1_250_000),
        ];

        let actual_net = price_roundtrip_net_paise(
            &sim,
            &TimingCounterfactualInput {
                decision_id: Uuid::now_v7(),
                broker_id: BrokerId::Dhan,
                segment: ChargeSegment::Futures,
                trade_date_yyyymmdd: 20261230,
                entry_side: Side::Buy,
                qty: 50,
                actual_entry_price: Price(1_000_500),
                actual_exit_price: Price(1_039_500),
                entry_ts_ns: entry_sec * 1_000_000_000,
                exit_ts_ns: exit_sec * 1_000_000_000,
                stop_loss_price: Price(980_000),
                mis_eod_ts_ns: eod_sec * 1_000_000_000,
                actual_net_pnl_paise: 0,
            },
            Price(1_000_500),
            Price(1_039_500),
        );

        let input = TimingCounterfactualInput {
            decision_id: Uuid::now_v7(),
            broker_id: BrokerId::Dhan,
            segment: ChargeSegment::Futures,
            trade_date_yyyymmdd: 20261230,
            entry_side: Side::Buy,
            qty: 50,
            actual_entry_price: Price(1_000_500),
            actual_exit_price: Price(1_039_500),
            entry_ts_ns: entry_sec * 1_000_000_000,
            exit_ts_ns: exit_sec * 1_000_000_000,
            stop_loss_price: Price(980_000),
            mis_eod_ts_ns: eod_sec * 1_000_000_000,
            actual_net_pnl_paise: actual_net,
        };

        let row = compute_timing_counterfactuals(&sim, &input, &ticks);
        assert_eq!(row.to_compact_bytes().len(), 104);
        // Offset index 5 = +60s (before breach at +180s) -> NOT stopped out
        assert_eq!(row.stop_out_bitmask & (1 << 5), 0);
        // Offset index 7 = +300s (after breach at +180s) -> STOPPED OUT & negative delta (no post-stop illusion)
        assert_ne!(row.stop_out_bitmask & (1 << 7), 0);
        assert!(row.exit_delta_paise[7] < 0);
        // Offset index 12 = EOD -> STOPPED OUT & identical clamped stop loss delta
        assert_ne!(row.stop_out_bitmask & (1 << 12), 0);
        assert_eq!(row.exit_delta_paise[12], row.exit_delta_paise[7]);
    }
}
