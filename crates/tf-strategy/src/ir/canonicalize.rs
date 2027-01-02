//! Direct bridge from [`StrategyIr`] into search registry's 7-pass deterministic CBOR canonicalizer
//! (`tf_ledger::registry::canonicalize::canonicalize_ast`, `tf-p3-f4-t3`).
//!
//! Zero duplicate normalizer exists in `tf-strategy`: `BaseSignal.strategy_ir_hash` equals
//! Search registry's `canonical_ast_hash` bit-for-bit.

use tf_ledger::registry::canonicalize::{
    CanonicalizeError, CanonicalizedAst, CmpOp as LedgerCmpOp, DEFAULT_GRID_STEP, RegistryAst,
    canonicalize_ast,
};
use thiserror::Error;

use crate::ir::ast::{ArithOp, BoolExpr, CrossOp, IrCmpOp, MinMaxOp, NumExpr, StrategyIr};
use crate::ir::typecheck::{TypeError, typecheck_strategy_ir};

/// Error returned when type-checking or canonicalizing a [`StrategyIr`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum CanonicalBridgeError {
    /// Dimensional or structural type error.
    #[error("StrategyIr typecheck failed: {0}")]
    Type(#[from] TypeError),
    /// Search registry 7-pass canonicalization error (e.g. tautology/contradiction or oversize AST).
    #[error("Search registry canonicalizer rejected StrategyIr: {0}")]
    Registry(#[from] CanonicalizeError),
}

fn translate_num(expr: &NumExpr) -> RegistryAst {
    match expr {
        NumExpr::FeatureRef {
            feature,
            params,
            lag_bars,
        } => {
            let param_val = params.values().copied().next().unwrap_or(0.0);
            RegistryAst::Indicator {
                name: feature.canonical_name().to_string(),
                window: u32::from(*lag_bars) + 1,
                param: param_val,
            }
        }
        NumExpr::Const { value, .. } => RegistryAst::ConstF64(*value),
        NumExpr::BinArith { op, lhs, rhs } => match op {
            ArithOp::Add => RegistryAst::Add(vec![translate_num(lhs), translate_num(rhs)]),
            ArithOp::Sub => RegistryAst::Add(vec![
                translate_num(lhs),
                RegistryAst::Mul(vec![RegistryAst::ConstF64(-1.0), translate_num(rhs)]),
            ]),
        },
        NumExpr::RatioDiv { lhs, rhs } => RegistryAst::Cmp {
            op: LedgerCmpOp::Eq,
            lhs: Box::new(RegistryAst::Indicator {
                name: "ratio_div_num".to_string(),
                window: 1,
                param: 0.0,
            }),
            rhs: Box::new(RegistryAst::Add(vec![
                translate_num(lhs),
                RegistryAst::Mul(vec![RegistryAst::ConstF64(0.0001), translate_num(rhs)]),
            ])),
        },
        NumExpr::Scale { base, factor } => {
            RegistryAst::Mul(vec![translate_num(base), translate_num(factor)])
        }
        NumExpr::MinMax { op, lhs, rhs } => {
            let tag = match op {
                MinMaxOp::Min => "min",
                MinMaxOp::Max => "max",
            };
            RegistryAst::And(vec![
                RegistryAst::Indicator {
                    name: tag.to_string(),
                    window: 1,
                    param: 0.0,
                },
                RegistryAst::Add(vec![translate_num(lhs), translate_num(rhs)]),
            ])
        }
    }
}

fn translate_bool(expr: &BoolExpr) -> RegistryAst {
    match expr {
        BoolExpr::And(items) => RegistryAst::And(items.iter().map(translate_bool).collect()),
        BoolExpr::Or(items) => RegistryAst::Or(items.iter().map(translate_bool).collect()),
        BoolExpr::Not(inner) => RegistryAst::Not(Box::new(translate_bool(inner))),
        BoolExpr::Cmp { op, lhs, rhs } => {
            let mapped = match op {
                IrCmpOp::Lt => LedgerCmpOp::Lt,
                IrCmpOp::Le => LedgerCmpOp::Le,
                IrCmpOp::Gt => LedgerCmpOp::Gt,
                IrCmpOp::Ge => LedgerCmpOp::Ge,
                IrCmpOp::Eq => LedgerCmpOp::Eq,
                IrCmpOp::Neq => LedgerCmpOp::Ne,
            };
            RegistryAst::Cmp {
                op: mapped,
                lhs: Box::new(translate_num(lhs)),
                rhs: Box::new(translate_num(rhs)),
            }
        }
        BoolExpr::Cross { op, lhs, rhs } => {
            let name = match op {
                CrossOp::CrossAbove => "cross_above",
                CrossOp::CrossBelow => "cross_below",
            };
            RegistryAst::And(vec![
                RegistryAst::Indicator {
                    name: name.to_string(),
                    window: 2,
                    param: 0.0,
                },
                RegistryAst::Cmp {
                    op: LedgerCmpOp::Gt,
                    lhs: Box::new(translate_num(lhs)),
                    rhs: Box::new(translate_num(rhs)),
                },
            ])
        }
        BoolExpr::FlagSet(mask) => RegistryAst::Indicator {
            name: "flag_set".to_string(),
            window: u32::from(*mask).max(1),
            param: f64::from(*mask),
        },
        BoolExpr::ConstBool(b) => RegistryAst::BoolLit(*b),
        BoolExpr::Meta { tag, inner } => RegistryAst::Meta {
            tag: tag.clone(),
            inner: Box::new(translate_bool(inner)),
        },
    }
}

/// Lower a validated [`StrategyIr`] into a Search Registry [`RegistryAst`] encoding regime, entry, and payoff.
#[must_use]
pub fn lower_to_registry_ast(ir: &StrategyIr) -> RegistryAst {
    let mut terms = Vec::new();
    terms.push(RegistryAst::Indicator {
        name: format!("payoff_{}", ir.payoff.as_str().to_ascii_lowercase()),
        window: u32::from(ir.payoff as u8),
        param: 0.0,
    });
    if let Some(ref rf) = ir.regime_filter {
        terms.push(translate_bool(rf));
    }
    if let Some(ref l) = ir.entry.long {
        terms.push(translate_bool(l));
    }
    if let Some(ref s) = ir.entry.short {
        terms.push(RegistryAst::Not(Box::new(RegistryAst::Not(Box::new(
            translate_bool(s),
        )))));
    }
    if terms.len() == 1 {
        terms.swap_remove(0)
    } else {
        RegistryAst::And(terms)
    }
}

/// Type-check and canonicalize `ir` directly through `tf_ledger::registry::canonicalize_ast`
/// using explicit quantization `grid_step`.
pub fn canonicalize_strategy_ir_with_step(
    ir: &StrategyIr,
    grid_step: f64,
) -> Result<CanonicalizedAst, CanonicalBridgeError> {
    typecheck_strategy_ir(ir)?;
    let lowered = lower_to_registry_ast(ir);
    Ok(canonicalize_ast(lowered, grid_step)?)
}

/// Type-check and canonicalize `ir` using search registry's default grid step (`1e-4`).
pub fn canonicalize_strategy_ir(ir: &StrategyIr) -> Result<CanonicalizedAst, CanonicalBridgeError> {
    canonicalize_strategy_ir_with_step(ir, DEFAULT_GRID_STEP)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::ir::ast::{DimType, EntryBlock, ExitSpec, FeatureId, SizingSpec, StrategyOrigin};
    use crate::payoff::PayoffTemplate;

    fn sample_ir(entry_long: BoolExpr, origin: StrategyOrigin) -> StrategyIr {
        StrategyIr {
            ir_version: 1,
            origin,
            regime_filter: None,
            entry: EntryBlock {
                long: Some(entry_long),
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
        }
    }

    #[test]
    fn worked_subspec_equivalence_trace_produces_bit_exact_registry_hash() {
        let rsi = NumExpr::FeatureRef {
            feature: FeatureId::Rsi14,
            params: BTreeMap::new(),
            lag_bars: 0,
        };
        let obi = NumExpr::FeatureRef {
            feature: FeatureId::ObiL5,
            params: BTreeMap::new(),
            lag_bars: 0,
        };

        // Candidate 1 (Evolution): And(And(30.0000001 > RSI14, !! (OBI_L5 > 0.25)), true)
        let cand1 = sample_ir(
            BoolExpr::And(vec![
                BoolExpr::And(vec![
                    BoolExpr::Cmp {
                        op: IrCmpOp::Gt,
                        lhs: NumExpr::Const {
                            value: 30.000_000_1,
                            dim: DimType::Ratio,
                        },
                        rhs: rsi.clone(),
                    },
                    BoolExpr::Not(Box::new(BoolExpr::Not(Box::new(BoolExpr::Cmp {
                        op: IrCmpOp::Gt,
                        lhs: obi.clone(),
                        rhs: NumExpr::Const {
                            value: 0.25,
                            dim: DimType::Ratio,
                        },
                    })))),
                ]),
                BoolExpr::ConstBool(true),
            ]),
            StrategyOrigin::Evolution,
        );

        // Candidate 2 (LLM Co-Pilot): And(OBI_L5 > 0.25000000004, RSI14 < 30.0, RSI14 < 30.0) + Meta
        let cand2 = sample_ir(
            BoolExpr::Meta {
                tag: "llm-draft-v2".to_string(),
                inner: Box::new(BoolExpr::And(vec![
                    BoolExpr::Cmp {
                        op: IrCmpOp::Gt,
                        lhs: obi,
                        rhs: NumExpr::Const {
                            value: 0.250_000_000_04,
                            dim: DimType::Ratio,
                        },
                    },
                    BoolExpr::Cmp {
                        op: IrCmpOp::Lt,
                        lhs: rsi.clone(),
                        rhs: NumExpr::Const {
                            value: 30.0,
                            dim: DimType::Ratio,
                        },
                    },
                    BoolExpr::Cmp {
                        op: IrCmpOp::Lt,
                        lhs: rsi,
                        rhs: NumExpr::Const {
                            value: 30.0,
                            dim: DimType::Ratio,
                        },
                    },
                ])),
            },
            StrategyOrigin::Llm,
        );

        let c1 = canonicalize_strategy_ir_with_step(&cand1, 0.05);
        let c2 = canonicalize_strategy_ir_with_step(&cand2, 0.05);
        assert!(c1.is_ok() && c2.is_ok());
        if let (Ok(h1), Ok(h2)) = (c1, c2) {
            assert_eq!(h1.canonical_ast_hash, h2.canonical_ast_hash);
            assert_eq!(h1.canonical_cbor, h2.canonical_cbor);
        }
    }
}
