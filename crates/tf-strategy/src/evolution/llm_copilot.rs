//! Pure deterministic Ollama LLM co-pilot prompt builder & `max_repair_retries = 2`
//! dimensional-typecheck repair state machine (`tf-p3-f4-t4`, `ARCH-01` pure).
//!
//! `services/research-worker` drives [`CopilotRepairSession`] using `app_llm::LlmClient`
//! targeting local `truefill-ollama` (`--profile llm`, `$0`); when Ollama is disabled or
//! unreachable, callers fall back cleanly to pure evolutionary search.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ir::ast::{FeatureId, StrategyIr, StrategyOrigin};
use crate::ir::typecheck::typecheck_strategy_ir;
use crate::payoff::PayoffTemplate;

/// Maximum repair retries after an initial invalid JSON or `DimType` error (`discovery.llm.max_repair_retries`).
pub const MAX_LLM_REPAIR_RETRIES: usize = 2;

/// Request prompt built for the LLM hypothesis co-pilot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopilotPrompt {
    /// System prompt describing the strict JSON `StrategyIr` schema and `DimType` rules.
    pub system: String,
    /// User prompt listing admitted IC features, target payoff, and any prior compiler diagnostic.
    pub user: String,
    /// Zero-based attempt number (`0` = initial, `1..=2` = repair retries).
    pub attempt: usize,
}

/// Errors emitted when an LLM reply fails JSON decoding or dimensional type-checking.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum CopilotError {
    /// LLM returned malformed or non-`StrategyIr` JSON.
    #[error("JSON parse error: {0}")]
    InvalidJson(String),
    /// Parsed `StrategyIr` violated formal `DimType` or structural rules.
    #[error("StrategyIr typecheck error: {0}")]
    TypeViolation(String),
    /// Exceeded `MAX_LLM_REPAIR_RETRIES` (`2`) without obtaining a valid `StrategyIr`.
    #[error("LLM co-pilot exhausted {attempts} attempts; last error: {last_error}")]
    RetriesExhausted {
        /// Total attempts executed (`MAX_LLM_REPAIR_RETRIES + 1 = 3`).
        attempts: usize,
        /// Last compiler or parse diagnostic.
        last_error: String,
    },
    /// Upstream LLM provider unavailable (caller should fall back to pure evolutionary search).
    #[error("LLM provider unavailable: {0}")]
    ProviderUnavailable(String),
}

/// Pure synchronous responder interface allowing offline tests inside `tf-strategy` (`ARCH-01`).
pub trait CopilotResponder {
    /// Submit `prompt` and return raw assistant text or an availability error.
    fn respond(&mut self, prompt: &CopilotPrompt) -> Result<String, CopilotError>;
}

/// Build the initial deterministic co-pilot prompt constraining output strictly to `StrategyIr` JSON.
#[must_use]
pub fn build_initial_prompt(
    admitted_features: &[FeatureId],
    payoff: PayoffTemplate,
    regime_hint: &str,
) -> CopilotPrompt {
    let feat_names: Vec<&'static str> = admitted_features
        .iter()
        .map(|f| f.canonical_name())
        .collect();
    CopilotPrompt {
        system: "Emit ONLY a single valid JSON object matching TrueFill StrategyIr. Enforce strict DimType parity (Price with Price, Ratio with Ratio, Bps with Bps, Vol with Vol, Count with Count), lag_bars <= 5, ast_node_count <= 24, entry_predicates <= 6, and finite numbers only.".to_string(),
        user: format!(
            "Target payoff: {}. Regime: {}. Admitted causal features: [{}]. Return strictly JSON.",
            payoff.as_str(),
            regime_hint,
            feat_names.join(", ")
        ),
        attempt: 0,
    }
}

/// Build a follow-up repair prompt embedding the exact compiler or JSON diagnostic.
#[must_use]
pub fn build_repair_prompt(prev: &CopilotPrompt, diagnostic: &str) -> CopilotPrompt {
    CopilotPrompt {
        system: prev.system.clone(),
        user: format!(
            "{}\n\nPrevious candidate failed validation with exact diagnostic: `{diagnostic}`. Repair and emit strictly valid StrategyIr JSON.",
            prev.user
        ),
        attempt: prev.attempt + 1,
    }
}

