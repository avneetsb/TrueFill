//! Formal dimensional unit-inference checker for [`StrategyIr`] (`tf-p3-f4-t3`, `SUB-C04 §2.2`).
//!
//! Guarantees `0` unit mismatches (`Price + Ratio`, `Price / Count`, `Scale(_, Price)`,
//! `RSI < ATR`, `CrossAbove(EMA, OBI)`), `0` negative/excessive lags, and `0` oversized ASTs
//! can ever reach canonicalization or VM execution.

use thiserror::Error;

use crate::ir::ast::{
    BoolExpr, DEFAULT_MAX_AST_NODES, DimType, HARD_MAX_AST_NODES, MAX_ENTRY_PREDICATES,
    MAX_LAG_BARS, NumExpr, StrategyIr,
};

/// Typed dimensional or structural compile error emitted by [`typecheck_strategy_ir`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum TypeError {
    /// Operand dimensions disagree (e.g. `Price + Ratio` or `RSI < ATR`).
    #[error("dimension mismatch in {op}: lhs={lhs:?}, rhs={rhs:?}")]
    DimensionMismatch {
        /// Construct name (`Add`, `Sub`, `RatioDiv`, `Cmp`, `Cross`, `MinMax`).
        op: &'static str,
        /// Left operand inferred dimension.
        lhs: DimType,
        /// Right operand inferred dimension.
        rhs: DimType,
    },
    /// `Scale` multiplier must have `DimType::Ratio`.
    #[error("Scale factor must have DimType::Ratio, got {got:?}")]
    ScaleFactorNotRatio {
        /// Observed factor dimension.
        got: DimType,
    },
    /// `DimType::Bool` is illegal inside a numeric expression or constant.
    #[error("DimType::Bool is forbidden inside numeric expression {op}")]
    BoolInNumeric {
        /// Construct name.
        op: &'static str,
    },
    /// Causal lag violated bounds (`> MAX_LAG_BARS`).
    #[error("causal lag_bars {lag} exceeds maximum {MAX_LAG_BARS}")]
    InvalidLag {
        /// Observed lag bars.
        lag: u8,
    },
    /// Non-finite floating-point literal (`NaN` or `±Inf`).
    #[error("non-finite floating-point literal in {context}")]
    NonFiniteLiteral {
        /// Context string.
        context: &'static str,
    },
    /// Empty or unary `And`/`Or` combinator.
    #[error("{op} requires at least 2 boolean operands, got {count}")]
    TooFewBoolOperands {
        /// Combinator name.
        op: &'static str,
        /// Observed child count.
        count: usize,
    },
    /// AST exceeded allowed node ceiling (`max_nodes`).
    #[error("AST node count {nodes} exceeds limit {limit}")]
    NodeBudgetExceeded {
        /// Observed semantic node count.
        nodes: usize,
        /// Enforced ceiling.
        limit: usize,
    },
    /// Entry predicate count exceeded `MAX_ENTRY_PREDICATES` (`6`).
    #[error("entry predicate count {predicates} exceeds limit {MAX_ENTRY_PREDICATES}")]
    PredicateBudgetExceeded {
        /// Observed entry predicate count.
        predicates: usize,
    },
    /// Strategy has neither a `long` nor a `short` entry predicate.
    #[error("entry block must specify at least one of long or short predicates")]
    EmptyEntryBlock,
    /// Invalid sizing or exit parameter.
    #[error("invalid strategy spec parameter: {0}")]
    InvalidSpec(&'static str),
}

/// Infer and verify the exact [`DimType`] of a [`NumExpr`] (`SUB-C04 §2.2`).
pub fn infer_num_dim(expr: &NumExpr) -> Result<DimType, TypeError> {
    match expr {
        NumExpr::FeatureRef {
            feature,
            params,
            lag_bars,
        } => {
            if *lag_bars > MAX_LAG_BARS {
                return Err(TypeError::InvalidLag { lag: *lag_bars });
            }
            for &val in params.values() {
                if !val.is_finite() {
                    return Err(TypeError::NonFiniteLiteral {
                        context: "FeatureRef.params",
                    });
                }
            }
            let dim = feature.dim();
            if dim == DimType::Bool {
                return Err(TypeError::BoolInNumeric { op: "FeatureRef" });
            }
            Ok(dim)
        }
        NumExpr::Const { value, dim } => {
            if !value.is_finite() {
                return Err(TypeError::NonFiniteLiteral { context: "Const" });
            }
            if *dim == DimType::Bool {
                return Err(TypeError::BoolInNumeric { op: "Const" });
            }
            Ok(*dim)
        }
        NumExpr::BinArith { lhs, rhs, .. } => {
            let dl = infer_num_dim(lhs)?;
            let dr = infer_num_dim(rhs)?;
            if dl != dr {
                return Err(TypeError::DimensionMismatch {
                    op: "BinArith",
                    lhs: dl,
                    rhs: dr,
                });
            }
            Ok(dl)
        }
        NumExpr::RatioDiv { lhs, rhs } => {
            let dl = infer_num_dim(lhs)?;
            let dr = infer_num_dim(rhs)?;
            if dl != dr {
                return Err(TypeError::DimensionMismatch {
                    op: "RatioDiv",
                    lhs: dl,
                    rhs: dr,
                });
            }
            Ok(DimType::Ratio)
        }
        NumExpr::Scale { base, factor } => {
            let db = infer_num_dim(base)?;
            let df = infer_num_dim(factor)?;
            if df != DimType::Ratio {
                return Err(TypeError::ScaleFactorNotRatio { got: df });
            }
            Ok(db)
        }
        NumExpr::MinMax { lhs, rhs, .. } => {
            let dl = infer_num_dim(lhs)?;
            let dr = infer_num_dim(rhs)?;
            if dl != dr {
                return Err(TypeError::DimensionMismatch {
                    op: "MinMax",
                    lhs: dl,
                    rhs: dr,
                });
            }
            Ok(dl)
        }
    }
}

