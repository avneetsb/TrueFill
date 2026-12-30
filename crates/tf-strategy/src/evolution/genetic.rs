//! Seeded `ChaCha8Rng` (`rand_chacha 0.10.1`) evolutionary typed-AST search with tournament
//! selection, `DimType`-safe crossover, 3-way mutation, linear parsimony (`lambda = 0.03`),
//! and provenance-weighted fitness (`tf-p3-f4-t4`, `SUB-C04 §3.2 & §4.6`).

use std::collections::BTreeMap;

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use tf_core::Provenance;

use crate::ir::ast::{
    BoolExpr, DEFAULT_MAX_AST_NODES, DimType, EntryBlock, ExitSpec, FeatureId, IrCmpOp, NumExpr,
    SizingSpec, StrategyIr, StrategyOrigin,
};
use crate::ir::typecheck::typecheck_strategy_ir;
use crate::payoff::PayoffTemplate;

/// Linear AST complexity parsimony penalty per semantic node (`SUB-C04 §4.2`).
pub const LAMBDA_NODE_PARSIMONY: f64 = 0.03;

/// Provenance reliability multiplier applied during evolutionary fitness scoring (`RFC-C04-01`).
#[must_use]
pub const fn provenance_weight(p: Provenance) -> f64 {
    match p {
        Provenance::LiveReal => 1.00,
        Provenance::HistReal => 0.95,
        Provenance::BackfillSynth => 0.60,
        Provenance::FullSynth => 0.25,
    }
}

/// Compute provenance-weighted, parsimony-penalized fitness (`SUB-C04 §4.6`).
///
/// `weighted_score = raw_sharpe * sum(mass_p * w_p) - 0.03 * ast_node_count`.
#[must_use]
pub fn provenance_parsimony_fitness(
    raw_sharpe: f64,
    provenance_shares: &[(Provenance, f64)],
    ast_node_count: usize,
) -> f64 {
    let total_mass: f64 = provenance_shares.iter().map(|(_, m)| m.max(0.0)).sum();
    let mult = if total_mass <= 1e-12 {
        0.0
    } else {
        let weighted: f64 = provenance_shares
            .iter()
            .map(|&(p, m)| m.max(0.0) * provenance_weight(p))
            .sum();
        weighted / total_mass
    };
    raw_sharpe * mult - LAMBDA_NODE_PARSIMONY * (ast_node_count as f64)
}

/// Evolutionary search hyperparameters (`SUB-C04 §3.2`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvolutionConfig {
    /// Deterministic PRNG seed derived from C14 run seed.
    pub seed: u64,
    /// Population size (`[50..=1_000]`).
    pub pop_size: usize,
    /// Tournament selection size (`[2..=15]`).
    pub tournament_k: usize,
    /// Elitism percentage (`5` = top `5%` copied verbatim).
    pub elitism_pct: usize,
    /// Subtree crossover probability (`0.70`).
    pub p_crossover: f64,
    /// 3-way mutation probability (`0.25`).
    pub p_mutation: f64,
}

impl Default for EvolutionConfig {
    fn default() -> Self {
        Self {
            seed: 20_261_230,
            pop_size: 200,
            tournament_k: 5,
            elitism_pct: 5,
            p_crossover: 0.70,
            p_mutation: 0.25,
        }
    }
}

/// Evaluated individual inside an evolutionary generation.
#[derive(Clone, Debug, PartialEq)]
pub struct ScoredCandidate {
    /// Validated `StrategyIr`.
    pub ir: StrategyIr,
    /// Provenance-weighted parsimony fitness.
    pub fitness: f64,
}

const RATIO_FEATURES: [FeatureId; 6] = [
    FeatureId::Rsi14,
    FeatureId::ObiL1,
    FeatureId::ObiL5,
    FeatureId::BbPctB,
    FeatureId::Adx14,
    FeatureId::CvdNorm,
];

fn next_f64_unit(rng: &mut ChaCha8Rng) -> f64 {
    (rng.next_u64() >> 11) as f64 * (1.0 / ((1_u64 << 53) as f64))
}

fn random_predicate(rng: &mut ChaCha8Rng, pool: &[FeatureId]) -> BoolExpr {
    let f = if pool.is_empty() {
        RATIO_FEATURES[(rng.next_u32() as usize) % RATIO_FEATURES.len()]
    } else {
        pool[(rng.next_u32() as usize) % pool.len()]
    };
    let op = if rng.next_u32().is_multiple_of(2) {
        IrCmpOp::Gt
    } else {
        IrCmpOp::Lt
    };
    let (lo, hi, step) = match f {
        FeatureId::Rsi14 | FeatureId::Adx14 | FeatureId::Ivr => (15.0, 85.0, 1.0),
        FeatureId::ObiL1 | FeatureId::ObiL5 | FeatureId::CvdNorm => (-0.80, 0.80, 0.05),
        FeatureId::BbPctB => (0.0, 1.0, 0.05),
        _ => (0.0, 100.0, 1.0),
    };
    let raw = lo + next_f64_unit(rng) * (hi - lo);
    let snapped = (raw / step).round() * step;
    BoolExpr::Cmp {
        op,
        lhs: NumExpr::FeatureRef {
            feature: f,
            params: BTreeMap::new(),
            lag_bars: 0,
        },
        rhs: NumExpr::Const {
            value: snapped,
            dim: f.dim(),
        },
    }
}

