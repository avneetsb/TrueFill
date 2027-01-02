//! 4-Step Disconnect Reconnect Barrier, `< 3_000 ms` Orphan-Hedge Atomic Unwind,
//! NTP Skew Gate, and RULES-Driven Indian MIS & Physical-Settlement Cutoffs (`tf-p2-f12-t6`,
//! `ARCH-01` pure deterministic).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentKey};
use tf_rules::calendar::{MarketCalendar, hms, utc_ns_to_ist_date_sec};

/// Hard deadline (`3_000 ms`) to unwind or re-hedge an orphan leg after reconnect.
pub const ORPHAN_HEDGE_UNWIND_DEADLINE_NS: i64 = 3_000_000_000;
/// NTP clock skew warning threshold (`250 ms` -> Alerting `P2`).
pub const NTP_SKEW_WARN_MS: i64 = 250;
/// NTP clock skew hard entry-block threshold (`1_000 ms` -> `HALT_NEW_ENTRIES` + Alerting `P1`).
pub const NTP_SKEW_BLOCK_MS: i64 = 1_000;
/// NSE/NFO hard broker-safety MIS cutoff (`15:10 IST`).
pub const NSE_MIS_CUTOFF_IST_SEC: u32 = hms(15, 10, 0);
/// MCX US-DST (EDT) hard MIS cutoff (`23:15 IST`, 15 min before `23:30` close).
pub const MCX_EDT_MIS_CUTOFF_IST_SEC: u32 = hms(23, 15, 0);
/// MCX US-STD (EST) hard MIS cutoff (`23:40 IST`, 15 min before `23:55` close).
pub const MCX_EST_MIS_CUTOFF_IST_SEC: u32 = hms(23, 40, 0);

/// Strict 4-step Disconnect Reconnect Barrier progression.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReconnectBarrierStage {
    /// Step 0: Disconnected or reconnect just started; all new entries blocked.
    Disconnected,
    /// Step 1 complete: live broker working/terminal orders fetched.
    OrdersFetched,
    /// Step 2 complete: live broker trades, positions & `oms_disaster_sl_links` synced.
    PositionsAndSlSynced,
    /// Step 3 complete: every `AMBIGUOUS` order resolved & zero unhedged orphan legs remain.
    AmbiguousAndOrphansResolved,
    /// Step 4 complete: fresh `EXEC_HOT` tick confirmed AND `|ntp_skew_ms| < 1_000 ms` -> OPEN.
    BarrierOpen,
}

/// Detected orphan hedge leg needing atomic unwind or re-hedge within `3_000 ms`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrphanLeg {
    /// Owning broker.
    pub broker_id: BrokerId,
    /// Orphaned instrument key.
    pub instrument_key: InstrumentKey,
    /// Unhedged quantity (`> 0`).
    pub unhedged_qty: u32,
    /// Timestamp (UTC ns) when the orphan condition was first detected.
    pub detected_ts_ns: i64,
}

/// Action returned when checking orphan-hedge status during Step 3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrphanHedgeDecision {
    /// All multi-leg baskets are balanced.
    Balanced,
    /// Unwind/re-hedge still within `< 3_000 ms` budget.
    UnwindInProgress {
        /// Remaining nanoseconds before `P0` escalation.
        remaining_budget_ns: i64,
    },
    /// Exceeded `3_000 ms` orphan-hedge deadline -> emit Alerting `P0` & trigger emergency MPP flatten!
    EscalateEmergencyFlattenP0 {
        /// Orphan leg instrument key.
        instrument_key: InstrumentKey,
        /// Unhedged qty requiring immediate MPP unwind.
        unhedged_qty: u32,
    },
}

/// Reconnect barrier state machine blocking new entries until all 4 steps pass cleanly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReconnectBarrier {
    /// Owning broker.
    pub broker_id: BrokerId,
    /// Current stage (`BarrierOpen` is the ONLY stage permitting new entries).
    pub stage: ReconnectBarrierStage,
    /// Remaining unresolved `AMBIGUOUS` order count.
    pub ambiguous_orders_remaining: u32,
    /// Active orphan hedge legs awaiting atomic unwind/re-hedge.
    pub orphan_legs: Vec<OrphanLeg>,
    /// Latest confirmed `EXEC_HOT` tick timestamp (UTC ns).
    pub last_exec_hot_tick_ns: i64,
    /// Latest observed NTP clock skew in milliseconds (`abs` checked against `1_000 ms`).
    pub ntp_skew_ms: i64,
}

impl ReconnectBarrier {
    /// Enter `Disconnected` state upon broker WS/REST drop (blocks all new entries immediately).
    #[must_use]
    pub fn on_disconnect(broker_id: BrokerId) -> Self {
        Self {
            broker_id,
            stage: ReconnectBarrierStage::Disconnected,
            ambiguous_orders_remaining: 0,
            orphan_legs: Vec::new(),
            last_exec_hot_tick_ns: 0,
            ntp_skew_ms: 0,
        }
    }

