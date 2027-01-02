# ADR-0029: Safe Closed-Loop Offline RL (`CQL`/`IQL` + Contextual Bandits), Doubly-Robust OPE 95% LCB & 5-Regime Anti-Catastrophic-Forgetting Gate

- **Original ID:** `ADR-C05-04`
- **Status:** Proposed
- **Component:** [C05 ML](../spec/components/C05_strategy_ml_runtime_management.md) · [SUB-EXEC-RL](../spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md)
- **Owning Spec Section:** [`ADR-C05-04` — Safe Closed-Loop Offline RL (CQL/IQL + Contextual Bandits), Doubly-Robust OPE 95% LCB & 5-Regime Anti-Catastrophic-Forgetting Gate](../spec/components/C05_strategy_ml_runtime_management.md#adr-c05-04--safe-closed-loop-offline-rl-cqliql--contextual-bandits-doubly-robust-ope-95-lcb--5-regime-anti-catastrophic-forgetting-gate)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Naive offline RL retraining on biased live fills or unstratified backtests risks out-of-distribution Q-value overestimation, catastrophic forgetting of rare crash regimes, overconfident calibration, and silent alpha regression on live capital.
- **Decision:** Standardize C05's closed-loop learning strictly in pure Rust around: (1) **Contextual Bandits (`LinUCB` / Thompson Sampling)** for regime-conditioned arm selection plus **`CQL` / `IQL`** discrete exit/management policies trained on [C08](../spec/components/C08_decision_ledger_post_exit_rl.md) Unified Weighted Replay Buffer manifests (`rl_replay_manifests`: `LIVE = 1.0`, `PAPER = 0.65`, `JOURNAL_COUNTERFACTUAL = 0.40`, `>= 5%` stratified skipped signals); (2) tail-aware reward `r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps) - 0.30 * cvar_tail_penalty_bps`; (3) **Doubly-Robust Off-Policy Evaluation (`DR-OPE`) 95% bootstrap LCB** persisted in `rl_ope_evaluations` (`m0023`); (4) **5-regime anti-catastrophic-forgetting matrix** allowing at most `-5%` drop on any single C06 regime bucket; (5) **`ECE <= 0.04`** / Brier calibration gate; and (6) **20-day Paper Shadow probation** + human TOTP promotion via C18 + instant rollback (`POST /api/v1/rl/rollback/{policy_id}`). Full spec in [C02 / C05 / C17 Sub-Spec](../spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md).
- **Alternatives Considered:** Online mid-session SGD (rejected: non-deterministic runaway risk); raw importance-sampling OPE alone (rejected: high variance on small live samples); unstratified replay without skipped signals (rejected: severe survivorship bias).
- **Consequences:** Safe, auditable, mathematically bounded self-improvement across weekend C11 DAGs with zero unsupervised live risk expansion and `< 100 ms` rollback recovery.
