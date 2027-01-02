# RFC-0013: Offline RL Reward Shaping Spec (Aligned Verbatim With C08)

- **Original ID:** `RFC-C05-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C05 ML](../spec/components/C05_strategy_ml_runtime_management.md)
- **Owning Spec Section:** [`RFC-C05-01` — Offline RL Reward Shaping Spec (Aligned Verbatim With C08)](../spec/components/C05_strategy_ml_runtime_management.md#rfc-c05-01--offline-rl-reward-shaping-spec-aligned-verbatim-with-c08)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Standardize the per-step CQL/IQL Offline RL reward verbatim with [C08 `FR-C08-05`](../spec/components/C08_decision_ledger_post_exit_rl.md) as `r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps) - 0.30 * cvar_tail_penalty_bps` (`rl_lambda_mae = 0.50`, `rl_lambda_regret = 0.25`, `rl_lambda_cvar = 0.30`, trained strictly on `state_vec: [f32; 64]` episodes with `coverage_pct >= 98.0%` and `>= 5%` stratified skipped signals).
