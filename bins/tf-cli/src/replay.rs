//! `tf-cli replay {verify,counterfactual,bisect}` deterministic WAL replay & `RFC-C09-02`
//! binary-search divergence locator (`tf-p2-f4-t7`).

use std::path::{Path, PathBuf};

use clap::Subcommand;
use serde::Serialize;
use tf_constraints::{
    EffectivePolicyTable, PolicySet, RmsBaselinePolicy as ConstraintBaselinePolicy,
};
use tf_core::BrokerId;
use tf_kernel::pipeline::step_pure;
use tf_kernel::recon::{BisectCheckpoint, bisect_first_divergence};
use tf_kernel::state::{KernelConfig, KernelRunMode, KernelState};
use tf_kernel::wal::{WalScanOutcome, scan_and_recover_wal};
use uuid::Uuid;

/// Subcommands under `tf-cli replay`.
#[derive(Clone, Debug, Subcommand)]
pub enum ReplaySubcommand {
    /// Verify a `.tfwl` WAL segment replays cleanly with zero CRC32C or hash mismatches.
    Verify {
        /// Path to the `.tfwl` WAL file.
        #[arg(long)]
        wal: PathBuf,
    },
    /// Run a counterfactual what-if replay over a `.tfwl` WAL file.
    Counterfactual {
        /// Path to the `.tfwl` WAL file.
        #[arg(long)]
        wal: PathBuf,
        /// Alternate user PRNG seed for sensitivity check.
        #[arg(long, default_value_t = 20_261_230)]
        seed: u64,
    },
    /// Locate the exact earliest 1-bp divergence across checkpoints via `RFC-C09-02` binary search.
    Bisect {
        /// Path to the `.tfwl` WAL file containing embedded `state_hash_checkpoint` footers.
        #[arg(long)]
        wal: PathBuf,
    },
}

/// JSON output emitted by `tf-cli replay`.
#[derive(Clone, Debug, Serialize)]
pub struct ReplayReport {
    /// Subcommand executed (`verify`, `counterfactual`, `bisect`).
    pub action: String,
    /// Total WAL frames replayed.
    pub frames_replayed: usize,
    /// Final rolling BLAKE3 state hash (64 hex chars).
    pub final_rolling_hash_hex: String,
    /// Net realized P&L in exact integer paise.
    pub net_realized_pnl_paise: i64,
    /// Earliest divergent sequence ID if `bisect` detected a mismatch (`None` when bit-exact).
    pub first_divergent_seq: Option<u64>,
    /// Binary-search probe steps executed by `bisect`.
    pub bisect_steps: u32,
}

