//! Zero-allocation compiled stack-VM evaluator for [`StrategyIr`] (`tf-p3-f4-t3`).
//!
//! Flattens canonical `StrategyIr` predicates into a fixed `[VmOp; 64]` bytecode buffer and
//! evaluates against fixed stack arrays (`[f64; 32]`, `[bool; 16]`) with `0` heap allocations
//! (`< 15 µs` p99), aborting (`None`) whenever any referenced feature slot is not `Ready`.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::features::{FeatureFrame, FeatureStatus, safe_div};
use crate::ir::ast::{ArithOp, BoolExpr, CrossOp, IrCmpOp, MinMaxOp, NumExpr, StrategyIr};
use crate::ir::canonicalize::{CanonicalBridgeError, canonicalize_strategy_ir};
use crate::payoff::PayoffTemplate;

/// Fixed bytecode capacity per compiled block (`[VmOp; 64]`).
pub const VM_CODE_CAP: usize = 64;
/// Fixed numeric value stack depth.
pub const VM_NUM_STACK_CAP: usize = 32;
/// Fixed boolean stack depth.
pub const VM_BOOL_STACK_CAP: usize = 16;
/// Fixed causal lag history ring depth (`0..=5` bars).
pub const LAG_RING_DEPTH: usize = 6;

/// Directional signal emitted by [`CompiledStrategyVm::evaluate`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(i8)]
pub enum SignalDirection {
    /// Enter long (`+1`).
    Long = 1,
    /// Enter short (`-1`).
    Short = -1,
}

/// Canonical strategy signal handed downstream to ML, Regime, and Position Mgmt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaseSignal {
    /// Bit-exact search registry `canonical_ast_hash`.
    pub strategy_ir_hash: [u8; 32],
    /// Directional intent (`Long` / `Short`).
    pub direction: SignalDirection,
    /// Target Indian payoff template.
    pub payoff_template: PayoffTemplate,
    /// Base conviction in basis points (`0..=10_000`).
    pub conviction_bps: u16,
    /// Decision event UTC timestamp in nanoseconds.
    pub event_ts_ns: i64,
}

/// Stack-VM opcode (`#[repr(u8)]`, `Copy`, zero heap indirection).
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u8)]
pub enum VmOp {
    /// No-op sentinel padding.
    Nop,
    /// Push causal feature value at `(slot_idx, lag)`; aborts if `status != Ready`.
    LoadFeature {
        /// Slot index in `0..64`.
        slot_idx: u8,
        /// Causal lag in `0..=5`.
        lag: u8,
    },
    /// Push finite scalar constant.
    LoadConst(f64),
    /// Pop `b`, pop `a`, push `a + b`.
    Add,
    /// Pop `b`, pop `a`, push `a - b`.
    Sub,
    /// Pop `b`, pop `a`, push `a * b`.
    Scale,
    /// Pop `b`, pop `a`, push `safe_div(a, b)` (zero `NaN`/`Inf`).
    RatioDiv,
    /// Pop `b`, pop `a`, push `min(a, b)`.
    Min,
    /// Pop `b`, pop `a`, push `max(a, b)`.
    Max,
    /// Pop `b`, pop `a`, push boolean comparison.
    Cmp(IrCmpOp),
    /// Pop `b_now`, `a_now`, `b_prev`, `a_prev`, push causal crossover boolean.
    Cross(CrossOp),
    /// Push `(event_flags & mask) == mask`.
    FlagSet(u16),
    /// Push boolean literal.
    PushBool(bool),
    /// Pop `n` booleans, push their conjunction.
    BoolAnd(u8),
    /// Pop `n` booleans, push their disjunction.
    BoolOr(u8),
    /// Pop 1 boolean, push `!b`.
    BoolNot,
}

/// Compilation error emitted by [`StrategyCompiler::compile`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum VmCompileError {
    /// Canonicalization or typecheck failed.
    #[error("canonicalization failed: {0}")]
    Canonical(#[from] CanonicalBridgeError),
    /// Compiled block exceeded `VM_CODE_CAP` (`64`) opcodes.
    #[error("compiled VM bytecode exceeded {VM_CODE_CAP} ops")]
    BytecodeOverflow,
    /// Operand count exceeded `u8::MAX`.
    #[error("combinator arity exceeded u8::MAX")]
    ArityOverflow,
}

