//! Formal typed `StrategyIr` EBNF AST (`tf-p3-f4-t3`, `ADR-C04-01`, `SUB-C04 §2.1`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::features::slots;
use crate::payoff::PayoffTemplate;

/// Default maximum AST node count (`c04.ast.max_nodes`).
pub const DEFAULT_MAX_AST_NODES: usize = 24;
/// Hard database ceiling matching `m0014` `CHECK (ast_node_count BETWEEN 1 AND 40)`.
pub const HARD_MAX_AST_NODES: usize = 40;
/// Maximum entry predicates allowed in `EntryBlock`.
pub const MAX_ENTRY_PREDICATES: usize = 6;
/// Maximum causal lag bars (`LagBars := 0 | 1 | 2 | 3 | 4 | 5`).
pub const MAX_LAG_BARS: u8 = 5;

/// Physical/logical dimension enforced by [`crate::ir::typecheck`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DimType {
    /// INR price / price-scaled band / ATR.
    Price,
    /// Dimensionless ratio, percentage, z-score, RSI, OBI, Delta/Gamma/Vega.
    Ratio,
    /// Basis points (`1e-4`).
    Bps,
    /// Annualized volatility / skew / term-structure / VRP.
    Vol,
    /// Discrete count / direction / pattern event flag (`-2..+2`, days, depth delta).
    Count,
    /// Boolean predicate expression.
    Bool,
}

/// Cataloged causal feature identifier mapped 1:1 to a slot in [`crate::features::FeatureFrame`]
/// and an immutable [`DimType`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FeatureId {
    /// Close price (`Price`).
    Close,
    /// `EMA(20)` (`Price`).
    Ema20,
    /// `EMA(50)` (`Price`).
    Ema50,
    /// `RSI(14)` (`Ratio`).
    Rsi14,
    /// `ATR(14)` (`Price`).
    Atr14,
    /// `SuperTrend` active band (`Price`).
    SuperTrendBand,
    /// `SuperTrend` direction (`Count`).
    SuperTrendDir,
    /// Session `AnchoredVWAP` (`Price`).
    AnchoredVwap,
    /// Bollinger `%B` (`Ratio`).
    BbPctB,
    /// Bollinger width bps (`Bps`).
    BbWidthBps,
    /// Keltner upper band (`Price`).
    KeltnerUpper,
    /// Keltner lower band (`Price`).
    KeltnerLower,
    /// Wilder `ADX(14)` (`Ratio`).
    Adx14,
    /// Confirmed Swing High (`Price`).
    LastSwingHigh,
    /// Confirmed Swing Low (`Price`).
    LastSwingLow,
    /// RANSAC trendline slope bps/bar (`Bps`).
    RansacSlopeBps,
    /// RANSAC distance in ATR units (`Ratio`).
    RansacDistAtr,
    /// Indian 15m ORB high (`Price`).
    OrbHigh,
    /// Indian 15m ORB low (`Price`).
    OrbLow,
    /// CPR pivot (`Price`).
    CprPivot,
    /// CPR width bps (`Bps`).
    CprWidthBps,
    /// FII net futures OI 60d z-score (`Ratio`).
    FiiNetFutOiZ60,
    /// FII/DII cash net ratio (`Ratio`).
    FiiDiiCashNetRatio,
    /// Sector 20d relative strength (`Ratio`).
    SectorRs20d,
    /// Days to earnings (`Count`).
    DaysToEarnings,
    /// L1 order-book imbalance (`Ratio`).
    ObiL1,
    /// Exponentially decayed L1..L5 OBI (`Ratio`).
    ObiL5,
    /// Micro-price skew bps (`Bps`).
    MicroSkewBps,
    /// Bid-ask spread bps (`Bps`).
    SpreadBps,
    /// Rolling 60-tick spread z-score (`Ratio`).
    ZSpread,
    /// Rolling 20-tick L5 depth delta (`Count`).
    DepthDelta,
    /// Normalized session CVD (`Ratio`).
    CvdNorm,
    /// Aggressive L5 sweep flag (`Count`).
    SweepFlag,
    /// Front ATM IV bps (`Bps`).
    IvBps,
    /// IV Rank `[0..100]` (`Ratio`).
    Ivr,
    /// 25-delta Put-Call skew (`Vol`).
    Skew25d,
    /// Term-structure slope (`Vol`).
    TsSlope,
    /// Black-76 ATM call Delta (`Ratio`).
    Delta,
    /// Volatility Risk Premium (`Vol`).
    Vrp,
}