/// Type-check a [`BoolExpr`] recursively (`SUB-C04 §2.2`).
pub fn typecheck_bool_expr(expr: &BoolExpr) -> Result<(), TypeError> {
    match expr {
        BoolExpr::And(children) => {
            if children.len() < 2 {
                return Err(TypeError::TooFewBoolOperands {
                    op: "And",
                    count: children.len(),
                });
            }
            for c in children {
                typecheck_bool_expr(c)?;
            }
            Ok(())
        }
        BoolExpr::Or(children) => {
            if children.len() < 2 {
                return Err(TypeError::TooFewBoolOperands {
                    op: "Or",
                    count: children.len(),
                });
            }
            for c in children {
                typecheck_bool_expr(c)?;
            }
            Ok(())
        }
        BoolExpr::Not(inner) | BoolExpr::Meta { inner, .. } => typecheck_bool_expr(inner),
        BoolExpr::Cmp { lhs, rhs, .. } => {
            let dl = infer_num_dim(lhs)?;
            let dr = infer_num_dim(rhs)?;
            if dl != dr {
                return Err(TypeError::DimensionMismatch {
                    op: "Cmp",
                    lhs: dl,
                    rhs: dr,
                });
            }
            Ok(())
        }
        BoolExpr::Cross { lhs, rhs, .. } => {
            let dl = infer_num_dim(lhs)?;
            let dr = infer_num_dim(rhs)?;
            if dl != dr {
                return Err(TypeError::DimensionMismatch {
                    op: "Cross",
                    lhs: dl,
                    rhs: dr,
                });
            }
            Ok(())
        }
        BoolExpr::FlagSet(_) | BoolExpr::ConstBool(_) => Ok(()),
    }
}

/// Validate a full [`StrategyIr`] enforcing dimensional soundness, finite parameters,
/// and structural complexity bounds (`max_nodes <= 24` default, capped at `40`).
pub fn typecheck_strategy_ir_with_limit(
    ir: &StrategyIr,
    max_nodes: usize,
) -> Result<(), TypeError> {
    let limit = max_nodes.clamp(1, HARD_MAX_AST_NODES);
    if ir.entry.long.is_none() && ir.entry.short.is_none() {
        return Err(TypeError::EmptyEntryBlock);
    }
    let nodes = ir.total_node_count();
    if nodes == 0 || nodes > limit {
        return Err(TypeError::NodeBudgetExceeded { nodes, limit });
    }
    let preds = ir.total_entry_predicates();
    if preds == 0 || preds > MAX_ENTRY_PREDICATES {
        return Err(TypeError::PredicateBudgetExceeded { predicates: preds });
    }
    if ir.sizing.max_lots == 0 || ir.sizing.risk_per_trade_bps == 0 {
        return Err(TypeError::InvalidSpec(
            "sizing must have positive lots and risk",
        ));
    }
    if !ir.exit.stop_atr_mult.is_finite()
        || ir.exit.stop_atr_mult <= 0.0
        || !ir.exit.target_r_mult.is_finite()
        || ir.exit.target_r_mult <= 0.0
        || ir.exit.max_hold_bars == 0
    {
        return Err(TypeError::InvalidSpec(
            "exit parameters must be positive and finite",
        ));
    }
    for &v in ir.params.values() {
        if !v.is_finite() {
            return Err(TypeError::NonFiniteLiteral {
                context: "StrategyIr.params",
            });
        }
    }

    if let Some(ref rf) = ir.regime_filter {
        typecheck_bool_expr(rf)?;
    }
    if let Some(ref l) = ir.entry.long {
        typecheck_bool_expr(l)?;
    }
    if let Some(ref s) = ir.entry.short {
        typecheck_bool_expr(s)?;
    }
    Ok(())
}

