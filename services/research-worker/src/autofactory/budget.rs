//! Nightly atomic trial, GPU-hour, and LLM-USD budget limiter (`tf-p4-f4-t3`, `FR-C17-02`).

use serde::{Deserialize, Serialize};

use super::config::AutoFactoryConfig;

/// Result returned when reserving budget for the next trial or LLM request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BudgetVerdict {
    /// Budget available; usage incremented cleanly.
    Allowed,
    /// Hard nightly budget reached -> transition cleanly to `BUDGET_REACHED` with `0` overruns.
    Reached(String),
}

/// Cumulative nightly resource consumption tracker (`autofactory_campaigns.spent_json`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BudgetTracker {
    /// Trials consumed tonight (`<= max_trials_per_night`).
    pub trials_used: u32,
    /// GPU compute hours consumed tonight (`<= max_gpu_hours`).
    pub gpu_hours_used: f64,
    /// Remote LLM USD consumed tonight (`<= max_llm_usd_per_day`, `$0.00` for local Splash/oMLX/Ollama).
    pub llm_usd_used: f64,
}

impl BudgetTracker {
    /// Atomically verify and debit one trial + GPU-hour delta + remote LLM USD cost with zero overrun.
    pub fn record_trial(
        &mut self,
        cfg: &AutoFactoryConfig,
        gpu_hours_delta: f64,
        llm_usd_delta: f64,
    ) -> BudgetVerdict {
        let next_trials = self.trials_used.saturating_add(1);
        if next_trials > cfg.max_trials_per_night {
            return BudgetVerdict::Reached(format!(
                "max_trials_per_night ({}) reached",
                cfg.max_trials_per_night
            ));
        }
        let next_gpu = self.gpu_hours_used + gpu_hours_delta.max(0.0);
        if next_gpu > f64::from(cfg.max_gpu_hours) + 1e-9 {
            return BudgetVerdict::Reached(format!(
                "max_gpu_hours ({:.2}) reached",
                cfg.max_gpu_hours
            ));
        }
        let next_llm = self.llm_usd_used + llm_usd_delta.max(0.0);
        if next_llm > cfg.max_llm_usd_per_day + 1e-9 {
            return BudgetVerdict::Reached(format!(
                "max_llm_usd_per_day (${:.2}) reached — paid remote LLM blocked",
                cfg.max_llm_usd_per_day
            ));
        }
        self.trials_used = next_trials;
        self.gpu_hours_used = next_gpu;
        self.llm_usd_used = next_llm;
        BudgetVerdict::Allowed
    }
}
