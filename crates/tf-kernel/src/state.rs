//! Pure deterministic `BTreeMap`-only `KernelState` with canonical BLAKE3 rolling & full state
//! hashes (`tf-p2-f4-t2`, `ARCH-01`).

use std::collections::BTreeMap;

use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use tf_constraints::{EffectivePolicyTable, PolicyRuntimeState};
use tf_core::{BrokerId, InstrumentKey, Paise, Price};
use tf_governance::kill_switch::KillMode;
use tf_rms::escalation::EscalationState;
use tf_rms::gate::RmsBaselinePolicy;
use uuid::Uuid;

use crate::command::KernelCommand;
use crate::event::KernelEvent;
use crate::prng::{
    KERNEL_RNG_STREAM_COUNT, capture_word_positions, init_kernel_rng_streams, restore_rng_streams,
};

/// Canonical 32-byte `kernel_version` fingerprint identifying this compiled kernel semantics release.
pub const KERNEL_VERSION_V1: [u8; 32] = *b"TRUEFILL_KERNEL_V1_0000000000001";

/// Execution mode sharing the exact same compiled `tf_kernel::step()` function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum KernelRunMode {
    /// Historical offline backtest.
    Backtest,
    /// Offline RL / ML training rollout.
    MlTrain,
    /// Real-time live-feed paper trading (`L5MatchingSimulator`).
    Paper,
    /// Live capital execution guarded by Ed25519 certs and Kill Switch SHM latch.
    Live,
    /// Deterministic `TFWL` WAL replay & `tf-cli replay bisect`.
    WalReplay,
}

impl KernelRunMode {
    /// Canonical lowercase mode string used in JetStream `Nats-Msg-Id` keys.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Backtest => "backtest",
            Self::MlTrain => "ml_train",
            Self::Paper => "paper",
            Self::Live => "live",
            Self::WalReplay => "wal_replay",
        }
    }
}

/// Immutable startup configuration for [`crate::Kernel`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KernelConfig {
    /// Deterministic run identifier seeding the 4-stream `ChaCha8Rng`.
    pub run_id: Uuid,
    /// User-chosen deterministic PRNG seed.
    pub user_seed: u64,
    /// Execution mode (`Backtest`, `Paper`, `Live`, `WalReplay`, `MlTrain`).
    pub run_mode: KernelRunMode,
    /// Shard index (`0..=99`).
    pub shard_id: u8,
    /// Broker account string hashed for Approval Gates `CertCache` lookup.
    pub broker_account_id: String,
    /// Primary segment-locked broker for this shard.
    pub primary_broker: BrokerId,
}

/// Per-instrument deterministic position & mark-to-market ledger entry inside `KernelState`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KernelPosition {
    /// Signed net quantity (`> 0` long, `< 0` short).
    pub net_qty: i32,
    /// Volume-weighted average entry price (`1e-4` INR).
    pub avg_entry_price: Price,
    /// Realized gross P&L in exact paise (`ARCH-09` float-free).
    pub realized_pnl_paise: i64,
    /// Monotonic per-position fill sequence (`RACE-22`).
    pub position_seq: u64,
}

/// Per-broker pre-market live-capital plan tracked deterministically inside `KernelState`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokerRiskAllowance {
    /// Allocatable margin in exact paise (`<= 85%` cap).
    pub allocatable_margin_paise: Paise,
    /// Daily loss ceiling in exact paise.
    pub daily_loss_cap_paise: Paise,
    /// True when pre-market funds derivation succeeded cleanly.
    pub opening_allowed: bool,
    /// BLAKE3 digest of the active plan.
    pub plan_hash: [u8; 32],
}