/// Validate a [`StrategyIr`] with the default `max_nodes = 24` (`c04.ast.max_nodes`).
pub fn typecheck_strategy_ir(ir: &StrategyIr) -> Result<(), TypeError> {
    typecheck_strategy_ir_with_limit(ir, DEFAULT_MAX_AST_NODES)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use rand_chacha::ChaCha8Rng;
    use rand_chacha::rand_core::{Rng, SeedableRng};

    use super::*;
    use crate::ir::ast::{
        ArithOp, CrossOp, EntryBlock, ExitSpec, FeatureId, IrCmpOp, SizingSpec, StrategyOrigin,
    };
    use crate::payoff::PayoffTemplate;

    const DIMS: [DimType; 5] = [
        DimType::Price,
        DimType::Ratio,
        DimType::Bps,
        DimType::Vol,
        DimType::Count,
    ];

    fn feat(feature: FeatureId) -> NumExpr {
        NumExpr::FeatureRef {
            feature,
            params: BTreeMap::new(),
            lag_bars: 0,
        }
    }

    #[test]
    fn rejects_10000_random_invalid_asts_with_zero_false_accepts() {
        let mut rng = ChaCha8Rng::seed_from_u64(0xC040_7777);
        let mut accepted = 0usize;

        for case in 0..10_000usize {
            let d1_idx = (rng.next_u32() as usize) % DIMS.len();
            let d2_idx = (d1_idx + 1 + ((rng.next_u32() as usize) % (DIMS.len() - 1))) % DIMS.len();
            let d1 = DIMS[d1_idx];
            let d2 = DIMS[d2_idx];

            let invalid_expr = match case % 7 {
                // 0: Price + Ratio (or any two distinct dims in BinArith)
                0 => BoolExpr::Cmp {
                    op: IrCmpOp::Gt,
                    lhs: NumExpr::BinArith {
                        op: ArithOp::Add,
                        lhs: Box::new(NumExpr::Const {
                            value: 10.0,
                            dim: d1,
                        }),
                        rhs: Box::new(NumExpr::Const {
                            value: 5.0,
                            dim: d2,
                        }),
                    },
                    rhs: NumExpr::Const {
                        value: 1.0,
                        dim: d1,
                    },
                },
                // 1: Mismatched Cmp (e.g. RSI < ATR)
                1 => BoolExpr::Cmp {
                    op: IrCmpOp::Lt,
                    lhs: NumExpr::Const {
                        value: 30.0,
                        dim: d1,
                    },
                    rhs: NumExpr::Const {
                        value: 15.0,
                        dim: d2,
                    },
                },
                // 2: Mismatched Cross (e.g. CrossAbove(EMA, OBI))
                2 => BoolExpr::Cross {
                    op: CrossOp::CrossAbove,
                    lhs: feat(FeatureId::Ema20),
                    rhs: feat(FeatureId::ObiL5),
                },
                // 3: Scale by non-Ratio (e.g. Scale(ATR, Price))
                3 => BoolExpr::Cmp {
                    op: IrCmpOp::Gt,
                    lhs: NumExpr::Scale {
                        base: Box::new(feat(FeatureId::Atr14)),
                        factor: Box::new(feat(FeatureId::Close)),
                    },
                    rhs: feat(FeatureId::Atr14),
                },
                // 4: RatioDiv of mismatched dimensions
                4 => BoolExpr::Cmp {
                    op: IrCmpOp::Gt,
                    lhs: NumExpr::RatioDiv {
                        lhs: Box::new(NumExpr::Const {
                            value: 100.0,
                            dim: d1,
                        }),
                        rhs: Box::new(NumExpr::Const {
                            value: 2.0,
                            dim: d2,
                        }),
                    },
                    rhs: NumExpr::Const {
                        value: 1.0,
                        dim: DimType::Ratio,
                    },
                },
                // 5: Excessive lag_bars > 5
                5 => BoolExpr::Cmp {
                    op: IrCmpOp::Gt,
                    lhs: NumExpr::FeatureRef {
                        feature: FeatureId::Rsi14,
                        params: BTreeMap::new(),
                        lag_bars: 6 + ((rng.next_u32() % 20) as u8),
                    },
                    rhs: NumExpr::Const {
                        value: 50.0,
                        dim: DimType::Ratio,
                    },
                },
                // 6: Bool dimension inside Const or non-finite literal
                _ => {
                    if case % 2 == 0 {
                        BoolExpr::Cmp {
                            op: IrCmpOp::Eq,
                            lhs: NumExpr::Const {
                                value: 1.0,
                                dim: DimType::Bool,
                            },
                            rhs: NumExpr::Const {
                                value: 1.0,
                                dim: DimType::Bool,
                            },
                        }
                    } else {
                        BoolExpr::Cmp {
                            op: IrCmpOp::Gt,
                            lhs: feat(FeatureId::Rsi14),
                            rhs: NumExpr::Const {
                                value: f64::NAN,
                                dim: DimType::Ratio,
                            },
                        }
                    }
                }
            };

            let ir = StrategyIr {
                ir_version: 1,
                origin: StrategyOrigin::Evolution,
                regime_filter: None,
                entry: EntryBlock {
                    long: Some(invalid_expr),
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
            if typecheck_strategy_ir(&ir).is_ok() {
                accepted += 1;
            }
        }

        assert_eq!(
            accepted, 0,
            "expected 0 false accepts across 10,000 invalid ASTs"
        );
    }
}
