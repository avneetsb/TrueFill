//! Kill switch exhaustive 9-cell Valkey × PostgreSQL fail-closed boot quorum evaluator (`tf-p2-f5-t3`).

use serde::{Deserialize, Serialize};

use crate::kill_switch::KillMode;

/// Observed state read from either PostgreSQL (`kill_switch_state`) or Valkey (`tf:kill_switch:latch`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StoreKillState {
    /// Store reachable and explicitly reports `ArmedClear` at `epoch`.
    Clear {
        /// Monotonic latch epoch stored in this backend.
        epoch: u64,
    },
    /// Store reachable and reports an active latched kill mode at `epoch`.
    Latched {
        /// Active kill mode (`HaltNewEntries`, `CancelAll`, or `FlattenAll`).
        mode: KillMode,
        /// Monotonic latch epoch stored in this backend.
        epoch: u64,
    },
    /// Store unreachable, timed out, or failed integrity check.
    Unreachable,
}

/// Alert severity tag emitted when boot quorum fails closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuorumAlertLevel {
    /// Clean boot — no alert needed.
    None,
    /// Store divergence or single-store degradation (`Alerting P1`).
    P1Degraded,
    /// Dual outage, active latch, or un-reconciled positions (`Alerting P0`).
    P0Critical,
}

/// Final boot decision computed from the 9-cell `(Postgres × Valkey)` matrix + reconciliation state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BootQuorumVerdict {
    /// Both stores report `Clear` at identical `epoch` AND broker reconciliation is clean.
    Armed {
        /// Verified matching latch epoch.
        epoch: u64,
    },
    /// Fail-closed halt/cancel/flatten with mandatory operator alert.
    KilledFailClosed {
        /// Strictest effective fail-closed mode (`>= HaltNewEntries`).
        mode: KillMode,
        /// Alert severity level for alerting.
        alert: QuorumAlertLevel,
        /// Deterministic diagnostic reason code.
        reason: &'static str,
    },
}

const fn max_kill_mode(a: KillMode, b: KillMode) -> KillMode {
    if (a as u8) >= (b as u8) { a } else { b }
}

const fn at_least_halt(mode: KillMode) -> KillMode {
    if (mode as u8) < (KillMode::HaltNewEntries as u8) {
        KillMode::HaltNewEntries
    } else {
        mode
    }
}