/// Serializable deterministic snapshot of `KernelState` (excluding non-`Serialize` RNG structs,
/// which are persisted via exact `[u128; 4]` `word_pos` inside `CheckpointHeader`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KernelStateSnapshot {
    /// Run configuration.
    pub config: KernelConfig,
    /// Monotonic deterministic kernel clock (UTC ns).
    pub clock_ns: i64,
    /// Total events processed (`seq_processed`).
    pub seq_processed: u64,
    /// Count of late ticks clamped via `CLAMP_TS_AND_TAG`.
    pub late_ticks_clamped: u64,
    /// Running per-event BLAKE3 rolling state hash (`b"TF_ROLL_V1"`).
    pub rolling_hash: [u8; 32],
    /// Current global kill mode.
    pub kill_mode: KillMode,
    /// Observed kill latch epoch.
    pub kill_latch_epoch: u64,
    /// Observed approval gates revocation epoch.
    pub cert_rev_epoch: u64,
    /// Active policy hash.
    pub active_policy_hash: [u8; 32],
    /// Active rules hash.
    pub active_rules_hash: [u8; 32],
    /// Active SPAN effective date (`YYYYMMDD`).
    pub span_effective_yyyymmdd: u32,
    /// Net cumulative realized P&L across all positions (exact paise).
    pub total_realized_pnl_paise: i64,
    /// Cumulative statutory charges paid (exact paise).
    pub total_charges_paise: i64,
    /// Current RMS intraday escalation state.
    pub escalation_state: EscalationState,
    /// Deterministic `BTreeMap` of open/closed positions keyed by `InstrumentKey`.
    pub positions: BTreeMap<u64, KernelPosition>,
    /// Deterministic `BTreeMap` of latest LTPs (`1e-4` INR) keyed by `InstrumentKey`.
    pub last_ltp: BTreeMap<u64, Price>,
    /// Deterministic `BTreeMap` of per-broker pre-market risk allowances keyed by `broker_id as u8`.
    pub broker_allowances: BTreeMap<u8, BrokerRiskAllowance>,
    /// Active policy engine runtime rolling state.
    pub policy_runtime: PolicyRuntimeState,
    /// Active baseline RMS policy.
    pub rms_policy: RmsBaselinePolicy,
    /// Count of ML timeouts recorded in WAL.
    pub ml_timeouts_count: u64,
}

/// Complete in-memory deterministic kernel state (`ARCH-01`: strictly `BTreeMap`-based).
#[derive(Clone, Debug)]
pub struct KernelState {
    /// Serializable state core.
    pub snap: KernelStateSnapshot,
    /// 4 orthogonal deterministic `ChaCha8Rng` streams (`0..=3`).
    pub rng_streams: [ChaCha8Rng; KERNEL_RNG_STREAM_COUNT],
    /// Compiled flat zero-allocation Policy Engine `EffectivePolicyTable`.
    pub policy_table: EffectivePolicyTable,
}

impl KernelState {
    /// Construct initial deterministic `KernelState` from `config` and compiled `policy_table`.
    #[must_use]
    pub fn new(
        config: KernelConfig,
        policy_table: EffectivePolicyTable,
        active_policy_hash: [u8; 32],
        active_rules_hash: [u8; 32],
        span_effective_yyyymmdd: u32,
    ) -> Self {
        let rng_streams = init_kernel_rng_streams(config.run_id, config.user_seed);
        let snap = KernelStateSnapshot {
            config,
            clock_ns: 0,
            seq_processed: 0,
            late_ticks_clamped: 0,
            rolling_hash: [0u8; 32],
            kill_mode: KillMode::ArmedClear,
            kill_latch_epoch: 0,
            cert_rev_epoch: 0,
            active_policy_hash,
            active_rules_hash,
            span_effective_yyyymmdd,
            total_realized_pnl_paise: 0,
            total_charges_paise: 0,
            escalation_state: EscalationState::Normal,
            positions: BTreeMap::new(),
            last_ltp: BTreeMap::new(),
            broker_allowances: BTreeMap::new(),
            policy_runtime: PolicyRuntimeState::default(),
            rms_policy: RmsBaselinePolicy::default(),
            ml_timeouts_count: 0,
        };
        Self {
            snap,
            rng_streams,
            policy_table,
        }
    }

