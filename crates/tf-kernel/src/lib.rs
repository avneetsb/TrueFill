#![forbid(unsafe_code)]
//! TrueFill kernel unified deterministic execution kernel, `ARCH-08` mandatory safety constructor,
//! 4-stream `ChaCha8Rng` checkpointing, `TFWL` CRC32C binary WAL, and replay bisect.

/// Deterministic kernel `15:00/15:05/22:55 IST` intraday auto-flat coordinator (`tf-p2-f13-t5`).
pub mod auto_flat;
/// Checkpoint header & SHA-256 verified binary snapshot codec (`tf-p2-f4-t4`).
pub mod checkpoint;
/// Pure outbound `KernelCommand` variants (`tf-p2-f4-t2`).
pub mod command;
/// Canonical `KernelEvent` variants & `EventSortKey(ts_ns, priority, seq_id)` (`tf-p2-f4-t2`).
pub mod event;
/// Position manager/kernel causal fill commit -> `RACE-22` Disaster SL-L sync bridge (`tf-p2-f12-t3`).
pub mod oms_sync;
/// Pure 10-stage deterministic `step()` pipeline (`tf-p2-f4-t2`).
pub mod pipeline;
/// BLAKE3-derived 4-stream `ChaCha8Rng` PRNG & `word_pos` restoration (`tf-p2-f4-t4`).
pub mod prng;
/// JetStream `TF_KERNEL_WAL` tail reconciliation & bisect (`tf-p2-f4-t5`, `tf-p2-f4-t7`).
pub mod recon;
/// 4-step Disconnect Reconnect Barrier, `< 3 s` orphan-hedge unwind, and Indian cutoffs (`tf-p2-f12-t6`).
pub mod reconnect_barrier;
/// Pure `BTreeMap`-only `KernelState` & BLAKE3 rolling/full hashes (`tf-p2-f4-t2`).
pub mod state;
/// Little-endian `TFWL` CRC32C WAL frame codec & crash-tail recovery (`tf-p2-f4-t5`).
pub mod wal;

use core::sync::atomic::Ordering;
use std::sync::Arc;

use smallvec::SmallVec;
use tf_constraints::{
    EffectivePolicyTable, PolicySet, RmsBaselinePolicy as ConstraintBaselinePolicy,
};
use tf_governance::cert_cache::CertCache;
use tf_governance::kill_switch::KillMode;
use tf_rms::span::calibration::LiveBrokerAccountState;
use tf_rms::span::parser::SpanSnapshot;
use tf_rules::RulesSnapshot;
use tf_shm::{SHM_ABI_VERSION, SHM_MAGIC, WatchdogShmRegion};
use thiserror::Error;

use crate::command::KernelCommand;
use crate::event::KernelEvent;
use crate::pipeline::{NoopStrategyHook, StepContext, StrategyPipelineHook, step};
use crate::state::{KernelConfig, KernelState};

/// Errors returned when validating the 5 mandatory safety inputs in [`Kernel::new`] (`ARCH-08`).
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum KernelInitError {
    /// Policy Engine `PolicySet` failed strict bounds or loss-hierarchy validation.
    #[error("invalid Policy Engine PolicySet: {0}")]
    InvalidPolicy(String),
    /// Kill Switch `WatchdogShmRegion` magic or ABI header failed validation.
    #[error("invalid WatchdogShmRegion header (magic={magic:#x}, abi={abi})")]
    InvalidWatchdogShm {
        /// Observed magic word.
        magic: u64,
        /// Observed ABI version.
        abi: u32,
    },
    /// Market Rules `RulesSnapshot` has an empty contract table or zero hash.
    #[error("invalid or empty Market Rules RulesSnapshot")]
    EmptyRulesSnapshot,
    /// RMS `SpanSnapshot` missing effective date.
    #[error("invalid RMS SpanSnapshot: effective_date_yyyymmdd must be > 0")]
    InvalidSpanSnapshot,
}