impl FeatureId {
    /// Physical dimension of this causal feature (`SUB-C04 §1`).
    #[must_use]
    pub const fn dim(self) -> DimType {
        match self {
            Self::Close
            | Self::Ema20
            | Self::Ema50
            | Self::Atr14
            | Self::SuperTrendBand
            | Self::AnchoredVwap
            | Self::KeltnerUpper
            | Self::KeltnerLower
            | Self::LastSwingHigh
            | Self::LastSwingLow
            | Self::OrbHigh
            | Self::OrbLow
            | Self::CprPivot => DimType::Price,

            Self::Rsi14
            | Self::BbPctB
            | Self::Adx14
            | Self::RansacDistAtr
            | Self::FiiNetFutOiZ60
            | Self::FiiDiiCashNetRatio
            | Self::SectorRs20d
            | Self::ObiL1
            | Self::ObiL5
            | Self::ZSpread
            | Self::CvdNorm
            | Self::Ivr
            | Self::Delta => DimType::Ratio,

            Self::BbWidthBps
            | Self::RansacSlopeBps
            | Self::CprWidthBps
            | Self::MicroSkewBps
            | Self::SpreadBps
            | Self::IvBps => DimType::Bps,

            Self::Skew25d | Self::TsSlope | Self::Vrp => DimType::Vol,

            Self::SuperTrendDir | Self::DaysToEarnings | Self::DepthDelta | Self::SweepFlag => {
                DimType::Count
            }
        }
    }

    /// Canonical slot index in [`crate::features::FeatureFrame`].
    #[must_use]
    pub const fn slot_idx(self) -> usize {
        match self {
            Self::Close => slots::CLOSE,
            Self::Ema20 => slots::EMA_20,
            Self::Ema50 => slots::EMA_50,
            Self::Rsi14 => slots::RSI_14,
            Self::Atr14 => slots::ATR_14,
            Self::SuperTrendBand => slots::SUPERTREND_BAND,
            Self::SuperTrendDir => slots::SUPERTREND_DIR,
            Self::AnchoredVwap => slots::ANCHORED_VWAP,
            Self::BbPctB => slots::BB_PCT_B,
            Self::BbWidthBps => slots::BB_WIDTH_BPS,
            Self::KeltnerUpper => slots::KELTNER_UPPER,
            Self::KeltnerLower => slots::KELTNER_LOWER,
            Self::Adx14 => slots::ADX_14,
            Self::LastSwingHigh => slots::LAST_SWING_HIGH,
            Self::LastSwingLow => slots::LAST_SWING_LOW,
            Self::RansacSlopeBps => slots::RANSAC_SLOPE_BPS,
            Self::RansacDistAtr => slots::RANSAC_DIST_ATR,
            Self::OrbHigh => slots::ORB_HIGH,
            Self::OrbLow => slots::ORB_LOW,
            Self::CprPivot => slots::CPR_PIVOT,
            Self::CprWidthBps => slots::CPR_WIDTH_BPS,
            Self::FiiNetFutOiZ60 => slots::FII_NET_FUT_OI_Z60,
            Self::FiiDiiCashNetRatio => slots::FII_DII_CASH_NET_RATIO,
            Self::SectorRs20d => slots::SECTOR_RS_20D,
            Self::DaysToEarnings => slots::DAYS_TO_EARNINGS,
            Self::ObiL1 => slots::OBI_L1,
            Self::ObiL5 => slots::OBI_L5,
            Self::MicroSkewBps => slots::MICRO_SKEW_BPS,
            Self::SpreadBps => slots::SPREAD_BPS,
            Self::ZSpread => slots::Z_SPREAD,
            Self::DepthDelta => slots::DEPTH_DELTA,
            Self::CvdNorm => slots::CVD_NORM,
            Self::SweepFlag => slots::SWEEP_FLAG,
            Self::IvBps => slots::IV_BPS,
            Self::Ivr => slots::IVR,
            Self::Skew25d => slots::SKEW_25D,
            Self::TsSlope => slots::TS_SLOPE,
            Self::Delta => slots::DELTA,
            Self::Vrp => slots::VRP,
        }
    }

