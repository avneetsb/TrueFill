# RFC-0015: Multi-Step Counterfactual Importance-Weighted Offline RL Advantage Estimation

- **Original ID:** `RFC-C05-03`
- **Status:** Open (design note & graduation path)
- **Component:** [C05 ML](../spec/components/C05_strategy_ml_runtime_management.md) · [SUB-EXEC-RL](../spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md)
- **Owning Spec Section:** [`RFC-C05-03` — Multi-Step Counterfactual Importance-Weighted Offline RL Advantage Estimation](../spec/components/C05_strategy_ml_runtime_management.md#rfc-c05-03--multi-step-counterfactual-importance-weighted-offline-rl-advantage-estimation)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Extend single-step `DR-OPE` inside `rl_ope_evaluations` (`m0023`) with clipped multi-step **Weighted Doubly-Robust (`WDR`)** advantage estimation over C08 post-exit counterfactual trajectories (`+5m..EXPIRY`), capping per-step importance ratios (`rho_t <= 5.0`) to stabilize variance for multi-hour option-spread holding policies while maintaining conservative 95% bootstrap LCB gating. See [C02 / C05 / C17 Sub-Spec](../spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md).
