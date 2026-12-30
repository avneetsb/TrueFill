//! C19 `< 10 ns` `KillLatchBlock` bitmask math, monotonic CAS escalation, and
//! `KillMode × OrderIntent` gating (`tf-p2-f5-t3`, `FR-C19-01`, `FR-C19-02`).

use core::sync::atomic::Ordering;

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, OrderIntent, Segment};
use tf_shm::{BIT_C17_AUTONOMY_HALTED, BIT_WATCHDOG_TRIPPED, FAST_CLEAR_MASK, WatchdogShmRegion};

/// Emergency kill mode encoded in 2 bits (`0b00..=0b11`), ordered monotonically by severity.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[repr(u8)]
pub enum KillMode {
    /// Normal armed trading operation (`0b00`).
    #[default]
    ArmedClear = 0,
    /// Block `Opening` and `ScaleIn`; permit `RiskReducing` & `EmergencyFlatten` (`0b01`).
    HaltNewEntries = 1,
    /// Block new entries + cancel all open working orders (`0b10`).
    CancelAll = 2,
    /// Block new entries + cancel all + 7-phase short-first `FLATTEN_ALL` (`0b11`).
    FlattenAll = 3,
}

impl KillMode {
    /// Decode 2-bit integer into [`KillMode`].
    #[inline]
    #[must_use]
    pub const fn from_bits(bits: u64) -> Self {
        match bits & 0b11 {
            0 => Self::ArmedClear,
            1 => Self::HaltNewEntries,
            2 => Self::CancelAll,
            _ => Self::FlattenAll,
        }
    }

    /// Parse case-insensitive CLI/API mode string (`clear|halt|cancel|flatten`).
    #[must_use]
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "clear" | "armed" | "armed_clear" | "0" => Some(Self::ArmedClear),
            "halt" | "halt_new_entries" | "1" => Some(Self::HaltNewEntries),
            "cancel" | "cancel_all" | "2" => Some(Self::CancelAll),
            "flatten" | "flatten_all" | "3" => Some(Self::FlattenAll),
            _ => None,
        }
    }

    /// Return canonical upper-snake label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ArmedClear => "ARMED_CLEAR",
            Self::HaltNewEntries => "HALT_NEW_ENTRIES",
            Self::CancelAll => "CANCEL_ALL",
            Self::FlattenAll => "FLATTEN_ALL",
        }
    }
}

/// Target scope of a kill switch latch (`C19 §6.3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum KillScope {
    /// Global kill across all brokers, segments, and strategies (`bits 0..=1`).
    Global,
    /// Per-broker kill slot (`0..=7`, `bits 2..=17`).
    BrokerAccount(u8),
    /// Per-segment kill slot (`0..=3`, `bits 18..=25`).
    Segment(Segment),
    /// Per-strategy kill slot (`0..=255`, stored across `strategy_modes[0..8]`).
    Strategy(u8),
}

impl KillScope {
    /// Canonical `kill_switch_state.scope_key` string (`global:all`, `broker:1`, `segment:OPT`, `strategy:7`).
    #[must_use]
    pub fn scope_key(self) -> String {
        match self {
            Self::Global => "global:all".to_string(),
            Self::BrokerAccount(b) => format!("broker:{b}"),
            Self::Segment(s) => format!("segment:{s}"),
            Self::Strategy(id) => format!("strategy:{id}"),
        }
    }
}

/// Map a [`BrokerId`] to its deterministic 3-bit slot index (`0..=7`).
#[inline]
#[must_use]
pub const fn broker_slot(broker: BrokerId) -> u8 {
    match broker {
        BrokerId::Dhan => 0,
        BrokerId::Zerodha => 1,
        BrokerId::Fyers => 2,
        BrokerId::Sim => 7,
    }
}

/// Map a [`Segment`] to its deterministic 2-bit slot index (`0..=3`).
#[inline]
#[must_use]
pub const fn segment_slot(segment: Segment) -> u8 {
    match segment {
        Segment::Eq => 0,
        Segment::Fut => 1,
        Segment::Opt => 2,
        Segment::Com => 3,
    }
}

