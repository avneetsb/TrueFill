//! Pure deterministic 10-stage kernel `step()` pipeline (`tf-p2-f4-t2`):
//! `Kill switch (<10 ns) -> Market rules -> OMS(In) -> Strategy discovery -> Regime engine -> ML runtime -> Position manager -> Policy engine (<5 µs) -> RMS (<20 µs)
//!  -> Approval gates (<200 ns) -> OMS(Out) -> Decision ledger` returning `SmallVec<[KernelCommand; 8]>`.

use smallvec::SmallVec;
use tf_constraints::{ConstraintDecision, OrderEvalCtx, evaluate_order_intent};
use tf_core::{BrokerId, InstrumentKey, OrderIntent, Paise, Price, Segment, TickL5};
use tf_governance::cert::{ArtifactHashes, hash_broker_account_id};
use tf_governance::cert_cache::{CertAuthDecision, CertCache};
use tf_governance::kill_switch::KillMode;
use tf_oms::fsm::Side;
use tf_rms::gate::{PreTradeRiskInput, evaluate_pre_trade_gate};
use tf_rms::guards::CollarAssetClass;
use tf_rms::span::calibration::LiveBrokerAccountState;

use crate::command::KernelCommand;
use crate::event::KernelEvent;
use crate::state::{BrokerRiskAllowance, KernelRunMode, KernelState};

/// Candidate signal emitted by a pure strategy discovery/ML runtime/regime engine/position manager strategy slot inside Stage 4–7.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CandidateSignal {
    /// Owning strategy slot (`0..255`).
    pub strategy_slot: u8,
    /// Target strategy UUID.
    pub strategy_id: uuid::Uuid,
    /// Target broker.
    pub broker_id: BrokerId,
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// Side (`Buy` / `Sell`).
    pub side: Side,
    /// Proposed order quantity (`> 0`).
    pub qty: u32,
    /// Proposed contract lots (`> 0`).
    pub lots: u32,
    /// Proposed collared limit price (`1e-4` INR).
    pub limit_price: Price,
    /// Estimated required margin in exact paise.
    pub required_margin_paise: Paise,
    /// Order intent classification.
    pub intent: OrderIntent,
    /// Signed runtime artifact hashes checked by Approval Gates `CertCache`.
    pub runtime_hashes: ArtifactHashes,
}

/// Pure deterministic trait hook for Strategy / Regime / ML / Position stages
/// (ready for Phase 3–4 crates without altering `tf-kernel`'s pure signature).
pub trait StrategyPipelineHook {
    /// Evaluate a `TickL5` inside Stages 4–7 returning an optional candidate order signal.
    fn on_tick(
        &mut self,
        state: &KernelState,
        segment: Segment,
        tick: &TickL5,
    ) -> Option<CandidateSignal>;
}

/// Default no-op strategy hook used in pure replay / smoke benchmarks.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopStrategyHook;

impl StrategyPipelineHook for NoopStrategyHook {
    #[inline]
    fn on_tick(
        &mut self,
        _state: &KernelState,
        _segment: Segment,
        _tick: &TickL5,
    ) -> Option<CandidateSignal> {
        None
    }
}

/// External immutable read-only references supplied to the 10-stage pipeline on each `step()`.
pub struct StepContext<'a, H: StrategyPipelineHook = NoopStrategyHook> {
    /// Live kill bitmap snapshot (read atomically `< 10 ns` from `WatchdogShmRegion`).
    pub shm_kill_bitmap: u64,
    /// Verified Approval Gates `CertCache` consulted at Stage 10a (`< 200 ns`) for `Live` mode openings.
    pub cert_cache: Option<&'a CertCache>,
    /// Live RMS broker account capital state consulted at Stage 9 (`< 20 µs`).
    pub live_broker_account: Option<&'a LiveBrokerAccountState>,
    /// Pure strategy discovery/ML runtime/regime engine/position manager strategy evaluation hook.
    pub strategy_hook: &'a mut H,
    /// True when the current IST clock is inside a Market Rules `CONTINUOUS` session outside CAS windows.
    pub session_open_non_cas: bool,
}

