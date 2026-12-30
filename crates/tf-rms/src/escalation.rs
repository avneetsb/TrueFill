//! Intraday escalation hysteresis FSM (`75%/68%` Warn, `90%` Block, `98%` AutoFlatten, `tf-p2-f2-t5`).

use serde::{Deserialize, Serialize};

/// Utilization/loss percentage (bps) entering Warning state (`75%`).
pub const ESCALATION_WARN_ENTER_BPS: u32 = 7_500;
/// Utilization/loss percentage (bps) clearing Warning state (`68%` hysteresis preventing flap).
pub const ESCALATION_WARN_EXIT_BPS: u32 = 6_800;
/// Utilization/loss percentage (bps) blocking new entries (`90%`).
pub const ESCALATION_BLOCK_ENTER_BPS: u32 = 9_000;
/// Utilization/loss percentage (bps) triggering mandatory emergency auto-flatten (`98%`).
pub const ESCALATION_FLATTEN_ENTER_BPS: u32 = 9_800;

/// Intraday risk escalation state with hysteresis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EscalationState {
    /// Normal operation (`< 75%`).
    #[default]
    Normal,
    /// Warning zone (`75%..90%`, clears strictly below `68%`).
    Warn,
    /// New entries blocked (`90%..98%`, exits still permitted).
    BlockNewEntries,
    /// Emergency auto-flatten active (`>= 98%`).
    AutoFlatten,
}

/// Stateful hysteresis evaluator for intraday margin/loss ratio (`0..=10_000+` bps).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EscalationFsm {
    /// Current state.
    pub state: EscalationState,
}

impl EscalationFsm {
    /// Advance FSM with latest `utilization_bps`, preserving hysteresis on recovery.
    pub fn update(&mut self, utilization_bps: u32) -> EscalationState {
        if utilization_bps >= ESCALATION_FLATTEN_ENTER_BPS {
            self.state = EscalationState::AutoFlatten;
            return self.state;
        }
        if utilization_bps >= ESCALATION_BLOCK_ENTER_BPS {
            if self.state != EscalationState::AutoFlatten {
                self.state = EscalationState::BlockNewEntries;
            }
            return self.state;
        }
        match self.state {
            EscalationState::Normal => {
                if utilization_bps >= ESCALATION_WARN_ENTER_BPS {
                    self.state = EscalationState::Warn;
                }
            }
            EscalationState::Warn => {
                if utilization_bps < ESCALATION_WARN_EXIT_BPS {
                    self.state = EscalationState::Normal;
                }
            }
            EscalationState::BlockNewEntries => {
                if utilization_bps < ESCALATION_WARN_EXIT_BPS {
                    self.state = EscalationState::Normal;
                } else if utilization_bps < ESCALATION_WARN_ENTER_BPS {
                    self.state = EscalationState::Warn;
                }
            }
            EscalationState::AutoFlatten => {
                // Latch AutoFlatten until explicit operator/EOD reset.
            }
        }
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hysteresis_prevents_warn_flapping_and_latches_auto_flatten() {
        let mut fsm = EscalationFsm::default();
        assert_eq!(fsm.update(7_400), EscalationState::Normal);
        assert_eq!(fsm.update(7_500), EscalationState::Warn);
        // 70% stays Warn due to 68% hysteresis floor!
        assert_eq!(fsm.update(7_000), EscalationState::Warn);
        assert_eq!(fsm.update(6_799), EscalationState::Normal);
        assert_eq!(fsm.update(9_100), EscalationState::BlockNewEntries);
        assert_eq!(fsm.update(9_800), EscalationState::AutoFlatten);
        // AutoFlatten remains latched until explicit reset.
        assert_eq!(fsm.update(1_000), EscalationState::AutoFlatten);
    }
}