    /// Stable lowercase indicator name for C14 canonicalization.
    #[must_use]
    pub const fn canonical_name(self) -> &'static str {
        match self {
            Self::Close => "close",
            Self::Ema20 => "ema_20",
            Self::Ema50 => "ema_50",
            Self::Rsi14 => "rsi_14",
            Self::Atr14 => "atr_14",
            Self::SuperTrendBand => "supertrend_band",
            Self::SuperTrendDir => "supertrend_dir",
            Self::AnchoredVwap => "anchored_vwap",
            Self::BbPctB => "bb_pct_b",
            Self::BbWidthBps => "bb_width_bps",
            Self::KeltnerUpper => "keltner_upper",
            Self::KeltnerLower => "keltner_lower",
            Self::Adx14 => "adx_14",
            Self::LastSwingHigh => "last_swing_high",
            Self::LastSwingLow => "last_swing_low",
            Self::RansacSlopeBps => "ransac_slope_bps",
            Self::RansacDistAtr => "ransac_dist_atr",
            Self::OrbHigh => "orb_high",
            Self::OrbLow => "orb_low",
            Self::CprPivot => "cpr_pivot",
            Self::CprWidthBps => "cpr_width_bps",
            Self::FiiNetFutOiZ60 => "fii_net_fut_oi_z60",
            Self::FiiDiiCashNetRatio => "fii_dii_cash_net_ratio",
            Self::SectorRs20d => "sector_rs_20d",
            Self::DaysToEarnings => "days_to_earnings",
            Self::ObiL1 => "obi_l1",
            Self::ObiL5 => "obi_l5",
            Self::MicroSkewBps => "micro_skew_bps",
            Self::SpreadBps => "spread_bps",
            Self::ZSpread => "z_spread",
            Self::DepthDelta => "depth_delta",
            Self::CvdNorm => "cvd_norm",
            Self::SweepFlag => "sweep_flag",
            Self::IvBps => "iv_bps",
            Self::Ivr => "ivr",
            Self::Skew25d => "skew_25d",
            Self::TsSlope => "ts_slope",
            Self::Delta => "delta",
            Self::Vrp => "vrp",
        }
    }
}

/// Comparison operator inside [`BoolExpr::Cmp`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IrCmpOp {
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
    /// `==`
    Eq,
    /// `!=`
    Neq,
}

/// Causal crossover operator (`a_{t-1} <= b_{t-1} && a_t > b_t`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CrossOp {
    /// `a` crossed strictly above `b` between `t-1` and `t`.
    CrossAbove,
    /// `a` crossed strictly below `b` between `t-1` and `t`.
    CrossBelow,
}

/// Same-dimension additive arithmetic operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ArithOp {
    /// `a + b`
    Add,
    /// `a - b`
    Sub,
}

/// Same-dimension min/max combinator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MinMaxOp {
    /// `min(a, b)`
    Min,
    /// `max(a, b)`
    Max,
}

