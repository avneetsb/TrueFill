//! Crash-safe intraday policy counters, rolling `3,600 s` entry ring buffer, and cool-off FSM
//! (`tf-p2-f3-t3`, `ARCH-01` pure deterministic state with explicit `now_ns: i64`).

use serde::{Deserialize, Serialize};
use tf_core::{OrderIntent, Paise};

use crate::schema::RiskLossPolicy;

/// Fixed capacity of the stack-allocated hourly entry timestamp ring buffer (`> max_entries_per_hour = 100`).
pub const HOURLY_RING_CAPACITY: usize = 128;
/// One hour in nanoseconds (`3,600 s`).
pub const ONE_HOUR_NS: i64 = 3_600_000_000_000;

/// Derived lock state of a policy scope (`C16 §7.4`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PolicyLockState {
    /// Normal trading permitted within caps.
    Active,
    /// Temporary consecutive-loss cool-off pause active until `cooloff_until_ns`.
    CoolOffPaused {
        /// Deterministic UTC nanosecond timestamp when cool-off expires.
        until_ns: i64,
    },
    /// Locked until next C10 trading day.
    DailyLocked,
    /// Locked until next Monday trading day.
    WeeklyLocked,
    /// Locked until next calendar month or operator drawdown review.
    MonthlyLocked,
}

const fn empty_hourly_ring() -> [i64; HOURLY_RING_CAPACITY] {
    [0; HOURLY_RING_CAPACITY]
}

/// Deterministic intraday & multi-horizon policy counters mirrored to WAL and `policy_runtime_state`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyRuntimeState {
    /// Realized intraday loss in paise (positive integer = loss magnitude).
    pub realized_loss_paise: Paise,
    /// Mark-to-market unrealized intraday loss in paise (positive integer = loss magnitude).
    pub mtm_loss_paise: Paise,
    /// Rolling Mon–Fri weekly net loss magnitude in paise.
    pub weekly_loss_paise: Paise,
    /// Calendar monthly net loss magnitude in paise.
    pub monthly_loss_paise: Paise,
    /// High-watermark equity in paise for trailing drawdown calculations.
    pub peak_equity_paise: Paise,
    /// Current live equity in paise.
    pub current_equity_paise: Paise,
    /// Count of new `Opening` entries executed today.
    pub entries_today: u16,
    /// Count of total non-exit (`Opening` + `ScaleIn`) orders executed today.
    pub total_orders_today: u16,
    /// Currently open distinct positions.
    pub open_positions: u16,
    /// Consecutive closed losing trades (incremented per closed trade, NOT per partial fill).
    pub consec_losses: u8,
    /// Number of cool-off pauses triggered today.
    pub cooloff_triggers: u8,
    /// Deterministic UTC nanosecond timestamp until which cool-off blocks openings (`0` = inactive).
    pub cooloff_until_ns: i64,
    /// Explicit daily lock latch (`true` once daily loss / EOD cool-off cap tripped).
    pub locked_until_eod: bool,
    /// Last applied C09 WAL sequence id for crash reconciliation (`PRE-C16-04`).
    pub last_wal_seq_id: i64,
    /// Fixed-size ring buffer storing recent `Opening` entry timestamps (`now_ns`).
    #[serde(skip, default = "empty_hourly_ring")]
    hourly_entries_ns: [i64; HOURLY_RING_CAPACITY],
    #[serde(skip)]
    hourly_head: usize,
    #[serde(skip)]
    hourly_len: usize,
}

impl Default for PolicyRuntimeState {
    fn default() -> Self {
        Self::new(Paise(250_000_000))
    }
}

impl PolicyRuntimeState {
    /// Initialize clean runtime state with starting equity.
    #[must_use]
    pub const fn new(starting_equity: Paise) -> Self {
        Self {
            realized_loss_paise: Paise(0),
            mtm_loss_paise: Paise(0),
            weekly_loss_paise: Paise(0),
            monthly_loss_paise: Paise(0),
            peak_equity_paise: starting_equity,
            current_equity_paise: starting_equity,
            entries_today: 0,
            total_orders_today: 0,
            open_positions: 0,
            consec_losses: 0,
            cooloff_triggers: 0,
            cooloff_until_ns: 0,
            locked_until_eod: false,
            last_wal_seq_id: 0,
            hourly_entries_ns: [0; HOURLY_RING_CAPACITY],
            hourly_head: 0,
            hourly_len: 0,
        }
    }

    /// Total intraday loss (`realized + mtm`, floored at `0`).
    #[must_use]
    pub const fn daily_loss_paise(&self) -> Paise {
        let sum = self
            .realized_loss_paise
            .0
            .saturating_add(self.mtm_loss_paise.0);
        if sum > 0 { Paise(sum) } else { Paise(0) }
    }