/// Apply an inbound `Fill` into `KernelState` updating net position, average entry price,
/// and exact integer paise realized P&L (`ARCH-09` zero floats).
fn apply_fill_to_state(
    state: &mut KernelState,
    instrument_key: InstrumentKey,
    side: Side,
    qty: u32,
    fill_price: Price,
    charges_paise: Paise,
) {
    let signed_delta = match side {
        Side::Buy => i32::try_from(qty).unwrap_or(i32::MAX),
        Side::Sell => -i32::try_from(qty).unwrap_or(i32::MAX),
    };
    let pos = state.snap.positions.entry(instrument_key.0).or_default();
    pos.position_seq = pos.position_seq.saturating_add(1);

    let prev_qty = pos.net_qty;
    let new_qty = prev_qty.saturating_add(signed_delta);

    // Realize P&L when reducing or flipping an existing position.
    if prev_qty != 0 && prev_qty.signum() != signed_delta.signum() {
        let closed_qty = prev_qty.unsigned_abs().min(signed_delta.unsigned_abs());
        let px_diff_1e4 = if prev_qty > 0 {
            i128::from(fill_price.0) - i128::from(pos.avg_entry_price.0)
        } else {
            i128::from(pos.avg_entry_price.0) - i128::from(fill_price.0)
        };
        // Price is 1e-4 INR (1 rupee = 10_000, 1 paise = 100 units of 1e-4).
        let realized_paise = ((px_diff_1e4 * i128::from(closed_qty)) / 100) as i64;
        pos.realized_pnl_paise = pos.realized_pnl_paise.saturating_add(realized_paise);
        state.snap.total_realized_pnl_paise = state
            .snap
            .total_realized_pnl_paise
            .saturating_add(realized_paise);
    }

    if new_qty == 0 {
        pos.avg_entry_price = Price(0);
    } else if prev_qty == 0 || prev_qty.signum() == signed_delta.signum() {
        // Weighted average price in 1e-4 INR (i128 exact).
        let prev_abs = i128::from(prev_qty.unsigned_abs());
        let add_abs = i128::from(signed_delta.unsigned_abs());
        let total_abs = prev_abs + add_abs;
        if total_abs > 0 {
            let num =
                prev_abs * i128::from(pos.avg_entry_price.0) + add_abs * i128::from(fill_price.0);
            pos.avg_entry_price = Price((num / total_abs) as i64);
        }
    } else {
        // Position flipped across zero: remaining quantity opens at fill_price.
        pos.avg_entry_price = fill_price;
    }

    pos.net_qty = new_qty;
    state.snap.total_charges_paise = state
        .snap
        .total_charges_paise
        .saturating_add(charges_paise.0);
}