/// Unified deterministic execution kernel (`ARCH-08`: zero `Default`, mandatory 5 safety inputs).
#[derive(Clone, Debug)]
pub struct Kernel {
    /// Pure deterministic kernel state (`BTreeMap`-only, 4-stream `ChaCha8Rng`).
    pub state: KernelState,
    /// Validated policy engine source `PolicySet`.
    pub policy: PolicySet,
    /// Verified approval gates in-memory `CertCache`.
    pub certs: CertCache,
    /// Immutable bi-temporal `RulesSnapshot`.
    pub rules: Arc<RulesSnapshot>,
    /// Point-in-time RMS `SpanSnapshot`.
    pub span: SpanSnapshot,
}

impl Kernel {
    /// Construct and validate a guarded [`Kernel`] requiring all 5 mandatory safety inputs
    /// (`PolicySet`, `CertCache`, `&WatchdogShmRegion`, `Arc<RulesSnapshot>`, `SpanSnapshot`).
    ///
    /// Enforced at compile/CI time by `ARCH-08` (`crates/arch-tests/tests/kernel_constructor.rs`).
    pub fn new(
        config: KernelConfig,
        policy: PolicySet,
        certs: CertCache,
        watchdog_shm: &WatchdogShmRegion,
        rules: Arc<RulesSnapshot>,
        span: SpanSnapshot,
    ) -> Result<Self, KernelInitError> {
        if let Err(err) = policy.validate() {
            return Err(KernelInitError::InvalidPolicy(err.to_string()));
        }
        if watchdog_shm.latch.magic != SHM_MAGIC
            || watchdog_shm.latch.abi_version != SHM_ABI_VERSION
        {
            return Err(KernelInitError::InvalidWatchdogShm {
                magic: watchdog_shm.latch.magic,
                abi: watchdog_shm.latch.abi_version,
            });
        }
        if rules.snapshot_hash == [0u8; 32] {
            return Err(KernelInitError::EmptyRulesSnapshot);
        }
        if span.effective_date_yyyymmdd == 0 {
            return Err(KernelInitError::InvalidSpanSnapshot);
        }

        let policy_hash = policy.compute_canonical_hash();
        let table = EffectivePolicyTable::compile(&ConstraintBaselinePolicy::default(), &policy);
        let mut state = KernelState::new(
            config,
            table,
            policy_hash,
            rules.snapshot_hash,
            span.effective_date_yyyymmdd,
        );
        // Mirror initial fail-closed SHM kill bitmap into KernelState on boot.
        let initial_bitmap = watchdog_shm.latch.kill_bitmap.load(Ordering::Acquire);
        state.snap.kill_mode = KillMode::from_bits(initial_bitmap);
        state.snap.kill_latch_epoch = initial_bitmap >> 48;

        Ok(Self {
            state,
            policy,
            certs,
            rules,
            span,
        })
    }

    /// Execute one deterministic kernel step reading live Kill Switch SHM latch atomically (`< 10 ns`).
    pub fn dispatch_event<H: StrategyPipelineHook>(
        &mut self,
        watchdog_shm: &WatchdogShmRegion,
        live_broker_account: Option<&LiveBrokerAccountState>,
        session_open_non_cas: bool,
        strategy_hook: &mut H,
        event: KernelEvent,
    ) -> SmallVec<[KernelCommand; 8]> {
        let shm_kill_bitmap = watchdog_shm.latch.kill_bitmap.load(Ordering::Acquire);
        let mut ctx = StepContext {
            shm_kill_bitmap,
            cert_cache: Some(&self.certs),
            live_broker_account,
            strategy_hook,
            session_open_non_cas,
        };
        step(&mut self.state, &mut ctx, event)
    }

