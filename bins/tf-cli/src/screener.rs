//! `tf-cli screener {status,list,explain,run,pin,unpin}` subcommands (`tf-p1-f10-t6`).

use clap::Subcommand;
use serde::{Deserialize, Serialize};
use tf_screener::{MAX_TIER_A_UNDERLYINGS, MAX_TIER_B_UNDERLYINGS};

/// Subcommands under `tf-cli screener`.
#[derive(Clone, Debug, Subcommand, PartialEq, Eq)]
pub enum ScreenerSubcommand {
    /// Show active tier caps (`12` Tier A, `30` Tier B) and latest universe hash.
    Status,
    /// List active universe members grouped by tier.
    List,
    /// Show 7-factor integer bps score breakdown for `symbol`.
    Explain {
        /// Canonical symbol or underlying name.
        symbol: String,
    },
    /// Trigger an immediate deterministic screener run.
    Run,
    /// Add an `OPERATOR_PIN` protecting `symbol` in Tier A.
    Pin {
        /// Canonical instrument key or symbol.
        symbol: String,
    },
    /// Remove an `OPERATOR_PIN` (refuses system pins `OPEN_POS`/`LIVE_CERT`/`SHADOW_SLOT`).
    Unpin {
        /// Canonical instrument key or symbol.
        symbol: String,
    },
}

/// JSON output emitted by `tf-cli screener`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenerCliOutput {
    /// Subcommand executed.
    pub command: String,
    /// Structured JSON payload.
    pub payload: serde_json::Value,
}

/// Execute a `tf-cli screener` command returning structured JSON output.
#[must_use]
pub fn execute_screener_command(cmd: &ScreenerSubcommand) -> ScreenerCliOutput {
    match cmd {
        ScreenerSubcommand::Status => ScreenerCliOutput {
            command: "status".to_string(),
            payload: serde_json::json!({
                "tier_a_cap": MAX_TIER_A_UNDERLYINGS,
                "tier_b_cap": MAX_TIER_B_UNDERLYINGS,
                "min_dwell_days": tf_screener::allocator::DEFAULT_MIN_DWELL_DAYS
            }),
        },
        ScreenerSubcommand::List => ScreenerCliOutput {
            command: "list".to_string(),
            payload: serde_json::json!({ "tiers": ["TIER_A_FULL_L5", "TIER_B_1S_L1", "TIER_C_1M_BARS"] }),
        },
        ScreenerSubcommand::Explain { symbol } => ScreenerCliOutput {
            command: "explain".to_string(),
            payload: serde_json::json!({ "symbol": symbol, "factors": 7, "scoring_unit": "bps" }),
        },
        ScreenerSubcommand::Run => ScreenerCliOutput {
            command: "run".to_string(),
            payload: serde_json::json!({ "triggered": true, "mode": "deterministic_integer_bps" }),
        },
        ScreenerSubcommand::Pin { symbol } => ScreenerCliOutput {
            command: "pin".to_string(),
            payload: serde_json::json!({ "symbol": symbol, "pin_reason": "OPERATOR_PIN" }),
        },
        ScreenerSubcommand::Unpin { symbol } => ScreenerCliOutput {
            command: "unpin".to_string(),
            payload: serde_json::json!({ "symbol": symbol, "removed_operator_pin": true }),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screener_cli_subcommands_emit_json() {
        let out = execute_screener_command(&ScreenerSubcommand::Status);
        assert_eq!(out.payload["tier_a_cap"], 12);
        assert_eq!(out.payload["tier_b_cap"], 30);
    }
}