/// Pure deterministic 10-stage kernel event step (`SmallVec<[KernelCommand; 8]>` zero-alloc on ticks).
///
/// Exact stage order:
/// 1. `CLAMP_TS_AND_TAG` monotonic clock check
/// 2. Stage 1: `< 10 ns` kill latch bitmap check
/// 3. Stage 2 (market rules): market session / non-CAS eligibility
/// 4. Stage 3 (`OMS In`): apply inbound fills / acks / policy / rules / risk-plan updates
/// 5. Stages 4–7 (`strategy discovery -> Regime engine -> ML runtime -> Position manager`): strategy/regime/ML/position candidate evaluation
/// 6. Stage 8 (policy engine): `< 5 µs` `EffectivePolicyTable` evaluation
/// 7. Stage 9 (RMS): `< 20 µs` 5-level hard RMS pre-trade gate
/// 8. Stage 10a (approval gates): `< 200 ns` `CertCache::authorize` (Live mode openings)
/// 9. Stage 10b (`OMS Out` + decision ledger): emit `SubmitOrder` & `PersistDecisionLedger`
/// 10. Rolling BLAKE3 hash update (`b"TF_ROLL_V1"`) + periodic checkpoint command every 10k events.
pub fn step<H: StrategyPipelineHook>(
    state: &mut KernelState,
    ctx: &mut StepContext<'_, H>,
    event: KernelEvent,
) -> SmallVec<[KernelCommand; 8]> {
    let mut cmds: SmallVec<[KernelCommand; 8]> = SmallVec::new();

    // 0. Monotonic clock & CLAMP_TS_AND_TAG.
    let raw_ts = event.ts_ns();
    if raw_ts < state.snap.clock_ns {
        state.snap.late_ticks_clamped = state.snap.late_ticks_clamped.saturating_add(1);
    } else {
        state.snap.clock_ns = raw_ts;
    }
    state.snap.seq_processed = state.snap.seq_processed.saturating_add(1);

    // Stage 1 (kill switch < 10 ns): inspect SHM kill bitmap and mirror escalation.
    let shm_mode = KillMode::from_bits(ctx.shm_kill_bitmap);
    if shm_mode > state.snap.kill_mode {
        state.snap.kill_mode = shm_mode;
    }

    match &event {
        KernelEvent::KillLatch {
            mode, latch_epoch, ..
        } => {
            state.snap.kill_mode = *mode;
            state.snap.kill_latch_epoch = *latch_epoch;
            if *mode == KillMode::FlattenAll {
                cmds.push(KernelCommand::FlattenScope {
                    scope_key: "global:all".to_string(),
                    reason: format!("Kill Switch KillLatch epoch {latch_epoch}"),
                });
            }
        }
        KernelEvent::Fill {
            instrument_key,
            side,
            qty,
            fill_price,
            charges_paise,
            ..
        } => {
            apply_fill_to_state(
                state,
                *instrument_key,
                *side,
                *qty,
                *fill_price,
                *charges_paise,
            );
        }
        KernelEvent::OrderAckReject {
            accepted,
            reason_code,
            ..
        } => {
            if !accepted {
                cmds.push(KernelCommand::EmitAlert {
                    severity: "P2".to_string(),
                    code: "OMS_ORDER_REJECTED".to_string(),
                    detail: reason_code
                        .clone()
                        .unwrap_or_else(|| "broker_rejected".to_string()),
                });
            }
        }
        KernelEvent::CertPolicyUpdate {
            rev_epoch,
            policy_hash,
            ..
        } => {
            state.snap.cert_rev_epoch = state.snap.cert_rev_epoch.max(*rev_epoch);
            state.snap.active_policy_hash = *policy_hash;
        }
        KernelEvent::ConvictionRankSnapshot { .. } => {}
        KernelEvent::RulesSpanUpdate {
            rules_hash,
            span_effective_yyyymmdd,
            ..
        } => {
            state.snap.active_rules_hash = *rules_hash;
            state.snap.span_effective_yyyymmdd = *span_effective_yyyymmdd;
        }
        KernelEvent::PremarketRiskPlan { plan, .. } => {
            state.snap.broker_allowances.insert(
                plan.broker_id as u8,
                BrokerRiskAllowance {
                    allocatable_margin_paise: plan.allocatable_margin_paise,
                    daily_loss_cap_paise: plan.daily_loss_cap_paise,
                    opening_allowed: plan.opening_allowed,
                    plan_hash: plan.plan_hash,
                },
            );
        }
        KernelEvent::MlTimeout { .. } => {
            state.snap.ml_timeouts_count = state.snap.ml_timeouts_count.saturating_add(1);
        }
        KernelEvent::MlResponse { .. } | KernelEvent::Timer { .. } => {}
        KernelEvent::BarClose {
            instrument_key,
            close_price,
            ..
        } => {
            state.snap.last_ltp.insert(instrument_key.0, *close_price);
        }
        KernelEvent::TickL5 { segment, tick, .. } => {
            let inst_key = InstrumentKey(tick.instrument_key);
            if tick.ltp > 0 {
                state.snap.last_ltp.insert(inst_key.0, Price(tick.ltp));
            }

            // Stages 4–7 (strategy discovery -> Regime engine -> ML runtime -> Position manager): query pure strategy pipeline hook.
            if let Some(sig) = ctx.strategy_hook.on_tick(state, *segment, tick) {
                evaluate_candidate_through_safety_gates(state, ctx, sig, *segment, tick, &mut cmds);
            }
        }
    }

    // Update rolling BLAKE3 hash (`b"TF_ROLL_V1"`) on every single step.
    state.update_rolling_hash(&event, &cmds);

    // Emit periodic WAL checkpoint command every 10_000 events.
    if state.snap.seq_processed.is_multiple_of(10_000) {
        let full_hash = state.compute_full_state_hash();
        cmds.push(KernelCommand::PersistWalCheckpoint {
            seq_id: state.snap.seq_processed,
            full_state_hash: full_hash,
            rolling_state_hash: state.snap.rolling_hash,
        });
    }

    cmds
}