/// Numeric AST expression carrying physical dimension `D != Bool`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum NumExpr {
    /// Reference to a cataloged causal feature at causal lag `0..=5` bars.
    FeatureRef {
        /// Catalog feature identifier.
        feature: FeatureId,
        /// Optional ordered parameter overrides (`BTreeMap` for determinism).
        #[serde(default)]
        params: BTreeMap<String, f64>,
        /// Strictly non-negative causal lag in bars (`0..=5`).
        #[serde(default)]
        lag_bars: u8,
    },
    /// Dimension-tagged finite numeric constant.
    Const {
        /// Finite scalar literal.
        value: f64,
        /// Declared physical dimension (must not be `DimType::Bool`).
        dim: DimType,
    },
    /// Same-dimension addition or subtraction (`Add`/`Sub`).
    BinArith {
        /// Operator.
        op: ArithOp,
        /// Left operand (`dim == D`).
        lhs: Box<NumExpr>,
        /// Right operand (`dim == D`).
        rhs: Box<NumExpr>,
    },
    /// Same-dimension division yielding `DimType::Ratio`.
    RatioDiv {
        /// Numerator (`dim == D`).
        lhs: Box<NumExpr>,
        /// Denominator (`dim == D`).
        rhs: Box<NumExpr>,
    },
    /// Scale a numeric quantity `D` by a dimensionless `DimType::Ratio`, yielding `D`.
    Scale {
        /// Base value (`dim == D`).
        base: Box<NumExpr>,
        /// Dimensionless multiplier (`dim == Ratio`).
        factor: Box<NumExpr>,
    },
    /// Same-dimension `min` or `max`.
    MinMax {
        /// Operator.
        op: MinMaxOp,
        /// Left operand (`dim == D`).
        lhs: Box<NumExpr>,
        /// Right operand (`dim == D`).
        rhs: Box<NumExpr>,
    },
}

/// Boolean predicate expression (`DimType::Bool`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum BoolExpr {
    /// Logical conjunction (`>= 2` children).
    And(Vec<BoolExpr>),
    /// Logical disjunction (`>= 2` children).
    Or(Vec<BoolExpr>),
    /// Logical negation.
    Not(Box<BoolExpr>),
    /// Same-dimension numeric comparison.
    Cmp {
        /// Comparison operator.
        op: IrCmpOp,
        /// Left numeric operand.
        lhs: NumExpr,
        /// Right numeric operand.
        rhs: NumExpr,
    },
    /// Causal 2-bar crossover between same-dimension numeric expressions.
    Cross {
        /// Crossover direction.
        op: CrossOp,
        /// Left numeric operand.
        lhs: NumExpr,
        /// Right numeric operand.
        rhs: NumExpr,
    },
    /// True iff `(event_flags & mask) == mask`.
    FlagSet(u16),
    /// Constant boolean literal (permitted only in `regime_filter`, stripped in canonicalization).
    ConstBool(bool),
    /// Non-semantic metadata wrapper stripped in Pass 7 canonicalization.
    Meta {
        /// Human-readable label/tag ignored by canonical identity.
        tag: String,
        /// Inner semantic predicate.
        inner: Box<BoolExpr>,
    },
}

/// Long and short entry predicate pair (`EntryBlock`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EntryBlock {
    /// Optional long entry condition.
    pub long: Option<BoolExpr>,
    /// Optional short entry condition.
    pub short: Option<BoolExpr>,
}

/// Position sizing parameters embedded inside [`StrategyIr`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SizingSpec {
    /// Risk budget per trade in basis points of allocated capital (`[10..=200]`).
    pub risk_per_trade_bps: u16,
    /// Maximum lots per entry tranche (`>= 1`).
    pub max_lots: u32,
}

/// Exit parameters embedded inside [`StrategyIr`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExitSpec {
    /// Stop-loss multiple of `ATR(14)` (`> 0.0`).
    pub stop_atr_mult: f64,
    /// Target take-profit multiple of `1R` (`> 0.0`).
    pub target_r_mult: f64,
    /// Maximum holding duration in bars (`>= 1`).
    pub max_hold_bars: u32,
}