    /// Reconstruct `KernelState` from a persisted snapshot + exact 4-stream `word_pos`.
    #[must_use]
    pub fn from_snapshot(
        snap: KernelStateSnapshot,
        word_pos: [u128; KERNEL_RNG_STREAM_COUNT],
        policy_table: EffectivePolicyTable,
    ) -> Self {
        let rng_streams = restore_rng_streams(snap.config.run_id, snap.config.user_seed, word_pos);
        Self {
            snap,
            rng_streams,
            policy_table,
        }
    }

    /// Update the per-event BLAKE3 rolling hash (`b"TF_ROLL_V1"` per Kernel Sub-Spec §2.3).
    pub fn update_rolling_hash(&mut self, event: &KernelEvent, commands: &[KernelCommand]) {
        let mut ev_buf = Vec::new();
        let _ = ciborium::into_writer(event, &mut ev_buf);
        let ev_hash = blake3::hash(&ev_buf);

        let mut cmd_buf = Vec::new();
        let _ = ciborium::into_writer(commands, &mut cmd_buf);
        let cmd_hash = blake3::hash(&cmd_buf);

        let mut h = blake3::Hasher::new();
        h.update(b"TF_ROLL_V1");
        h.update(&self.snap.rolling_hash);
        h.update(&self.snap.seq_processed.to_le_bytes());
        h.update(&self.snap.clock_ns.to_le_bytes());
        h.update(ev_hash.as_bytes());
        h.update(cmd_hash.as_bytes());
        self.snap.rolling_hash = *h.finalize().as_bytes();
    }

    /// Compute the canonical full-state BLAKE3 hash (`b"TF_STATE_V1"` per Kernel Sub-Spec §2.3).
    #[must_use]
    pub fn compute_full_state_hash(&self) -> [u8; 32] {
        let word_pos = capture_word_positions(&self.rng_streams);
        let mut snap_buf = Vec::new();
        let _ = ciborium::into_writer(&self.snap, &mut snap_buf);

        let mut h = blake3::Hasher::new();
        h.update(b"TF_STATE_V1");
        h.update(&KERNEL_VERSION_V1);
        h.update(&self.snap.clock_ns.to_le_bytes());
        h.update(&self.snap.seq_processed.to_le_bytes());
        h.update(&self.snap.rolling_hash);
        for wp in word_pos {
            h.update(&wp.to_le_bytes());
        }
        h.update(&snap_buf);
        *h.finalize().as_bytes()
    }

    /// Inspect current signed position quantity for `instrument_key`.
    #[must_use]
    pub fn net_position_qty(&self, instrument_key: InstrumentKey) -> i32 {
        self.snap
            .positions
            .get(&instrument_key.0)
            .map_or(0, |p| p.net_qty)
    }

    /// Net realized P&L minus statutory charges in exact integer paise.
    #[must_use]
    pub const fn net_realized_pnl_paise(&self) -> i64 {
        self.snap
            .total_realized_pnl_paise
            .saturating_sub(self.snap.total_charges_paise)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_constraints::{
        EffectivePolicyTable, PolicySet, RmsBaselinePolicy as ConstraintBaselinePolicy,
    };

    #[test]
    fn canonical_state_hash_is_bit_exact_and_sensitive_to_state_changes() {
        let policy = PolicySet::default_constitution();
        let table = EffectivePolicyTable::compile(&ConstraintBaselinePolicy::default(), &policy);
        let cfg = KernelConfig {
            run_id: Uuid::from_bytes([7u8; 16]),
            user_seed: 12345,
            run_mode: KernelRunMode::Backtest,
            shard_id: 0,
            broker_account_id: "DHAN-FNO-01".to_string(),
            primary_broker: BrokerId::Dhan,
        };
        let mut s1 = KernelState::new(cfg.clone(), table.clone(), [1u8; 32], [2u8; 32], 20261230);
        let s2 = KernelState::new(cfg, table, [1u8; 32], [2u8; 32], 20261230);
        assert_eq!(s1.compute_full_state_hash(), s2.compute_full_state_hash());

        s1.snap.total_realized_pnl_paise += 1;
        assert_ne!(s1.compute_full_state_hash(), s2.compute_full_state_hash());
    }
}