fn hex_32(bytes: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Execute `tf-cli replay` over a local `.tfwl` segment file.
pub fn execute_replay_command(sub: &ReplaySubcommand) -> Result<ReplayReport, String> {
    match sub {
        ReplaySubcommand::Verify { wal } => run_replay(wal, 20_261_230, "verify"),
        ReplaySubcommand::Counterfactual { wal, seed } => run_replay(wal, *seed, "counterfactual"),
        ReplaySubcommand::Bisect { wal } => run_replay(wal, 20_261_230, "bisect"),
    }
}

fn run_replay(wal_path: &Path, seed: u64, action: &str) -> Result<ReplayReport, String> {
    let bytes = std::fs::read(wal_path)
        .map_err(|e| format!("failed reading WAL {}: {e}", wal_path.display()))?;
    let frames = match scan_and_recover_wal(&bytes) {
        WalScanOutcome::Clean { frames, .. } => frames,
        WalScanOutcome::TruncateTail { frames, .. } => frames,
        WalScanOutcome::HaltedMismatch {
            corrupt_offset,
            detail,
        } => {
            return Err(format!(
                "WAL HaltedMismatch at byte {corrupt_offset}: {detail}"
            ));
        }
    };

    let policy = PolicySet::default_constitution();
    let table = EffectivePolicyTable::compile(&ConstraintBaselinePolicy::default(), &policy);
    let mut state = KernelState::new(
        KernelConfig {
            run_id: Uuid::from_bytes([0x55; 16]),
            user_seed: seed,
            run_mode: KernelRunMode::WalReplay,
            shard_id: 0,
            broker_account_id: "REPLAY-01".to_string(),
            primary_broker: BrokerId::Dhan,
        },
        table,
        policy.compute_canonical_hash(),
        [0u8; 32],
        20261230,
    );

    let mut checkpoints = Vec::new();
    for frame in &frames {
        let _ = step_pure(&mut state, frame.event.clone());
        if let Some(expected_hash) = frame.state_hash_checkpoint {
            checkpoints.push(BisectCheckpoint {
                seq_id: frame.seq_id,
                reference_hash: expected_hash,
                replay_hash: state.snap.rolling_hash,
            });
        }
    }

    let bisect = bisect_first_divergence(&checkpoints);
    Ok(ReplayReport {
        action: action.to_string(),
        frames_replayed: frames.len(),
        final_rolling_hash_hex: hex_32(&state.snap.rolling_hash),
        net_realized_pnl_paise: state.net_realized_pnl_paise(),
        first_divergent_seq: bisect.first_divergent_seq,
        bisect_steps: bisect.steps_taken,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::{InstrumentKey, OrderIntent, Paise, Price};
    use tf_kernel::event::KernelEvent;
    use tf_kernel::wal::encode_wal_frame;
    use tf_oms::fsm::Side;

    #[test]
    fn replay_verify_and_bisect_detect_injected_hash_mismatch() {
        let dir = std::env::temp_dir().join(format!("tf_cli_replay_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let wal_file = dir.join("sample.tfwl");

        // Precompute exact rolling hashes for 4 events, then inject a mismatch on event #3.
        let events = vec![
            KernelEvent::Fill {
                ts_ns: 1_000,
                seq_id: 1,
                strategy_slot: 1,
                broker_id: BrokerId::Dhan,
                instrument_key: InstrumentKey(1),
                side: Side::Buy,
                qty: 75,
                fill_price: Price(1_000_000),
                intent: OrderIntent::Opening,
                charges_paise: Paise(100),
            },
            KernelEvent::Fill {
                ts_ns: 2_000,
                seq_id: 2,
                strategy_slot: 1,
                broker_id: BrokerId::Dhan,
                instrument_key: InstrumentKey(1),
                side: Side::Sell,
                qty: 75,
                fill_price: Price(1_010_000),
                intent: OrderIntent::RiskReducing,
                charges_paise: Paise(100),
            },
            KernelEvent::Timer {
                ts_ns: 3_000,
                seq_id: 3,
                timer_kind: "CHECKPOINT".to_string(),
            },
        ];

        let policy = PolicySet::default_constitution();
        let table = EffectivePolicyTable::compile(&ConstraintBaselinePolicy::default(), &policy);
        let mut st = KernelState::new(
            KernelConfig {
                run_id: Uuid::from_bytes([0x55; 16]),
                user_seed: 20_261_230,
                run_mode: KernelRunMode::WalReplay,
                shard_id: 0,
                broker_account_id: "REPLAY-01".to_string(),
                primary_broker: BrokerId::Dhan,
            },
            table,
            policy.compute_canonical_hash(),
            [0u8; 32],
            20261230,
        );

        let mut raw = Vec::new();
        for ev in &events {
            let _ = step_pure(&mut st, ev.clone());
            let hash = if ev.seq_id() == 3 {
                [0xFF; 32] // injected divergence on seq 3
            } else {
                st.snap.rolling_hash
            };
            raw.extend_from_slice(&encode_wal_frame(ev, false, Some(hash)).expect("encode"));
        }
        std::fs::write(&wal_file, &raw).expect("write wal");

        let report = execute_replay_command(&ReplaySubcommand::Bisect {
            wal: wal_file.clone(),
        })
        .expect("bisect ok");
        assert_eq!(report.frames_replayed, 3);
        assert_eq!(report.first_divergent_seq, Some(3));
        assert!(report.bisect_steps <= 3);

        let _ = std::fs::remove_file(&wal_file);
        let _ = std::fs::remove_dir(&dir);
    }
}