    /// Returns `true` ONLY when all 4 reconnect steps completed and NTP skew `< 1_000 ms`.
    #[must_use]
    pub const fn allows_new_entries(&self) -> bool {
        matches!(self.stage, ReconnectBarrierStage::BarrierOpen)
            && self.ntp_skew_ms.abs() < NTP_SKEW_BLOCK_MS
    }

    /// Step 1: record completion of live broker order-book fetch.
    pub fn complete_step1_orders_fetched(&mut self, ambiguous_count: u32) {
        self.ambiguous_orders_remaining = ambiguous_count;
        self.stage = ReconnectBarrierStage::OrdersFetched;
    }

    /// Step 2: record completion of live trades/positions and `oms_disaster_sl_links` sync.
    pub fn complete_step2_positions_and_sl_synced(&mut self, orphans: Vec<OrphanLeg>) {
        if self.stage < ReconnectBarrierStage::OrdersFetched {
            return;
        }
        self.orphan_legs = orphans;
        self.stage = ReconnectBarrierStage::PositionsAndSlSynced;
    }

    /// Step 3: resolve remaining `AMBIGUOUS` orders and check `< 3_000 ms` orphan-hedge unwind SLA.
    pub fn evaluate_step3_orphans_and_ambiguous(
        &mut self,
        ambiguous_remaining: u32,
        orphans_remaining: Vec<OrphanLeg>,
        now_ns: i64,
    ) -> OrphanHedgeDecision {
        self.ambiguous_orders_remaining = ambiguous_remaining;
        self.orphan_legs = orphans_remaining;

        if let Some(orphan) = self.orphan_legs.first().copied() {
            let elapsed = now_ns.saturating_sub(orphan.detected_ts_ns);
            if elapsed >= ORPHAN_HEDGE_UNWIND_DEADLINE_NS {
                return OrphanHedgeDecision::EscalateEmergencyFlattenP0 {
                    instrument_key: orphan.instrument_key,
                    unhedged_qty: orphan.unhedged_qty,
                };
            }
            return OrphanHedgeDecision::UnwindInProgress {
                remaining_budget_ns: ORPHAN_HEDGE_UNWIND_DEADLINE_NS - elapsed,
            };
        }

        if self.stage >= ReconnectBarrierStage::PositionsAndSlSynced
            && self.ambiguous_orders_remaining == 0
        {
            self.stage = ReconnectBarrierStage::AmbiguousAndOrphansResolved;
        }
        OrphanHedgeDecision::Balanced
    }

    /// Step 4: verify fresh `EXEC_HOT` tick (`age <= max_tick_age_ns`) AND `|ntp_skew_ms| < 1_000 ms`
    /// before releasing [`ReconnectBarrierStage::BarrierOpen`].
    pub fn try_complete_step4_open_barrier(
        &mut self,
        exec_hot_tick_ns: i64,
        now_ns: i64,
        max_tick_age_ns: i64,
        ntp_skew_ms: i64,
    ) -> bool {
        self.last_exec_hot_tick_ns = exec_hot_tick_ns;
        self.ntp_skew_ms = ntp_skew_ms;
        if self.stage < ReconnectBarrierStage::AmbiguousAndOrphansResolved {
            return false;
        }
        let tick_fresh = exec_hot_tick_ns > 0
            && now_ns.saturating_sub(exec_hot_tick_ns) <= max_tick_age_ns
            && now_ns >= exec_hot_tick_ns;
        let clock_ok = ntp_skew_ms.abs() < NTP_SKEW_BLOCK_MS;
        if tick_fresh && clock_ok {
            self.stage = ReconnectBarrierStage::BarrierOpen;
            true
        } else {
            false
        }
    }
}

/// Reason a market rules-driven Indian intraday MIS or physical-settlement expiry cutoff blocks entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IndianCutoffBlock {
    /// Past `15:10 IST` NSE/NFO MIS hard cutoff.
    NseNfoMisCutoff,
    /// Past US-DST-aware MCX MIS hard cutoff (`23:15 IST` EDT / `23:40 IST` EST).
    McxMisCutoff,
    /// Physical-settlement stock option within final `T-2` expiry days (disallow new openings).
    PhysicalSettlementStockOptionExpiry,
}

/// Return the US-DST-aware MCX MIS hard cutoff (`23:15 IST` EDT vs `23:40 IST` EST).
#[must_use]
pub fn mcx_mis_cutoff_ist_sec(date: NaiveDate) -> u32 {
    if MarketCalendar::mcx_evening_close_ist_sec(date) == hms(23, 30, 0) {
        MCX_EDT_MIS_CUTOFF_IST_SEC
    } else {
        MCX_EST_MIS_CUTOFF_IST_SEC
    }
}