/// Origin of a [`StrategyIr`] matching `m0014` `strategy_catalog.origin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StrategyOrigin {
    /// Discovered by C04 evolutionary search.
    Evolution,
    /// Proposed by optional local Ollama LLM co-pilot.
    Llm,
    /// Seeded or authored manually by the operator.
    Manual,
}

/// Complete typed, serializable `StrategyIr` (`ADR-C04-01`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrategyIr {
    /// Schema version (`1`).
    pub ir_version: u16,
    /// Origin (`EVOLUTION`, `LLM`, `MANUAL`).
    pub origin: StrategyOrigin,
    /// Optional top-level regime gate (`None` => always enabled).
    pub regime_filter: Option<BoolExpr>,
    /// Long / short entry predicate block.
    pub entry: EntryBlock,
    /// Target Indian market payoff template (Family 6).
    pub payoff: PayoffTemplate,
    /// Sizing specification.
    pub sizing: SizingSpec,
    /// Exit specification.
    pub exit: ExitSpec,
    /// Deterministic parameter map (`BTreeMap` only, `ARCH-01`).
    #[serde(default)]
    pub params: BTreeMap<String, f64>,
}

impl NumExpr {
    /// Count AST nodes recursively inside this numeric expression.
    #[must_use]
    pub fn node_count(&self) -> usize {
        match self {
            Self::FeatureRef { .. } | Self::Const { .. } => 1,
            Self::BinArith { lhs, rhs, .. }
            | Self::RatioDiv { lhs, rhs }
            | Self::MinMax { lhs, rhs, .. } => 1 + lhs.node_count() + rhs.node_count(),
            Self::Scale { base, factor } => 1 + base.node_count() + factor.node_count(),
        }
    }
}

impl BoolExpr {
    /// Count semantic AST nodes recursively (excluding transparent `Meta` wrappers).
    #[must_use]
    pub fn node_count(&self) -> usize {
        match self {
            Self::And(v) | Self::Or(v) => 1 + v.iter().map(Self::node_count).sum::<usize>(),
            Self::Not(inner) => 1 + inner.node_count(),
            Self::Cmp { lhs, rhs, .. } | Self::Cross { lhs, rhs, .. } => {
                1 + lhs.node_count() + rhs.node_count()
            }
            Self::FlagSet(_) | Self::ConstBool(_) => 1,
            Self::Meta { inner, .. } => inner.node_count(),
        }
    }

    /// Count leaf predicates (`Cmp`, `Cross`, `FlagSet`) inside this boolean tree.
    #[must_use]
    pub fn predicate_count(&self) -> usize {
        match self {
            Self::And(v) | Self::Or(v) => v.iter().map(Self::predicate_count).sum(),
            Self::Not(inner) | Self::Meta { inner, .. } => inner.predicate_count(),
            Self::Cmp { .. } | Self::Cross { .. } | Self::FlagSet(_) => 1,
            Self::ConstBool(_) => 0,
        }
    }
}

impl StrategyIr {
    /// Total semantic AST node count across `regime_filter` + `entry`.
    #[must_use]
    pub fn total_node_count(&self) -> usize {
        let rf = self.regime_filter.as_ref().map_or(0, BoolExpr::node_count);
        let l = self.entry.long.as_ref().map_or(0, BoolExpr::node_count);
        let s = self.entry.short.as_ref().map_or(0, BoolExpr::node_count);
        rf + l + s
    }

    /// Total entry predicate count across `entry.long` and `entry.short`.
    #[must_use]
    pub fn total_entry_predicates(&self) -> usize {
        let l = self
            .entry
            .long
            .as_ref()
            .map_or(0, BoolExpr::predicate_count);
        let s = self
            .entry
            .short
            .as_ref()
            .map_or(0, BoolExpr::predicate_count);
        l + s
    }
}