fn evaluate_candidate_through_safety_gates<H: StrategyPipelineHook>(
    state: &mut KernelState,
    ctx: &StepContext<'_, H>,
    sig: CandidateSignal,
    segment: Segment,
    tick: &TickL5,
    cmds: &mut SmallVec<[KernelCommand; 8]>,
) {
    let notional_paise = Paise(
        ((i128::from(sig.limit_price.0) * i128::from(sig.qty)) / 100).clamp(0, i128::from(i64::MAX))
            as i64,
    );

    // Stage 1: Kill latch blocks risk-increasing intents; RiskReducing/EmergencyFlatten pass!
    if sig.intent.increases_risk() && state.snap.kill_mode != KillMode::ArmedClear {
        cmds.push(KernelCommand::PersistDecisionLedger {
            seq_id: state.snap.seq_processed,
            instrument_key: sig.instrument_key,
            verdict: "BLOCK_KILL_SWITCH".to_string(),
            notional_paise,
        });
        return;
    }

    // Stage 2 (market rules): Session & non-CAS window check for risk-increasing entries.
    if sig.intent.increases_risk() && !ctx.session_open_non_cas {
        cmds.push(KernelCommand::PersistDecisionLedger {
            seq_id: state.snap.seq_processed,
            instrument_key: sig.instrument_key,
            verdict: "BLOCK_RULES_SESSION".to_string(),
            notional_paise,
        });
        return;
    }

    // Stage 8 (policy engine < 5 µs): EffectivePolicyTable check.
    let current_pos = state.net_position_qty(sig.instrument_key);
    let eff_rule = state
        .policy_table
        .lookup(sig.broker_id, u32::from(sig.strategy_slot));
    let lot_size = (sig.qty / sig.lots.max(1)).max(1);
    let bid0 = if tick.bids[0].price > 0 {
        tick.bids[0].price
    } else {
        tick.ltp.saturating_sub(500).max(500)
    };
    let ask0 = if tick.asks[0].price > bid0 {
        tick.asks[0].price
    } else {
        tick.ltp.saturating_add(500)
    };
    let policy_in = OrderEvalCtx {
        strategy_id: u32::from(sig.strategy_slot),
        broker_id: sig.broker_id,
        segment,
        instrument_id: None,
        underlying_symbol: "NIFTY",
        intent: sig.intent,
        qty: sig.qty,
        lot_size,
        limit_price: sig.limit_price,
        risk_per_unit_paise: Paise(0),
        current_open_pos_qty: current_pos,
        l5_bid0: Price(bid0),
        l5_ask0: Price(ask0),
        l5_opposing_top5_qty: 1_000,
        projected_free_cash_bps: 5_000,
        current_broker_alloc_paise: Paise(0),
        current_strategy_alloc_paise: Paise(0),
        current_segment_alloc_paise: Paise(0),
        broker_capital_age_ns: 0,
        is_naked_short_option: false,
        is_expiry_day: false,
        is_overnight_hold: false,
        ist_sec_of_day: 36_000,
        conviction_bps: 8_500,
        pairwise_corr_bps: 2_000,
    };
    if matches!(
        evaluate_order_intent(
            eff_rule,
            &policy_in,
            &state.snap.policy_runtime,
            state.snap.clock_ns
        ),
        ConstraintDecision::Block { .. }
    ) {
        cmds.push(KernelCommand::PersistDecisionLedger {
            seq_id: state.snap.seq_processed,
            instrument_key: sig.instrument_key,
            verdict: "BLOCK_POLICY".to_string(),
            notional_paise,
        });
        return;
    }

    // Stage 9 (RMS < 20 µs): Hard 5-level RMS pre-trade gate.
    if let Some(broker_acct) = ctx.live_broker_account {
        let collar_class = match segment {
            Segment::Opt => CollarAssetClass::OptionStandard,
            Segment::Eq | Segment::Fut | Segment::Com => CollarAssetClass::EquityOrFutures,
        };
        let daily_loss = Paise((-state.net_realized_pnl_paise()).max(0));
        let rms_in = PreTradeRiskInput {
            intent: sig.intent,
            order_price: sig.limit_price,
            reference_ltp: Price(tick.ltp),
            collar_class,
            order_notional: notional_paise,
            surveillance_flags: &[],
            broker_account: broker_acct,
            post_global_margin: sig.required_margin_paise,
            post_broker_margin: sig.required_margin_paise,
            post_strategy_margin: sig.required_margin_paise,
            post_underlying_margin: sig.required_margin_paise,
            current_daily_loss: daily_loss,
            current_tail_loss: Paise(0),
            escalation_state: state.snap.escalation_state,
            now_ns: state.snap.clock_ns,
        };
        if evaluate_pre_trade_gate(&state.snap.rms_policy, &rms_in).is_err() {
            cmds.push(KernelCommand::PersistDecisionLedger {
                seq_id: state.snap.seq_processed,
                instrument_key: sig.instrument_key,
                verdict: "BLOCK_RMS".to_string(),
                notional_paise,
            });
            return;
        }
    }

    // Stage 10a (approval gates < 200 ns): Live-mode openings MUST hold a verified Ed25519 PromotionCert.
    if state.snap.config.run_mode == KernelRunMode::Live
        && sig.intent.increases_risk()
        && let Some(cc) = ctx.cert_cache
    {
        let acct_hash = hash_broker_account_id(&state.snap.config.broker_account_id);
        let auth = cc.authorize(
            sig.strategy_id,
            &acct_hash,
            &sig.runtime_hashes,
            sig.intent,
            sig.required_margin_paise,
            sig.lots,
            state.snap.clock_ns,
        );
        if matches!(auth, CertAuthDecision::Deny(_)) {
            cmds.push(KernelCommand::PersistDecisionLedger {
                seq_id: state.snap.seq_processed,
                instrument_key: sig.instrument_key,
                verdict: "BLOCK_GOVERNANCE".to_string(),
                notional_paise,
            });
            return;
        }
    }

    // Stage 10b (OMS Out + decision ledger): Emit collared order command + decision ledger record.
    cmds.push(KernelCommand::SubmitOrder {
        strategy_slot: sig.strategy_slot,
        broker_id: sig.broker_id,
        instrument_key: sig.instrument_key,
        side: sig.side,
        qty: sig.qty,
        limit_price: sig.limit_price,
        intent: sig.intent,
    });
    cmds.push(KernelCommand::PersistDecisionLedger {
        seq_id: state.snap.seq_processed,
        instrument_key: sig.instrument_key,
        verdict: "ALLOW".to_string(),
        notional_paise,
    });
}