/// Evaluate market rules-driven MIS square-off & physical-settlement stock-option expiry cutoff guards.
pub fn check_indian_mis_and_expiry_cutoffs(
    broker_id: BrokerId,
    utc_ts_ns: i64,
    is_physical_stock_option: bool,
    days_to_expiry: u16,
) -> Result<(), IndianCutoffBlock> {
    if is_physical_stock_option && days_to_expiry <= 2 {
        return Err(IndianCutoffBlock::PhysicalSettlementStockOptionExpiry);
    }
    let (date, ist_sec) = utc_ns_to_ist_date_sec(utc_ts_ns);
    match broker_id {
        BrokerId::Dhan | BrokerId::Zerodha | BrokerId::Sim => {
            if ist_sec >= NSE_MIS_CUTOFF_IST_SEC {
                return Err(IndianCutoffBlock::NseNfoMisCutoff);
            }
        }
        BrokerId::Fyers => {
            if ist_sec >= mcx_mis_cutoff_ist_sec(date) {
                return Err(IndianCutoffBlock::McxMisCutoff);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_rules::calendar::ist_date_sec_to_utc_ns;

    #[test]
    fn enforces_four_step_barrier_orphan_3s_unwind_ntp_gate_and_dst_cutoffs() {
        let mut barrier = ReconnectBarrier::on_disconnect(BrokerId::Dhan);
        assert!(!barrier.allows_new_entries());

        // Cannot skip directly to Step 4.
        assert!(!barrier.try_complete_step4_open_barrier(10_000, 10_100, 500, 10));

        // Step 1 -> Step 2 with 1 orphan hedge leg detected at t=1_000_000_000.
        barrier.complete_step1_orders_fetched(1);
        let orphan = OrphanLeg {
            broker_id: BrokerId::Dhan,
            instrument_key: InstrumentKey(99),
            unhedged_qty: 75,
            detected_ts_ns: 1_000_000_000,
        };
        barrier.complete_step2_positions_and_sl_synced(vec![orphan]);

        // At +2.0s: unwind still in progress (barrier stays closed).
        assert_eq!(
            barrier.evaluate_step3_orphans_and_ambiguous(0, vec![orphan], 3_000_000_000),
            OrphanHedgeDecision::UnwindInProgress {
                remaining_budget_ns: 1_000_000_000,
            }
        );

        // At +3.1s: breaches 3_000 ms SLA -> EscalateEmergencyFlattenP0!
        assert_eq!(
            barrier.evaluate_step3_orphans_and_ambiguous(0, vec![orphan], 4_100_000_000),
            OrphanHedgeDecision::EscalateEmergencyFlattenP0 {
                instrument_key: InstrumentKey(99),
                unhedged_qty: 75,
            }
        );

        // Once orphan resolved & ambiguous==0 -> Step 3 completes.
        assert_eq!(
            barrier.evaluate_step3_orphans_and_ambiguous(0, Vec::new(), 4_200_000_000),
            OrphanHedgeDecision::Balanced
        );
        assert_eq!(
            barrier.stage,
            ReconnectBarrierStage::AmbiguousAndOrphansResolved
        );

        // Step 4 refuses to open when NTP skew >= 1_000 ms!
        assert!(!barrier.try_complete_step4_open_barrier(
            4_250_000_000,
            4_260_000_000,
            500_000_000,
            1_050,
        ));
        assert!(!barrier.allows_new_entries());

        // Fresh EXEC_HOT tick + NTP skew 45 ms opens barrier cleanly!
        assert!(barrier.try_complete_step4_open_barrier(
            4_250_000_000,
            4_260_000_000,
            500_000_000,
            45,
        ));
        assert!(barrier.allows_new_entries());

        // Cutoffs: NSE 15:10 IST, MCX Summer EDT 23:15 vs Winter EST 23:40, Physical stock option T-2.
        let summer = NaiveDate::from_ymd_opt(2026, 7, 15).expect("summer");
        let winter = NaiveDate::from_ymd_opt(2026, 1, 15).expect("winter");
        assert_eq!(
            check_indian_mis_and_expiry_cutoffs(
                BrokerId::Dhan,
                ist_date_sec_to_utc_ns(summer, hms(15, 10, 0)),
                false,
                10,
            ),
            Err(IndianCutoffBlock::NseNfoMisCutoff)
        );
        assert_eq!(
            check_indian_mis_and_expiry_cutoffs(
                BrokerId::Fyers,
                ist_date_sec_to_utc_ns(summer, hms(23, 15, 0)),
                false,
                10,
            ),
            Err(IndianCutoffBlock::McxMisCutoff)
        );
        // In winter (EST), 23:20 IST is STILL open on MCX, while 23:40 IST trips cutoff!
        assert!(
            check_indian_mis_and_expiry_cutoffs(
                BrokerId::Fyers,
                ist_date_sec_to_utc_ns(winter, hms(23, 20, 0)),
                false,
                10,
            )
            .is_ok()
        );
        assert_eq!(
            check_indian_mis_and_expiry_cutoffs(
                BrokerId::Fyers,
                ist_date_sec_to_utc_ns(winter, hms(23, 40, 0)),
                false,
                10,
            ),
            Err(IndianCutoffBlock::McxMisCutoff)
        );
        assert_eq!(
            check_indian_mis_and_expiry_cutoffs(
                BrokerId::Dhan,
                ist_date_sec_to_utc_ns(summer, hms(10, 0, 0)),
                true,
                2,
            ),
            Err(IndianCutoffBlock::PhysicalSettlementStockOptionExpiry)
        );
    }
}
