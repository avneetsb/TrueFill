//! C04 hypothesis generation: Stage-1 Spearman IC screen, C14 dead-zone/zombie pre-filter,
//! deterministic `ChaCha8Rng` evolutionary AST search, and pure Ollama co-pilot repair loop
//! (`tf-p3-f4-t4`).

/// Seeded `ChaCha8Rng` tournament selection, `DimType`-safe crossover & 3-way mutation.
pub mod genetic;
/// Stage-1 Spearman rank IC screening (`statrs 0.19.1` + `rayon`).
pub mod ic_screen;
/// Pure prompt builder and `max_repair_retries = 2` JSON/typecheck repair state machine.
pub mod llm_copilot;
/// C14 `DeadZonePrior` hyperbox & `180 d` anti-zombie pre-backtest filter.
pub mod prefilter;