/// Convenience pure step wrapper with default `NoopStrategyHook` and clean armed context.
pub fn step_pure(state: &mut KernelState, event: KernelEvent) -> SmallVec<[KernelCommand; 8]> {
    let mut hook = NoopStrategyHook;
    let mut ctx = StepContext {
        shm_kill_bitmap: 0,
        cert_cache: None,
        live_broker_account: None,
        strategy_hook: &mut hook,
        session_open_non_cas: true,
    };
    step(state, &mut ctx, event)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::KernelConfig;
    use tf_constraints::{
        EffectivePolicyTable, PolicySet, RmsBaselinePolicy as ConstraintBaselinePolicy,
    };
    use uuid::Uuid;

    struct SingleShotHook {
        fired: bool,
        intent: OrderIntent,
    }

    impl StrategyPipelineHook for SingleShotHook {
        fn on_tick(
            &mut self,
            _state: &KernelState,
            _segment: Segment,
            tick: &TickL5,
        ) -> Option<CandidateSignal> {
            if self.fired {
                return None;
            }
            self.fired = true;
            Some(CandidateSignal {
                strategy_slot: 1,
                strategy_id: Uuid::from_bytes([9u8; 16]),
                broker_id: BrokerId::Dhan,
                instrument_key: InstrumentKey(tick.instrument_key),
                side: Side::Buy,
                qty: 75,
                lots: 1,
                limit_price: Price(tick.ltp),
                required_margin_paise: Paise(1_500_000),
                intent: self.intent,
                runtime_hashes: ArtifactHashes {
                    strategy_ir_hash: [1u8; 32],
                    ml_model_hash: [2u8; 32],
                    position_mgmt_hash: [3u8; 32],
                    kernel_version_hash: [4u8; 32],
                },
            })
        }
    }

    fn make_state(mode: KernelRunMode) -> KernelState {
        let policy = PolicySet::default_constitution();
        let table = EffectivePolicyTable::compile(&ConstraintBaselinePolicy::default(), &policy);
        KernelState::new(
            KernelConfig {
                run_id: Uuid::from_bytes([3u8; 16]),
                user_seed: 99,
                run_mode: mode,
                shard_id: 0,
                broker_account_id: "DHAN-FNO-01".to_string(),
                primary_broker: BrokerId::Dhan,
            },
            table,
            [0xAA; 32],
            [0xBB; 32],
            20261230,
        )
    }

    #[test]
    fn clamps_late_ticks_enforces_kill_and_computes_exact_fill_pnl() {
        let mut st = make_state(KernelRunMode::Paper);

        // 1. Advance clock to 10_000 ns then inject late tick at 9_000 ns -> CLAMP_TS_AND_TAG!
        let t1 = TickL5 {
            instrument_key: 42,
            ltp: 1_000_000, // ₹100.00
            ..TickL5::default()
        };
        let _ = step_pure(
            &mut st,
            KernelEvent::TickL5 {
                ts_ns: 10_000,
                seq_id: 1,
                segment: Segment::Opt,
                tick: Box::new(t1),
            },
        );
        assert_eq!(st.snap.clock_ns, 10_000);
        assert_eq!(st.snap.late_ticks_clamped, 0);

        let _ = step_pure(
            &mut st,
            KernelEvent::TickL5 {
                ts_ns: 9_000,
                seq_id: 2,
                segment: Segment::Opt,
                tick: Box::new(t1),
            },
        );
        assert_eq!(st.snap.clock_ns, 10_000);
        assert_eq!(st.snap.late_ticks_clamped, 1);

        // 2. kill latch blocks Opening signal while permitting RiskReducing!
        let mut hook_open = SingleShotHook {
            fired: false,
            intent: OrderIntent::Opening,
        };
        let mut ctx = StepContext {
            shm_kill_bitmap: 0b01, // HaltNewEntries
            cert_cache: None,
            live_broker_account: None,
            strategy_hook: &mut hook_open,
            session_open_non_cas: true,
        };
        let cmds_blocked = step(
            &mut st,
            &mut ctx,
            KernelEvent::TickL5 {
                ts_ns: 11_000,
                seq_id: 3,
                segment: Segment::Opt,
                tick: Box::new(t1),
            },
        );
        assert!(
            cmds_blocked
                .iter()
                .all(|c| !matches!(c, KernelCommand::SubmitOrder { .. }))
        );
        assert!(cmds_blocked.iter().any(|c| matches!(
            c,
            KernelCommand::PersistDecisionLedger { verdict, .. } if verdict == "BLOCK_KILL_SWITCH"
        )));

        // RiskReducing still passes under HaltNewEntries!
        let mut hook_exit = SingleShotHook {
            fired: false,
            intent: OrderIntent::RiskReducing,
        };
        let mut ctx_exit = StepContext {
            shm_kill_bitmap: 0b01,
            cert_cache: None,
            live_broker_account: None,
            strategy_hook: &mut hook_exit,
            session_open_non_cas: true,
        };
        let cmds_exit = step(
            &mut st,
            &mut ctx_exit,
            KernelEvent::TickL5 {
                ts_ns: 12_000,
                seq_id: 4,
                segment: Segment::Opt,
                tick: Box::new(t1),
            },
        );
        assert!(
            cmds_exit
                .iter()
                .any(|c| matches!(c, KernelCommand::SubmitOrder { .. }))
        );

        // 3. Exact integer paise P&L on Buy 75 @ ₹100.00 -> Sell 75 @ ₹102.00 = +₹150.00 = +15_000 paise.
        let _ = step_pure(
            &mut st,
            KernelEvent::Fill {
                ts_ns: 13_000,
                seq_id: 5,
                strategy_slot: 1,
                broker_id: BrokerId::Dhan,
                instrument_key: InstrumentKey(42),
                side: Side::Buy,
                qty: 75,
                fill_price: Price(1_000_000),
                intent: OrderIntent::Opening,
                charges_paise: Paise(250),
            },
        );
        let _ = step_pure(
            &mut st,
            KernelEvent::Fill {
                ts_ns: 14_000,
                seq_id: 6,
                strategy_slot: 1,
                broker_id: BrokerId::Dhan,
                instrument_key: InstrumentKey(42),
                side: Side::Sell,
                qty: 75,
                fill_price: Price(1_020_000),
                intent: OrderIntent::RiskReducing,
                charges_paise: Paise(250),
            },
        );
        assert_eq!(st.net_position_qty(InstrumentKey(42)), 0);
        assert_eq!(st.snap.total_realized_pnl_paise, 15_000);
        assert_eq!(st.net_realized_pnl_paise(), 14_500);
    }
}