/// Evaluate the exhaustive 9-cell Valkey × PostgreSQL fail-closed boot quorum truth table
///.
///
/// Only Cell 1 (`Clear(ep_pg)` + `Clear(ep_vk)` with `ep_pg == ep_vk` AND `recon_clean == true`)
/// returns [`BootQuorumVerdict::Armed`]. Every other cell fails closed with zero silent armed
/// fallbacks.
#[must_use]
pub const fn evaluate_boot_quorum(
    postgres: StoreKillState,
    valkey: StoreKillState,
    recon_clean: bool,
) -> BootQuorumVerdict {
    match (postgres, valkey) {
        // Cell 1: CLEAR + CLEAR
        (StoreKillState::Clear { epoch: ep_pg }, StoreKillState::Clear { epoch: ep_vk }) => {
            if ep_pg != ep_vk {
                BootQuorumVerdict::KilledFailClosed {
                    mode: KillMode::HaltNewEntries,
                    alert: QuorumAlertLevel::P0Critical,
                    reason: "QUORUM_EPOCH_MISMATCH",
                }
            } else if !recon_clean {
                BootQuorumVerdict::KilledFailClosed {
                    mode: KillMode::HaltNewEntries,
                    alert: QuorumAlertLevel::P0Critical,
                    reason: "RECONCILIATION_MISMATCH_FAIL_CLOSED",
                }
            } else {
                BootQuorumVerdict::Armed { epoch: ep_pg }
            }
        }
        // Cell 2: CLEAR + LATCHED
        (StoreKillState::Clear { .. }, StoreKillState::Latched { mode, .. }) => {
            BootQuorumVerdict::KilledFailClosed {
                mode: at_least_halt(mode),
                alert: QuorumAlertLevel::P0Critical,
                reason: "VALKEY_LATCHED_POSTGRES_CLEAR",
            }
        }
        // Cell 3: CLEAR + UNREACHABLE
        (StoreKillState::Clear { .. }, StoreKillState::Unreachable) => {
            BootQuorumVerdict::KilledFailClosed {
                mode: KillMode::HaltNewEntries,
                alert: QuorumAlertLevel::P1Degraded,
                reason: "VALKEY_UNREACHABLE_FAIL_CLOSED",
            }
        }
        // Cell 4: LATCHED + CLEAR
        (StoreKillState::Latched { mode, .. }, StoreKillState::Clear { .. }) => {
            BootQuorumVerdict::KilledFailClosed {
                mode: at_least_halt(mode),
                alert: QuorumAlertLevel::P0Critical,
                reason: "POSTGRES_LATCHED_VALKEY_CLEAR",
            }
        }
        // Cell 5: LATCHED + LATCHED
        (
            StoreKillState::Latched { mode: m_pg, .. },
            StoreKillState::Latched { mode: m_vk, .. },
        ) => BootQuorumVerdict::KilledFailClosed {
            mode: at_least_halt(max_kill_mode(m_pg, m_vk)),
            alert: QuorumAlertLevel::P0Critical,
            reason: "BOTH_STORES_LATCHED",
        },
        // Cell 6: LATCHED + UNREACHABLE
        (StoreKillState::Latched { mode, .. }, StoreKillState::Unreachable) => {
            BootQuorumVerdict::KilledFailClosed {
                mode: at_least_halt(mode),
                alert: QuorumAlertLevel::P0Critical,
                reason: "POSTGRES_LATCHED_VALKEY_UNREACHABLE",
            }
        }
        // Cell 7: UNREACHABLE + CLEAR
        (StoreKillState::Unreachable, StoreKillState::Clear { .. }) => {
            BootQuorumVerdict::KilledFailClosed {
                mode: KillMode::HaltNewEntries,
                alert: QuorumAlertLevel::P1Degraded,
                reason: "POSTGRES_UNREACHABLE_FAIL_CLOSED",
            }
        }
        // Cell 8: UNREACHABLE + LATCHED
        (StoreKillState::Unreachable, StoreKillState::Latched { mode, .. }) => {
            BootQuorumVerdict::KilledFailClosed {
                mode: at_least_halt(mode),
                alert: QuorumAlertLevel::P0Critical,
                reason: "POSTGRES_UNREACHABLE_VALKEY_LATCHED",
            }
        }
        // Cell 9: UNREACHABLE + UNREACHABLE
        (StoreKillState::Unreachable, StoreKillState::Unreachable) => {
            BootQuorumVerdict::KilledFailClosed {
                mode: KillMode::CancelAll,
                alert: QuorumAlertLevel::P0Critical,
                reason: "DUAL_STORE_UNREACHABLE_FAIL_CLOSED",
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exhaustive_nine_cell_boot_quorum_truth_table() {
        let states = [
            StoreKillState::Clear { epoch: 5 },
            StoreKillState::Latched {
                mode: KillMode::FlattenAll,
                epoch: 6,
            },
            StoreKillState::Unreachable,
        ];

        let mut armed_cells = 0_usize;
        let mut killed_cells = 0_usize;
        for pg in states {
            for vk in states {
                match evaluate_boot_quorum(pg, vk, true) {
                    BootQuorumVerdict::Armed { epoch } => {
                        armed_cells += 1;
                        assert_eq!(epoch, 5);
                        assert!(matches!(pg, StoreKillState::Clear { .. }));
                        assert!(matches!(vk, StoreKillState::Clear { .. }));
                    }
                    BootQuorumVerdict::KilledFailClosed { mode, .. } => {
                        killed_cells += 1;
                        assert!(mode >= KillMode::HaltNewEntries);
                    }
                }
            }
        }
        assert_eq!(armed_cells, 1);
        assert_eq!(killed_cells, 8);

        // Epoch mismatch between two Clear stores fails closed!
        assert!(matches!(
            evaluate_boot_quorum(
                StoreKillState::Clear { epoch: 5 },
                StoreKillState::Clear { epoch: 6 },
                true,
            ),
            BootQuorumVerdict::KilledFailClosed {
                reason: "QUORUM_EPOCH_MISMATCH",
                ..
            }
        ));

        // Dirty recon on Clear+Clear equal epoch fails closed!
        assert!(matches!(
            evaluate_boot_quorum(
                StoreKillState::Clear { epoch: 5 },
                StoreKillState::Clear { epoch: 5 },
                false,
            ),
            BootQuorumVerdict::KilledFailClosed {
                reason: "RECONCILIATION_MISMATCH_FAIL_CLOSED",
                ..
            }
        ));

        // Dual latched takes strictest max(pg, vk).
        assert_eq!(
            evaluate_boot_quorum(
                StoreKillState::Latched {
                    mode: KillMode::HaltNewEntries,
                    epoch: 2
                },
                StoreKillState::Latched {
                    mode: KillMode::FlattenAll,
                    epoch: 3
                },
                true,
            ),
            BootQuorumVerdict::KilledFailClosed {
                mode: KillMode::FlattenAll,
                alert: QuorumAlertLevel::P0Critical,
                reason: "BOTH_STORES_LATCHED",
            }
        );
    }
}