/// Extract raw JSON object (stripping optional markdown fences) and validate via [`typecheck_strategy_ir`].
pub fn parse_and_validate_llm_reply(raw: &str) -> Result<StrategyIr, CopilotError> {
    let trimmed = raw.trim();
    let json_slice = if let Some(start) = trimmed.find('{')
        && let Some(end) = trimmed.rfind('}')
        && end >= start
    {
        &trimmed[start..=end]
    } else {
        trimmed
    };

    let mut ir: StrategyIr =
        serde_json::from_str(json_slice).map_err(|e| CopilotError::InvalidJson(e.to_string()))?;
    ir.origin = StrategyOrigin::Llm;
    typecheck_strategy_ir(&ir).map_err(|e| CopilotError::TypeViolation(e.to_string()))?;
    Ok(ir)
}

/// Run the bounded co-pilot synthesis + repair loop (`1` initial attempt + up to `max_repair_retries = 2`).
pub fn synthesize_with_repair<R: CopilotResponder>(
    responder: &mut R,
    admitted_features: &[FeatureId],
    payoff: PayoffTemplate,
    regime_hint: &str,
    max_repair_retries: usize,
) -> Result<(StrategyIr, usize), CopilotError> {
    let retries = max_repair_retries.min(MAX_LLM_REPAIR_RETRIES);
    let mut prompt = build_initial_prompt(admitted_features, payoff, regime_hint);
    let mut last_error = String::new();

    for attempt in 0..=retries {
        let reply = responder.respond(&prompt)?;
        match parse_and_validate_llm_reply(&reply) {
            Ok(ir) => return Ok((ir, attempt)),
            Err(err) => {
                last_error = err.to_string();
                prompt = build_repair_prompt(&prompt, &last_error);
            }
        }
    }

    Err(CopilotError::RetriesExhausted {
        attempts: retries + 1,
        last_error,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::ir::ast::{BoolExpr, DimType, EntryBlock, ExitSpec, IrCmpOp, NumExpr, SizingSpec};

    struct ScriptedResponder {
        replies: Vec<String>,
        calls: usize,
    }

    impl CopilotResponder for ScriptedResponder {
        fn respond(&mut self, _prompt: &CopilotPrompt) -> Result<String, CopilotError> {
            let idx = self.calls.min(self.replies.len().saturating_sub(1));
            self.calls += 1;
            Ok(self.replies[idx].clone())
        }
    }

    #[test]
    fn repairs_invalid_dimension_ir_within_two_retries_and_stamps_llm_origin() {
        let bad_ir = StrategyIr {
            ir_version: 1,
            origin: StrategyOrigin::Evolution,
            regime_filter: None,
            entry: EntryBlock {
                long: Some(BoolExpr::Cmp {
                    op: IrCmpOp::Lt,
                    lhs: NumExpr::FeatureRef {
                        feature: FeatureId::Rsi14,
                        params: BTreeMap::new(),
                        lag_bars: 0,
                    },
                    rhs: NumExpr::Const {
                        value: 30.0,
                        dim: DimType::Price, // DimensionMismatch!
                    },
                }),
                short: None,
            },
            payoff: PayoffTemplate::FutDirectional,
            sizing: SizingSpec {
                risk_per_trade_bps: 50,
                max_lots: 2,
            },
            exit: ExitSpec {
                stop_atr_mult: 1.5,
                target_r_mult: 2.5,
                max_hold_bars: 60,
            },
            params: BTreeMap::new(),
        };
        let mut good_ir = bad_ir.clone();
        good_ir.entry.long = Some(BoolExpr::Cmp {
            op: IrCmpOp::Lt,
            lhs: NumExpr::FeatureRef {
                feature: FeatureId::Rsi14,
                params: BTreeMap::new(),
                lag_bars: 0,
            },
            rhs: NumExpr::Const {
                value: 30.0,
                dim: DimType::Ratio,
            },
        });

        let bad_json = serde_json::to_string(&bad_ir).unwrap_or_default();
        let good_json = serde_json::to_string(&good_ir).unwrap_or_default();
        let mut responder = ScriptedResponder {
            replies: vec!["not json".to_string(), bad_json, good_json],
            calls: 0,
        };

        let res = synthesize_with_repair(
            &mut responder,
            &[FeatureId::Rsi14],
            PayoffTemplate::FutDirectional,
            "TRENDING",
            MAX_LLM_REPAIR_RETRIES,
        );
        assert!(res.is_ok());
        if let Ok((ir, repairs_used)) = res {
            assert_eq!(repairs_used, 2);
            assert_eq!(ir.origin, StrategyOrigin::Llm);
        }
        assert_eq!(responder.calls, 3);
    }
}