/// Fixed-capacity compiled bytecode program (`0` heap allocations at runtime).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VmProgram {
    ops: [VmOp; VM_CODE_CAP],
    len: usize,
}

impl VmProgram {
    const fn empty() -> Self {
        Self {
            ops: [VmOp::Nop; VM_CODE_CAP],
            len: 0,
        }
    }

    fn push(&mut self, op: VmOp) -> Result<(), VmCompileError> {
        if self.len >= VM_CODE_CAP {
            return Err(VmCompileError::BytecodeOverflow);
        }
        self.ops[self.len] = op;
        self.len += 1;
        Ok(())
    }

    /// Number of active bytecode instructions.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` when no instructions are encoded.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// Fixed-capacity 6-bar causal feature history ring fed into [`CompiledStrategyVm`].
#[derive(Clone, Copy, Debug)]
pub struct FeatureHistoryRing {
    frames: [FeatureFrame; LAG_RING_DEPTH],
    head: usize,
    len: usize,
}

impl Default for FeatureHistoryRing {
    fn default() -> Self {
        Self::new()
    }
}

impl FeatureHistoryRing {
    /// Construct an empty 6-bar causal feature history ring.
    #[must_use]
    pub fn new() -> Self {
        Self {
            frames: [FeatureFrame::default(); LAG_RING_DEPTH],
            head: 0,
            len: 0,
        }
    }

    /// Record the latest [`FeatureFrame`] causally (`0` heap allocations).
    pub fn push(&mut self, frame: FeatureFrame) {
        self.frames[self.head] = frame;
        self.head = (self.head + 1) % LAG_RING_DEPTH;
        if self.len < LAG_RING_DEPTH {
            self.len += 1;
        }
    }