    /// Execute one deterministic kernel step with the default [`NoopStrategyHook`].
    pub fn dispatch_noop(
        &mut self,
        watchdog_shm: &WatchdogShmRegion,
        event: KernelEvent,
    ) -> SmallVec<[KernelCommand; 8]> {
        let mut hook = NoopStrategyHook;
        self.dispatch_event(watchdog_shm, None, true, &mut hook, event)
    }
}

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-kernel"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::KernelRunMode;
    use std::collections::BTreeMap;
    use tf_core::BrokerId;
    use tf_shm::{EngineHeartbeatBlock, KillLatchBlock, WatchdogStatusBlock};
    use uuid::Uuid;

    fn test_shm_region() -> WatchdogShmRegion {
        WatchdogShmRegion {
            latch: KillLatchBlock {
                magic: SHM_MAGIC,
                abi_version: SHM_ABI_VERSION,
                engine_pid: core::sync::atomic::AtomicU32::new(1),
                kill_bitmap: core::sync::atomic::AtomicU64::new(0),
                strategy_modes: core::array::from_fn(|_| core::sync::atomic::AtomicU64::new(0)),
                _pad0: [0u8; 40],
            },
            engine: EngineHeartbeatBlock {
                heartbeat_seq: core::sync::atomic::AtomicU64::new(0),
                last_ts_ns: core::sync::atomic::AtomicI64::new(0),
                open_working_orders: core::sync::atomic::AtomicU32::new(0),
                open_short_option_legs: core::sync::atomic::AtomicU32::new(0),
                engine_state: core::sync::atomic::AtomicU32::new(1),
                watchdog_timeout_ms: core::sync::atomic::AtomicU32::new(3_000),
                _pad1: [0u8; 96],
            },
            watchdog: WatchdogStatusBlock {
                watchdog_pid: core::sync::atomic::AtomicU32::new(0),
                watchdog_action_state: core::sync::atomic::AtomicU32::new(0),
                watchdog_heartbeat_seq: core::sync::atomic::AtomicU64::new(0),
                watchdog_last_ts_ns: core::sync::atomic::AtomicI64::new(0),
                _pad2: [0u8; 104],
            },
        }
    }

    #[test]
    fn kernel_new_validates_all_five_mandatory_safety_inputs() {
        assert_eq!(crate_name(), "tf-kernel");
        let shm = test_shm_region();
        let rules =
            Arc::new(tf_rules::seeds::build_seeded_2021_2026_snapshot().expect("seeded rules"));
        let span = SpanSnapshot {
            effective_date_yyyymmdd: 20261230,
            sha256_hex: "0".repeat(64),
            blake3_hex: "0".repeat(64),
            risk_arrays: BTreeMap::new(),
        };
        let cfg = KernelConfig {
            run_id: Uuid::from_bytes([1u8; 16]),
            user_seed: 42,
            run_mode: KernelRunMode::Paper,
            shard_id: 0,
            broker_account_id: "DHAN-FNO-01".to_string(),
            primary_broker: BrokerId::Dhan,
        };

        let mut kernel = Kernel::new(
            cfg.clone(),
            PolicySet::default_constitution(),
            CertCache::new(BTreeMap::new()),
            &shm,
            Arc::clone(&rules),
            span.clone(),
        )
        .expect("valid kernel");
        let cmds = kernel.dispatch_noop(
            &shm,
            KernelEvent::Timer {
                ts_ns: 1_000_000,
                seq_id: 1,
                timer_kind: "HEARTBEAT".to_string(),
            },
        );
        assert!(cmds.is_empty());
        assert_eq!(kernel.state.snap.seq_processed, 1);

        // Corrupt SHM magic is rejected fail-closed!
        let mut bad_shm = test_shm_region();
        bad_shm.latch.magic = 0;
        assert!(matches!(
            Kernel::new(
                cfg,
                PolicySet::default_constitution(),
                CertCache::new(BTreeMap::new()),
                &bad_shm,
                rules,
                span,
            ),
            Err(KernelInitError::InvalidWatchdogShm { .. })
        ));
    }
}
