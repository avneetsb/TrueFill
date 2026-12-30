//! C08 Decision Ledger consumer, post-exit counterfactual DAG, RL trajectory & post-mortem jobs,
//! and nightly/incremental journal rollup DAG (`tf-p3-f6-t3`, `tf-p3-f7-t1..t3`, `tf-p3-f7-t5`).

/// Idempotent JetStream ledger consumer with ISIN DLQ quarantine & strict C21 tax isolation.
pub mod ledger_consumer;
/// Resumable C11 Lane 2 `+5m..EXPIRY` ghost counterfactual L5 replay DAG (`RACE-09`).
pub mod post_exit_dag;
/// Gold RL Parquet exporter & grounded Ollama post-mortem C11 Lane 2 jobs.
pub mod rl_and_postmortem_jobs;
/// Multi-period (`FY`/`CAL`) & 8-dimension integer `journal_period_rollups` DAG.
pub mod rollup_dag;