    /// Current trailing drawdown from `peak_equity_paise` in basis points (`0..=10_000`).
    #[must_use]
    pub fn trailing_drawdown_bps(&self) -> u16 {
        if self.peak_equity_paise.0 <= 0 || self.current_equity_paise.0 >= self.peak_equity_paise.0
        {
            return 0;
        }
        let dd = self
            .peak_equity_paise
            .0
            .saturating_sub(self.current_equity_paise.0);
        let bps = (dd as i128 * 10_000) / self.peak_equity_paise.0 as i128;
        u16::try_from(bps.clamp(0, 10_000)).unwrap_or(10_000)
    }

    /// Count of `Opening` entries recorded strictly within `(now_ns - 3600s, now_ns]`.
    #[must_use]
    pub fn entries_in_last_hour(&self, now_ns: i64) -> u16 {
        let cutoff = now_ns.saturating_sub(ONE_HOUR_NS);
        let mut count: u16 = 0;
        for idx in 0..self.hourly_len {
            let slot = (self.hourly_head + idx) % HOURLY_RING_CAPACITY;
            let ts = self.hourly_entries_ns[slot];
            if ts > cutoff && ts <= now_ns {
                count = count.saturating_add(1);
            }
        }
        count
    }

    /// Record an accepted order submission and update rolling hourly / daily counters.
    pub fn record_order_submitted(
        &mut self,
        intent: OrderIntent,
        opens_new_position: bool,
        now_ns: i64,
    ) {
        match intent {
            OrderIntent::Opening => {
                self.entries_today = self.entries_today.saturating_add(1);
                self.total_orders_today = self.total_orders_today.saturating_add(1);
                if opens_new_position {
                    self.open_positions = self.open_positions.saturating_add(1);
                }
                self.push_hourly_entry(now_ns);
            }
            OrderIntent::ScaleIn => {
                self.total_orders_today = self.total_orders_today.saturating_add(1);
            }
            OrderIntent::RiskReducing | OrderIntent::EmergencyFlatten => {}
        }
    }

    fn push_hourly_entry(&mut self, now_ns: i64) {
        if self.hourly_len < HOURLY_RING_CAPACITY {
            let tail = (self.hourly_head + self.hourly_len) % HOURLY_RING_CAPACITY;
            self.hourly_entries_ns[tail] = now_ns;
            self.hourly_len += 1;
        } else {
            self.hourly_entries_ns[self.hourly_head] = now_ns;
            self.hourly_head = (self.hourly_head + 1) % HOURLY_RING_CAPACITY;
        }
    }

    /// Record a fully closed parent trade's net PnL (`EC-C16-16`: called per closed parent trade,
    /// NOT per partial fill). Updates consecutive losses, cool-off timer, EOD lock, and equity.
    pub fn record_closed_trade_pnl(
        &mut self,
        net_pnl_paise: Paise,
        risk: &RiskLossPolicy,
        now_ns: i64,
    ) {
        self.current_equity_paise =
            Paise(self.current_equity_paise.0.saturating_add(net_pnl_paise.0));
        if self.current_equity_paise.0 > self.peak_equity_paise.0 {
            self.peak_equity_paise = self.current_equity_paise;
        }

        if net_pnl_paise.0 > 0 {
            self.consec_losses = 0;
            // Winning trade offsets intraday realized loss down to 0.
            self.realized_loss_paise = Paise(
                self.realized_loss_paise
                    .0
                    .saturating_sub(net_pnl_paise.0)
                    .max(0),
            );
            return;
        }

        if net_pnl_paise.0 < 0 {
            let loss = net_pnl_paise.0.saturating_abs();
            self.realized_loss_paise = Paise(self.realized_loss_paise.0.saturating_add(loss));
            self.weekly_loss_paise = Paise(self.weekly_loss_paise.0.saturating_add(loss));
            self.monthly_loss_paise = Paise(self.monthly_loss_paise.0.saturating_add(loss));
            self.consec_losses = self.consec_losses.saturating_add(1);

            if self.consec_losses >= risk.consec_loss_cooloff_trigger {
                self.cooloff_triggers = self.cooloff_triggers.saturating_add(1);
                if self.cooloff_triggers >= risk.cooloff_eod_after_triggers {
                    self.locked_until_eod = true;
                } else {
                    let dur_ns =
                        i64::from(risk.consec_loss_cooloff_secs).saturating_mul(1_000_000_000);
                    self.cooloff_until_ns =
                        self.cooloff_until_ns.max(now_ns.saturating_add(dur_ns));
                }
                self.consec_losses = 0;
            }
        }
    }

