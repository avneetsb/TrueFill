# RFC-0039: Declarative Drawdown Step-Down Auto-Scaler

- **Original ID:** `RFC-C16-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C16 Constraints](../spec/components/C16_user_constraints_policy_engine.md)
- **Owning Spec Section:** [`RFC-C16-01` — Declarative Drawdown Step-Down Auto-Scaler](../spec/components/C16_user_constraints_policy_engine.md#rfc-c16-01--declarative-drawdown-step-down-auto-scaler)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Standardize the `drawdown_step_down` ladder inside `RiskLossPolicy` (default: `-3%` DD -> `0.75x`, `-5%` DD -> `0.50x`, `-8%` DD -> `0.0x` halt) with hysteresis recovery (`+50%` of drawdown recovered before stepping back up) to eliminate sizing whipsaw near tier boundaries.