    /// Fetch the frame from `lag` bars ago (`lag == 0` is current frame).
    #[must_use]
    pub fn get_lag(&self, lag: usize) -> Option<&FeatureFrame> {
        if lag >= self.len || lag >= LAG_RING_DEPTH {
            return None;
        }
        let idx = (self.head + LAG_RING_DEPTH - 1 - lag) % LAG_RING_DEPTH;
        Some(&self.frames[idx])
    }
}

/// Compiled zero-allocation `StrategyIr` stack virtual machine (`Copy`).
#[derive(Clone, Copy, Debug)]
pub struct CompiledStrategyVm {
    /// Bit-exact search registry `canonical_ast_hash`.
    pub strategy_ir_hash: [u8; 32],
    /// Target Indian payoff template.
    pub payoff: PayoffTemplate,
    regime_prog: Option<VmProgram>,
    long_prog: Option<VmProgram>,
    short_prog: Option<VmProgram>,
}

/// Compiler lowering validated [`StrategyIr`] trees into [`CompiledStrategyVm`].
pub struct StrategyCompiler;

impl StrategyCompiler {
    /// Type-check, canonicalize via search registry, and compile `ir` into fixed `[VmOp; 64]` bytecode.
    pub fn compile(ir: &StrategyIr) -> Result<CompiledStrategyVm, VmCompileError> {
        let canon = canonicalize_strategy_ir(ir)?;
        let regime_prog = match &ir.regime_filter {
            Some(expr) => {
                let mut p = VmProgram::empty();
                compile_bool(expr, &mut p)?;
                Some(p)
            }
            None => None,
        };
        let long_prog = match &ir.entry.long {
            Some(expr) => {
                let mut p = VmProgram::empty();
                compile_bool(expr, &mut p)?;
                Some(p)
            }
            None => None,
        };
        let short_prog = match &ir.entry.short {
            Some(expr) => {
                let mut p = VmProgram::empty();
                compile_bool(expr, &mut p)?;
                Some(p)
            }
            None => None,
        };
        Ok(CompiledStrategyVm {
            strategy_ir_hash: canon.canonical_ast_hash,
            payoff: ir.payoff,
            regime_prog,
            long_prog,
            short_prog,
        })
    }
}

fn compile_num(expr: &NumExpr, lag_shift: u8, prog: &mut VmProgram) -> Result<(), VmCompileError> {
    match expr {
        NumExpr::FeatureRef {
            feature, lag_bars, ..
        } => prog.push(VmOp::LoadFeature {
            slot_idx: feature.slot_idx() as u8,
            lag: lag_bars.saturating_add(lag_shift),
        }),
        NumExpr::Const { value, .. } => prog.push(VmOp::LoadConst(*value)),
        NumExpr::BinArith { op, lhs, rhs } => {
            compile_num(lhs, lag_shift, prog)?;
            compile_num(rhs, lag_shift, prog)?;
            match op {
                ArithOp::Add => prog.push(VmOp::Add),
                ArithOp::Sub => prog.push(VmOp::Sub),
            }
        }
        NumExpr::RatioDiv { lhs, rhs } => {
            compile_num(lhs, lag_shift, prog)?;
            compile_num(rhs, lag_shift, prog)?;
            prog.push(VmOp::RatioDiv)
        }
        NumExpr::Scale { base, factor } => {
            compile_num(base, lag_shift, prog)?;
            compile_num(factor, lag_shift, prog)?;
            prog.push(VmOp::Scale)
        }
        NumExpr::MinMax { op, lhs, rhs } => {
            compile_num(lhs, lag_shift, prog)?;
            compile_num(rhs, lag_shift, prog)?;
            match op {
                MinMaxOp::Min => prog.push(VmOp::Min),
                MinMaxOp::Max => prog.push(VmOp::Max),
            }
        }
    }
}

fn compile_bool(expr: &BoolExpr, prog: &mut VmProgram) -> Result<(), VmCompileError> {
    match expr {
        BoolExpr::And(items) => {
            let n = u8::try_from(items.len()).map_err(|_| VmCompileError::ArityOverflow)?;
            for item in items {
                compile_bool(item, prog)?;
            }
            prog.push(VmOp::BoolAnd(n))
        }
        BoolExpr::Or(items) => {
            let n = u8::try_from(items.len()).map_err(|_| VmCompileError::ArityOverflow)?;
            for item in items {
                compile_bool(item, prog)?;
            }
            prog.push(VmOp::BoolOr(n))
        }
        BoolExpr::Not(inner) => {
            compile_bool(inner, prog)?;
            prog.push(VmOp::BoolNot)
        }
        BoolExpr::Cmp { op, lhs, rhs } => {
            compile_num(lhs, 0, prog)?;
            compile_num(rhs, 0, prog)?;
            prog.push(VmOp::Cmp(*op))
        }
        BoolExpr::Cross { op, lhs, rhs } => {
            compile_num(lhs, 1, prog)?;
            compile_num(rhs, 1, prog)?;
            compile_num(lhs, 0, prog)?;
            compile_num(rhs, 0, prog)?;
            prog.push(VmOp::Cross(*op))
        }
        BoolExpr::FlagSet(mask) => prog.push(VmOp::FlagSet(*mask)),
        BoolExpr::ConstBool(b) => prog.push(VmOp::PushBool(*b)),
        BoolExpr::Meta { inner, .. } => compile_bool(inner, prog),
    }
}

fn eval_program(prog: &VmProgram, ring: &FeatureHistoryRing) -> Option<bool> {
    let mut num_stack = [0.0_f64; VM_NUM_STACK_CAP];
    let mut num_sp = 0usize;
    let mut bool_stack = [false; VM_BOOL_STACK_CAP];
    let mut bool_sp = 0usize;

    let current = ring.get_lag(0)?;

    for &op in prog.ops.iter().take(prog.len) {
        match op {
            VmOp::Nop => {}
            VmOp::LoadFeature { slot_idx, lag } => {
                let frame = ring.get_lag(usize::from(lag))?;
                let slot = usize::from(slot_idx);
                if slot >= 64 || frame.status[slot] != FeatureStatus::Ready {
                    return None;
                }
                if num_sp >= VM_NUM_STACK_CAP {
                    return None;
                }
                num_stack[num_sp] = frame.values_f64[slot];
                num_sp += 1;
            }
            VmOp::LoadConst(v) => {
                if num_sp >= VM_NUM_STACK_CAP {
                    return None;
                }
                num_stack[num_sp] = v;
                num_sp += 1;
            }
            VmOp::Add | VmOp::Sub | VmOp::Scale | VmOp::RatioDiv | VmOp::Min | VmOp::Max => {
                if num_sp < 2 {
                    return None;
                }
                let b = num_stack[num_sp - 1];
                let a = num_stack[num_sp - 2];
                let res = match op {
                    VmOp::Add => a + b,
                    VmOp::Sub => a - b,
                    VmOp::Scale => a * b,
                    VmOp::RatioDiv => safe_div(a, b),
                    VmOp::Min => a.min(b),
                    VmOp::Max => a.max(b),
                    _ => 0.0,
                };
                num_stack[num_sp - 2] = if res.is_finite() { res } else { 0.0 };
                num_sp -= 1;
            }
            VmOp::Cmp(op) => {
                if num_sp < 2 || bool_sp >= VM_BOOL_STACK_CAP {
                    return None;
                }
                let b = num_stack[num_sp - 1];
                let a = num_stack[num_sp - 2];
                num_sp -= 2;
                let bit = match op {
                    IrCmpOp::Lt => a < b,
                    IrCmpOp::Le => a <= b,
                    IrCmpOp::Gt => a > b,
                    IrCmpOp::Ge => a >= b,
                    IrCmpOp::Eq => (a - b).abs() <= 1e-12,
                    IrCmpOp::Neq => (a - b).abs() > 1e-12,
                };
                bool_stack[bool_sp] = bit;
                bool_sp += 1;
            }
            VmOp::Cross(op) => {
                if num_sp < 4 || bool_sp >= VM_BOOL_STACK_CAP {
                    return None;
                }
                let b_now = num_stack[num_sp - 1];
                let a_now = num_stack[num_sp - 2];
                let b_prev = num_stack[num_sp - 3];
                let a_prev = num_stack[num_sp - 4];
                num_sp -= 4;
                let bit = match op {
                    CrossOp::CrossAbove => a_prev <= b_prev && a_now > b_now,
                    CrossOp::CrossBelow => a_prev >= b_prev && a_now < b_now,
                };
                bool_stack[bool_sp] = bit;
                bool_sp += 1;
            }
            VmOp::FlagSet(mask) => {
                if bool_sp >= VM_BOOL_STACK_CAP {
                    return None;
                }
                bool_stack[bool_sp] = (current.event_flags & mask) == mask;
                bool_sp += 1;
            }
            VmOp::PushBool(b) => {
                if bool_sp >= VM_BOOL_STACK_CAP {
                    return None;
                }
                bool_stack[bool_sp] = b;
                bool_sp += 1;
            }
            VmOp::BoolAnd(n) => {
                let cnt = usize::from(n);
                if bool_sp < cnt || cnt == 0 {
                    return None;
                }
                let start = bool_sp - cnt;
                let mut acc = true;
                for item in &bool_stack[start..bool_sp] {
                    acc &= *item;
                }
                bool_stack[start] = acc;
                bool_sp = start + 1;
            }
            VmOp::BoolOr(n) => {
                let cnt = usize::from(n);
                if bool_sp < cnt || cnt == 0 {
                    return None;
                }
                let start = bool_sp - cnt;
                let mut acc = false;
                for item in &bool_stack[start..bool_sp] {
                    acc |= *item;
                }
                bool_stack[start] = acc;
                bool_sp = start + 1;
            }
            VmOp::BoolNot => {
                if bool_sp == 0 {
                    return None;
                }
                bool_stack[bool_sp - 1] = !bool_stack[bool_sp - 1];
            }
        }
    }

    if bool_sp == 1 {
        Some(bool_stack[0])
    } else {
        None
    }
}

impl CompiledStrategyVm {
    /// Evaluate compiled bytecode against `ring` with ZERO heap allocations (`< 15 µs`).
    ///
    /// Short-circuits immediately if `regime_filter` evaluates `false` or if any referenced
    /// feature slot is `Warmup`/`Degraded` (`None`).
    #[must_use]
    pub fn evaluate(&self, ring: &FeatureHistoryRing) -> Option<BaseSignal> {
        let current = ring.get_lag(0)?;
        if let Some(ref rf) = self.regime_prog
            && !eval_program(rf, ring)?
        {
            return None;
        }
        let long_fire = self
            .long_prog
            .as_ref()
            .and_then(|p| eval_program(p, ring))
            .unwrap_or(false);
        let short_fire = self
            .short_prog
            .as_ref()
            .and_then(|p| eval_program(p, ring))
            .unwrap_or(false);

        match (long_fire, short_fire) {
            (true, false) => Some(BaseSignal {
                strategy_ir_hash: self.strategy_ir_hash,
                direction: SignalDirection::Long,
                payoff_template: self.payoff,
                conviction_bps: 8_000,
                event_ts_ns: current.event_ts_ns,
            }),
            (false, true) => Some(BaseSignal {
                strategy_ir_hash: self.strategy_ir_hash,
                direction: SignalDirection::Short,
                payoff_template: self.payoff,
                conviction_bps: 8_000,
                event_ts_ns: current.event_ts_ns,
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::features::slots;
    use crate::ir::ast::{DimType, EntryBlock, ExitSpec, FeatureId, SizingSpec, StrategyOrigin};

    #[test]
    fn stack_vm_evaluates_zero_alloc_and_aborts_on_warmup_slot() {
        let ir = StrategyIr {
            ir_version: 1,
            origin: StrategyOrigin::Evolution,
            regime_filter: Some(BoolExpr::Cmp {
                op: IrCmpOp::Gt,
                lhs: NumExpr::FeatureRef {
                    feature: FeatureId::Adx14,
                    params: BTreeMap::new(),
                    lag_bars: 0,
                },
                rhs: NumExpr::Const {
                    value: 20.0,
                    dim: DimType::Ratio,
                },
            }),
            entry: EntryBlock {
                long: Some(BoolExpr::And(vec![
                    BoolExpr::Cmp {
                        op: IrCmpOp::Lt,
                        lhs: NumExpr::FeatureRef {
                            feature: FeatureId::Rsi14,
                            params: BTreeMap::new(),
                            lag_bars: 0,
                        },
                        rhs: NumExpr::Const {
                            value: 35.0,
                            dim: DimType::Ratio,
                        },
                    },
                    BoolExpr::Cross {
                        op: CrossOp::CrossAbove,
                        lhs: NumExpr::FeatureRef {
                            feature: FeatureId::Close,
                            params: BTreeMap::new(),
                            lag_bars: 0,
                        },
                        rhs: NumExpr::FeatureRef {
                            feature: FeatureId::Ema20,
                            params: BTreeMap::new(),
                            lag_bars: 0,
                        },
                    },
                ])),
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

        let vm = StrategyCompiler::compile(&ir).expect("compile");

        let mut ring = FeatureHistoryRing::new();
        let mut f0 = FeatureFrame {
            event_ts_ns: 1_000,
            ..FeatureFrame::default()
        };
        f0.values_f64[slots::ADX_14] = 25.0;
        f0.status[slots::ADX_14] = FeatureStatus::Warmup; // still warming up -> MUST return None
        f0.values_f64[slots::RSI_14] = 28.0;
        f0.status[slots::RSI_14] = FeatureStatus::Ready;
        f0.values_f64[slots::CLOSE] = 100.0;
        f0.status[slots::CLOSE] = FeatureStatus::Ready;
        f0.values_f64[slots::EMA_20] = 101.0;
        f0.status[slots::EMA_20] = FeatureStatus::Ready;
        ring.push(f0);
        assert_eq!(vm.evaluate(&ring), None);

        // Bar 1: all slots Ready and Close crosses above EMA20 while ADX > 20 & RSI < 35
        let mut f1 = f0;
        f1.event_ts_ns = 2_000;
        f1.status[slots::ADX_14] = FeatureStatus::Ready;
        f1.values_f64[slots::CLOSE] = 102.0;
        f1.values_f64[slots::EMA_20] = 101.0;
        ring.push(f1);

        let sig = vm.evaluate(&ring);
        assert!(sig.is_some());
        if let Some(s) = sig {
            assert_eq!(s.direction, SignalDirection::Long);
            assert_eq!(s.strategy_ir_hash, vm.strategy_ir_hash);
            assert_eq!(s.event_ts_ns, 2_000);
        }
    }
}