/// Generate a deterministic type-checked initial population of `pop_size` `StrategyIr` trees.
#[must_use]
pub fn seed_population(
    cfg: &EvolutionConfig,
    admitted_features: &[FeatureId],
    payoff: PayoffTemplate,
) -> Vec<StrategyIr> {
    let mut rng = ChaCha8Rng::seed_from_u64(cfg.seed);
    let pool: Vec<FeatureId> = admitted_features
        .iter()
        .copied()
        .filter(|f| f.dim() == DimType::Ratio)
        .collect();

    let mut pop = Vec::with_capacity(cfg.pop_size);
    for idx in 0..cfg.pop_size {
        let p1 = random_predicate(&mut rng, &pool);
        let p2 = random_predicate(&mut rng, &pool);
        let long = if idx % 3 == 0 {
            p1
        } else {
            BoolExpr::And(vec![p1, p2])
        };
        let mut params = BTreeMap::new();
        params.insert("seed_idx".to_string(), idx as f64);
        let ir = StrategyIr {
            ir_version: 1,
            origin: StrategyOrigin::Evolution,
            regime_filter: None,
            entry: EntryBlock {
                long: Some(long),
                short: None,
            },
            payoff,
            sizing: SizingSpec {
                risk_per_trade_bps: 50,
                max_lots: 2,
            },
            exit: ExitSpec {
                stop_atr_mult: 1.5,
                target_r_mult: 2.5,
                max_hold_bars: 60,
            },
            params,
        };
        if typecheck_strategy_ir(&ir).is_ok() {
            pop.push(ir);
        }
    }
    pop
}

/// Type-safe subtree crossover swapping boolean entry predicates while enforcing `<= 24` nodes.
#[must_use]
pub fn crossover_type_safe(a: &StrategyIr, b: &StrategyIr, rng: &mut ChaCha8Rng) -> StrategyIr {
    let mut child = a.clone();
    if let (Some(la), Some(lb)) = (&a.entry.long, &b.entry.long) {
        let combined = match (la, lb) {
            (BoolExpr::And(va), BoolExpr::And(vb)) if !va.is_empty() && !vb.is_empty() => {
                let ia = (rng.next_u32() as usize) % va.len();
                let ib = (rng.next_u32() as usize) % vb.len();
                BoolExpr::And(vec![va[ia].clone(), vb[ib].clone()])
            }
            _ => BoolExpr::And(vec![la.clone(), lb.clone()]),
        };
        child.entry.long = Some(combined);
    }
    if child.total_node_count() <= DEFAULT_MAX_AST_NODES && typecheck_strategy_ir(&child).is_ok() {
        child
    } else {
        a.clone()
    }
}

/// 3-way type-preserving mutation: (0) quantized threshold shift, (1) operator flip, (2) IC subtree replace.
#[must_use]
pub fn mutate_three_way(
    parent: &StrategyIr,
    admitted_pool: &[FeatureId],
    rng: &mut ChaCha8Rng,
) -> StrategyIr {
    let mut child = parent.clone();
    let mode = rng.next_u32() % 3;
    if let Some(ref mut expr) = child.entry.long {
        mutate_bool_expr(expr, mode, admitted_pool, rng);
    }
    if typecheck_strategy_ir(&child).is_ok() {
        child
    } else {
        parent.clone()
    }
}

fn mutate_bool_expr(expr: &mut BoolExpr, mode: u32, pool: &[FeatureId], rng: &mut ChaCha8Rng) {
    match expr {
        BoolExpr::And(items) | BoolExpr::Or(items) => {
            if mode == 1 {
                let cloned = items.clone();
                *expr = match expr {
                    BoolExpr::And(_) => BoolExpr::Or(cloned),
                    _ => BoolExpr::And(cloned),
                };
            } else if !items.is_empty() {
                let idx = (rng.next_u32() as usize) % items.len();
                mutate_bool_expr(&mut items[idx], mode, pool, rng);
            }
        }
        BoolExpr::Cmp { op, rhs, .. } => match mode {
            0 => {
                if let NumExpr::Const { value, .. } = rhs {
                    let delta = (next_f64_unit(rng) - 0.5) * 4.0;
                    *value = ((*value + delta) * 20.0).round() / 20.0;
                }
            }
            1 => {
                *op = match *op {
                    IrCmpOp::Gt => IrCmpOp::Lt,
                    IrCmpOp::Lt => IrCmpOp::Gt,
                    IrCmpOp::Ge => IrCmpOp::Le,
                    IrCmpOp::Le => IrCmpOp::Ge,
                    other => other,
                };
            }
            _ => {
                *expr = random_predicate(rng, pool);
            }
        },
        _ => {}
    }
}