/// Compute the effective [`KillMode`] in `< 10 ns` on the clear path (single `Acquire` load
/// checking `FAST_CLEAR_MASK`, zero allocations, zero locks).
#[inline]
#[must_use]
pub fn effective_mode(
    region: &WatchdogShmRegion,
    broker: BrokerId,
    segment: Segment,
    strategy_slot: u8,
) -> KillMode {
    let bitmap = region.latch.kill_bitmap.load(Ordering::Acquire);
    // Single-instruction fast clear path (`< 10 ns`): when no global/broker/segment/watchdog bit is
    // set, check only the single strategy word for `strategy_slot`.
    let strat_word =
        region.latch.strategy_modes[usize::from(strategy_slot / 32)].load(Ordering::Acquire);
    let strat_shift = u32::from(strategy_slot % 32) * 2;
    let strat_mode = KillMode::from_bits(strat_word >> strat_shift);

    if (bitmap & FAST_CLEAR_MASK) == 0 {
        return strat_mode;
    }

    let global_mode = KillMode::from_bits(bitmap);
    let b_shift = 2_u32 + u32::from(broker_slot(broker).min(7)) * 2;
    let b_mode = KillMode::from_bits(bitmap >> b_shift);
    let s_shift = 18_u32 + u32::from(segment_slot(segment).min(3)) * 2;
    let s_mode = KillMode::from_bits(bitmap >> s_shift);
    let watchdog_mode = if (bitmap & BIT_WATCHDOG_TRIPPED) != 0 {
        KillMode::CancelAll
    } else {
        KillMode::ArmedClear
    };

    max_mode(
        max_mode(global_mode, b_mode),
        max_mode(max_mode(s_mode, strat_mode), watchdog_mode),
    )
}

#[inline]
const fn max_mode(a: KillMode, b: KillMode) -> KillMode {
    if (a as u8) >= (b as u8) { a } else { b }
}

/// Exact `KillMode × OrderIntent` gating matrix (`FR-C19-02`).
///
/// `EmergencyFlatten` is ALWAYS permitted; `RiskReducing` is permitted in `ArmedClear`,
/// `HaltNewEntries`, and `CancelAll` (and in `FlattenAll` when dispatched by the flatten engine,
/// never trapping exits). `Opening` and `ScaleIn` are permitted ONLY in `ArmedClear`.
#[inline]
#[must_use]
pub const fn allows_intent(mode: KillMode, intent: OrderIntent) -> bool {
    match intent {
        OrderIntent::EmergencyFlatten => true,
        OrderIntent::RiskReducing => true,
        OrderIntent::Opening | OrderIntent::ScaleIn => matches!(mode, KillMode::ArmedClear),
    }
}

