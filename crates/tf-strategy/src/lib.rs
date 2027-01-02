#![forbid(unsafe_code)]
//! TrueFill Automated Strategy Discovery (`ARCH-01` pure deterministic, zero I/O):
//! - Single shared pure-Rust causal feature pipeline (`features.rs`, `delta <= 1e-12`)
//! - Eight canonical Indian `PayoffTemplate`s & integer `DiscoveryCapitalSpec` (`payoff.rs`)
//! - Typed dimensional `StrategyIr` EBNF checker, direct Search Registry CBOR bridge & `[VmOp; 64]` stack VM (`ir/`)
//! - Stage-1 Spearman IC screen, search registry dead-zone/zombie pre-filter, `ChaCha8Rng` evolution & Ollama co-pilot protocol (`evolution/`)
//! - Six-stage anti-overfitting gauntlet (`gauntlet/`), 6-pillar block-bootstrap gauntlet (`gauntlet_6pillar.rs`),
//!   and OMS L5 + MPP + Chase-Ladder execution-stress matrix (`exec_stress.rs`).

/// Strategy discovery hypothesis generation (IC screen, search registry pre-filter, evolutionary AST search, LLM co-pilot).
pub mod evolution;
/// Strategy discovery execution-stress matrix (`1.5×/2.0×/3.0×` slippage + RTT + partial fills + rejects).
pub mod exec_stress;
/// Single shared pure-Rust 7-family causal feature pipeline (`step_tick` / `compute_batch`).
pub mod features;
/// Sequential 6-stage anti-overfitting gauntlet (CPCV, WFO, DSR(`global_n`), PBO, plateau, stress/holdout).
pub mod gauntlet;
/// Unified 6-pillar anti-overfitting gauntlet (`PIT`, `CPCV`, `WFO`, `DSR`, `PBO < 0.20`, `1_000`-resample Block-Bootstrap).
pub mod gauntlet_6pillar;
/// Typed dimensional `StrategyIr` AST, `DimType` checker, Search Registry CBOR bridge & `[VmOp; 64]` stack VM.
pub mod ir;
/// Family 6: Eight canonical Indian market `PayoffTemplate`s & `DiscoveryCapitalSpec`.
pub mod payoff;

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-strategy"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-strategy");
    }
}