    /// Reconcile WAL-replayed state with PostgreSQL `policy_runtime_state` using the stricter
    /// (`max`) bound per counter (`PRE-C16-04`).
    #[must_use]
    pub fn reconcile_stricter(&self, other: &Self) -> Self {
        let mut merged = self.clone();
        merged.realized_loss_paise =
            Paise(self.realized_loss_paise.0.max(other.realized_loss_paise.0));
        merged.mtm_loss_paise = Paise(self.mtm_loss_paise.0.max(other.mtm_loss_paise.0));
        merged.weekly_loss_paise = Paise(self.weekly_loss_paise.0.max(other.weekly_loss_paise.0));
        merged.monthly_loss_paise =
            Paise(self.monthly_loss_paise.0.max(other.monthly_loss_paise.0));
        merged.peak_equity_paise = Paise(self.peak_equity_paise.0.max(other.peak_equity_paise.0));
        merged.current_equity_paise = Paise(
            self.current_equity_paise
                .0
                .min(other.current_equity_paise.0),
        );
        merged.entries_today = self.entries_today.max(other.entries_today);
        merged.total_orders_today = self.total_orders_today.max(other.total_orders_today);
        merged.open_positions = self.open_positions.max(other.open_positions);
        merged.consec_losses = self.consec_losses.max(other.consec_losses);
        merged.cooloff_triggers = self.cooloff_triggers.max(other.cooloff_triggers);
        merged.cooloff_until_ns = self.cooloff_until_ns.max(other.cooloff_until_ns);
        merged.locked_until_eod = self.locked_until_eod || other.locked_until_eod;
        merged.last_wal_seq_id = self.last_wal_seq_id.max(other.last_wal_seq_id);
        merged
    }

    /// Derive the current lock state against `risk` at deterministic timestamp `now_ns`.
    #[must_use]
    pub fn lock_state(&self, risk: &RiskLossPolicy, now_ns: i64) -> PolicyLockState {
        if self.monthly_loss_paise >= risk.max_monthly_loss_paise
            || self.trailing_drawdown_bps() >= risk.max_trailing_drawdown_bps
        {
            return PolicyLockState::MonthlyLocked;
        }
        if self.weekly_loss_paise >= risk.max_weekly_loss_paise {
            return PolicyLockState::WeeklyLocked;
        }
        if self.locked_until_eod || self.daily_loss_paise() >= risk.max_daily_loss_paise {
            return PolicyLockState::DailyLocked;
        }
        if now_ns < self.cooloff_until_ns {
            return PolicyLockState::CoolOffPaused {
                until_ns: self.cooloff_until_ns,
            };
        }
        PolicyLockState::Active
    }

    /// Reset intraday counters at C10 `NewTradingDay` boundary while preserving multi-day horizons.
    pub fn on_new_trading_day(&mut self, reset_weekly: bool, reset_monthly: bool) {
        self.realized_loss_paise = Paise(0);
        self.mtm_loss_paise = Paise(0);
        self.entries_today = 0;
        self.total_orders_today = 0;
        self.consec_losses = 0;
        self.cooloff_triggers = 0;
        self.cooloff_until_ns = 0;
        self.locked_until_eod = false;
        self.hourly_head = 0;
        self.hourly_len = 0;
        if reset_weekly {
            self.weekly_loss_paise = Paise(0);
        }
        if reset_monthly {
            self.monthly_loss_paise = Paise(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::PolicySet;

    #[test]
    fn rolling_hourly_ring_buffer_and_cooloff_eod_escalation() {
        let policy = PolicySet::default_constitution();
        let mut st = PolicyRuntimeState::new(Paise(250_000_000));
        let t0 = 1_798_600_000_000_000_000_i64;

        for i in 0..5_i64 {
            st.record_order_submitted(OrderIntent::Opening, true, t0 + i * 60_000_000_000);
        }
        assert_eq!(st.entries_today, 5);
        assert_eq!(st.entries_in_last_hour(t0 + 300_000_000_000), 5);
        // After 61 minutes from t0, first entry falls outside rolling 3600s window.
        assert_eq!(st.entries_in_last_hour(t0 + ONE_HOUR_NS + 1), 4);

        // 3 consecutive losses -> first cool-off trigger (7,200 s).
        st.record_closed_trade_pnl(Paise(-100_000), &policy.global.risk, t0);
        st.record_closed_trade_pnl(Paise(-100_000), &policy.global.risk, t0 + 1);
        st.record_closed_trade_pnl(Paise(-100_000), &policy.global.risk, t0 + 2);
        assert_eq!(st.cooloff_triggers, 1);
        assert!(!st.locked_until_eod);
        assert_eq!(
            st.lock_state(&policy.global.risk, t0 + 1_000),
            PolicyLockState::CoolOffPaused {
                until_ns: t0 + 2 + 7_200_000_000_000
            }
        );

        // A profitable trade resets consec_losses; then 3 more losses hit cooloff_eod_after_triggers = 2.
        let t_after = t0 + 7_201_000_000_000;
        st.record_closed_trade_pnl(Paise(-100_000), &policy.global.risk, t_after);
        st.record_closed_trade_pnl(Paise(50_000), &policy.global.risk, t_after + 1);
        assert_eq!(st.consec_losses, 0);
        for k in 0..3_i64 {
            st.record_closed_trade_pnl(Paise(-100_000), &policy.global.risk, t_after + 10 + k);
        }
        assert!(st.locked_until_eod);
        assert_eq!(
            st.lock_state(&policy.global.risk, t_after + 100),
            PolicyLockState::DailyLocked
        );
    }
}