/// Monotonic CAS escalation of `scope` in [`WatchdogShmRegion`] to `max(existing, mode)`,
/// returning the updated `latch_epoch` (`bits 48..=63`). Never downgrades an active trip.
pub fn escalate_scope(region: &WatchdogShmRegion, scope: KillScope, mode: KillMode) -> u16 {
    if mode == KillMode::ArmedClear {
        return (region.latch.kill_bitmap.load(Ordering::Acquire) >> 48) as u16;
    }

    match scope {
        KillScope::Strategy(slot) => {
            let word = &region.latch.strategy_modes[usize::from(slot / 32)];
            let shift = u32::from(slot % 32) * 2;
            let mask = 0b11_u64 << shift;
            let mut cur = word.load(Ordering::Acquire);
            loop {
                let prev = KillMode::from_bits(cur >> shift);
                let next_mode = max_mode(prev, mode);
                let next = (cur & !mask) | ((next_mode as u64) << shift);
                if word
                    .compare_exchange_weak(cur, next, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    break;
                }
                cur = word.load(Ordering::Acquire);
            }
            bump_epoch_only(region)
        }
        KillScope::Global | KillScope::BrokerAccount(_) | KillScope::Segment(_) => {
            let shift = match scope {
                KillScope::Global => 0_u32,
                KillScope::BrokerAccount(b) => 2_u32 + u32::from(b.min(7)) * 2,
                KillScope::Segment(s) => 18_u32 + u32::from(segment_slot(s).min(3)) * 2,
                KillScope::Strategy(_) => 0_u32,
            };
            let mask = 0b11_u64 << shift;
            let extra_bits = if matches!(scope, KillScope::Global) {
                BIT_C17_AUTONOMY_HALTED
            } else {
                0
            };
            let latch = &region.latch.kill_bitmap;
            let mut cur = latch.load(Ordering::Acquire);
            loop {
                let prev = KillMode::from_bits(cur >> shift);
                let next_mode = max_mode(prev, mode);
                let next_epoch = ((cur >> 48).wrapping_add(1)) & 0xFFFF;
                let low = (((cur & FAST_CLEAR_MASK) & !mask)
                    | ((next_mode as u64) << shift)
                    | extra_bits)
                    & FAST_CLEAR_MASK;
                let next = low | (next_epoch << 48);
                match latch.compare_exchange_weak(cur, next, Ordering::AcqRel, Ordering::Acquire) {
                    Ok(_) => return next_epoch as u16,
                    Err(obs) => cur = obs,
                }
            }
        }
    }
}

/// Clear a specific scope back to `ArmedClear` during authorized 2-step TOTP re-arm,
/// bumping `latch_epoch` atomically.
pub fn clear_scope(region: &WatchdogShmRegion, scope: KillScope) -> u16 {
    match scope {
        KillScope::Global => {
            for slot in &region.latch.strategy_modes {
                slot.store(0, Ordering::Release);
            }
            let latch = &region.latch.kill_bitmap;
            let mut cur = latch.load(Ordering::Acquire);
            loop {
                let next_epoch = ((cur >> 48).wrapping_add(1)) & 0xFFFF;
                let next = next_epoch << 48;
                match latch.compare_exchange_weak(cur, next, Ordering::AcqRel, Ordering::Acquire) {
                    Ok(_) => return next_epoch as u16,
                    Err(obs) => cur = obs,
                }
            }
        }
        KillScope::BrokerAccount(b) => clear_bitmap_shift(region, 2_u32 + u32::from(b.min(7)) * 2),
        KillScope::Segment(s) => {
            clear_bitmap_shift(region, 18_u32 + u32::from(segment_slot(s).min(3)) * 2)
        }
        KillScope::Strategy(slot) => {
            let word = &region.latch.strategy_modes[usize::from(slot / 32)];
            let shift = u32::from(slot % 32) * 2;
            let mask = 0b11_u64 << shift;
            let mut cur = word.load(Ordering::Acquire);
            loop {
                let next = cur & !mask;
                if word
                    .compare_exchange_weak(cur, next, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    break;
                }
                cur = word.load(Ordering::Acquire);
            }
            bump_epoch_only(region)
        }
    }
}

fn clear_bitmap_shift(region: &WatchdogShmRegion, shift: u32) -> u16 {
    let mask = 0b11_u64 << shift;
    let latch = &region.latch.kill_bitmap;
    let mut cur = latch.load(Ordering::Acquire);
    loop {
        let next_epoch = ((cur >> 48).wrapping_add(1)) & 0xFFFF;
        let low = (cur & FAST_CLEAR_MASK) & !mask;
        let next = low | (next_epoch << 48);
        match latch.compare_exchange_weak(cur, next, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return next_epoch as u16,
            Err(obs) => cur = obs,
        }
    }
}