/// Produce the next generation via deterministic tournament selection, elitism, crossover, and mutation.
#[must_use]
pub fn evolve_next_generation(
    scored: &[ScoredCandidate],
    cfg: &EvolutionConfig,
    admitted_pool: &[FeatureId],
    generation: u64,
) -> Vec<StrategyIr> {
    if scored.is_empty() {
        return Vec::new();
    }
    let mut ranked: Vec<&ScoredCandidate> = scored.iter().collect();
    ranked.sort_by(|a, b| b.fitness.total_cmp(&a.fitness));

    let elite_cnt = ((cfg.pop_size * cfg.elitism_pct) / 100)
        .max(1)
        .min(ranked.len());
    let mut next_pop = Vec::with_capacity(cfg.pop_size);
    for e in ranked.iter().take(elite_cnt) {
        next_pop.push(e.ir.clone());
    }

    let mut rng = ChaCha8Rng::seed_from_u64(cfg.seed.wrapping_add(generation.wrapping_mul(7_919)));
    let k = cfg.tournament_k.max(2).min(ranked.len());

    while next_pop.len() < cfg.pop_size {
        let p1 = tournament_pick(&ranked, k, &mut rng);
        let p2 = tournament_pick(&ranked, k, &mut rng);
        let mut child = if next_f64_unit(&mut rng) < cfg.p_crossover {
            crossover_type_safe(&p1.ir, &p2.ir, &mut rng)
        } else {
            p1.ir.clone()
        };
        if next_f64_unit(&mut rng) < cfg.p_mutation {
            child = mutate_three_way(&child, admitted_pool, &mut rng);
        }
        next_pop.push(child);
    }
    next_pop
}

fn tournament_pick<'a>(
    ranked: &[&'a ScoredCandidate],
    k: usize,
    rng: &mut ChaCha8Rng,
) -> &'a ScoredCandidate {
    let mut best = ranked[(rng.next_u32() as usize) % ranked.len()];
    for _ in 1..k {
        let cand = ranked[(rng.next_u32() as usize) % ranked.len()];
        if cand.fitness > best.fitness {
            best = cand;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provenance_parsimony_matches_subspec_and_evolution_is_deterministic() {
        // Worked SUB-C04 §4.6 proof:
        // Tree X: 8 nodes, 85% avg(1.00, 0.95) + 15% BackfillSynth(0.60), SR = 1.80 -> 1.41375
        let fit_x = provenance_parsimony_fitness(
            1.80,
            &[
                (Provenance::LiveReal, 0.425),
                (Provenance::HistReal, 0.425),
                (Provenance::BackfillSynth, 0.15),
            ],
            8,
        );
        // Tree Y: 22 nodes, 40% HistReal(0.95) + 60% FullSynth(0.25), SR = 1.80 -> 0.2940
        let fit_y = provenance_parsimony_fitness(
            1.80,
            &[(Provenance::HistReal, 0.40), (Provenance::FullSynth, 0.60)],
            22,
        );
        assert!((fit_x - 1.413_75).abs() < 1e-4, "got {fit_x}");
        assert!((fit_y - 0.2940).abs() < 1e-4, "got {fit_y}");
        assert!(fit_x > fit_y);

        // Deterministic seeded evolution reproduces identical child ASTs across runs
        let cfg = EvolutionConfig {
            seed: 42,
            pop_size: 40,
            ..EvolutionConfig::default()
        };
        let pool = &[FeatureId::Rsi14, FeatureId::ObiL5, FeatureId::Adx14];
        let pop_a = seed_population(&cfg, pool, PayoffTemplate::FutDirectional);
        let pop_b = seed_population(&cfg, pool, PayoffTemplate::FutDirectional);
        assert_eq!(pop_a, pop_b);
        assert_eq!(pop_a.len(), 40);

        let scored: Vec<ScoredCandidate> = pop_a
            .into_iter()
            .enumerate()
            .map(|(i, ir)| ScoredCandidate {
                ir,
                fitness: (i as f64) * 0.05,
            })
            .collect();
        let next1 = evolve_next_generation(&scored, &cfg, pool, 1);
        let next2 = evolve_next_generation(&scored, &cfg, pool, 1);
        assert_eq!(next1, next2);
        assert!(next1.iter().all(|ir| typecheck_strategy_ir(ir).is_ok()));
    }
}