fn bump_epoch_only(region: &WatchdogShmRegion) -> u16 {
    let latch = &region.latch.kill_bitmap;
    let mut cur = latch.load(Ordering::Acquire);
    loop {
        let next_epoch = ((cur >> 48).wrapping_add(1)) & 0xFFFF;
        let next = (cur & FAST_CLEAR_MASK) | (next_epoch << 48);
        match latch.compare_exchange_weak(cur, next, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return next_epoch as u16,
            Err(obs) => cur = obs,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::{AtomicI64, AtomicU32, AtomicU64};
    use tf_shm::{
        EngineHeartbeatBlock, KillLatchBlock, SHM_ABI_VERSION, SHM_MAGIC, WatchdogStatusBlock,
    };

    fn zero_region() -> WatchdogShmRegion {
        WatchdogShmRegion {
            latch: KillLatchBlock {
                magic: SHM_MAGIC,
                abi_version: SHM_ABI_VERSION,
                engine_pid: AtomicU32::new(0),
                kill_bitmap: AtomicU64::new(0),
                strategy_modes: core::array::from_fn(|_| AtomicU64::new(0)),
                _pad0: [0; 40],
            },
            engine: EngineHeartbeatBlock {
                heartbeat_seq: AtomicU64::new(0),
                last_ts_ns: AtomicI64::new(0),
                open_working_orders: AtomicU32::new(0),
                open_short_option_legs: AtomicU32::new(0),
                engine_state: AtomicU32::new(0),
                watchdog_timeout_ms: AtomicU32::new(3_000),
                _pad1: [0; 96],
            },
            watchdog: WatchdogStatusBlock {
                watchdog_pid: AtomicU32::new(0),
                watchdog_action_state: AtomicU32::new(0),
                watchdog_heartbeat_seq: AtomicU64::new(0),
                watchdog_last_ts_ns: AtomicI64::new(0),
                _pad2: [0; 104],
            },
        }
    }

    #[test]
    fn monotonic_escalation_clear_and_intent_matrix() {
        let region = zero_region();
        assert_eq!(
            effective_mode(&region, BrokerId::Dhan, Segment::Opt, 5),
            KillMode::ArmedClear
        );
        assert!(allows_intent(KillMode::ArmedClear, OrderIntent::Opening));

        // Escalate strategy 5 to CancelAll; strategy 6 stays ArmedClear.
        let e1 = escalate_scope(&region, KillScope::Strategy(5), KillMode::CancelAll);
        assert_eq!(e1, 1);
        assert_eq!(
            effective_mode(&region, BrokerId::Dhan, Segment::Opt, 5),
            KillMode::CancelAll
        );
        assert_eq!(
            effective_mode(&region, BrokerId::Dhan, Segment::Opt, 6),
            KillMode::ArmedClear
        );
        assert!(!allows_intent(KillMode::CancelAll, OrderIntent::Opening));
        assert!(allows_intent(
            KillMode::CancelAll,
            OrderIntent::RiskReducing
        ));
        assert!(allows_intent(
            KillMode::FlattenAll,
            OrderIntent::EmergencyFlatten
        ));

        // Monotonicity: escalating to lower mode HaltNewEntries must NOT downgrade CancelAll.
        let _ = escalate_scope(&region, KillScope::Strategy(5), KillMode::HaltNewEntries);
        assert_eq!(
            effective_mode(&region, BrokerId::Dhan, Segment::Opt, 5),
            KillMode::CancelAll
        );

        // Global FlattenAll overrides every broker/segment/strategy and sets C17 halt bit.
        let _ = escalate_scope(&region, KillScope::Global, KillMode::FlattenAll);
        assert_eq!(
            effective_mode(&region, BrokerId::Zerodha, Segment::Eq, 6),
            KillMode::FlattenAll
        );
        assert_ne!(
            region.latch.kill_bitmap.load(Ordering::Acquire) & BIT_C17_AUTONOMY_HALTED,
            0
        );

        // Authorized global clear resets everything back to ArmedClear.
        let _ = clear_scope(&region, KillScope::Global);
        assert_eq!(
            effective_mode(&region, BrokerId::Dhan, Segment::Opt, 5),
            KillMode::ArmedClear
        );
    }
}
