# RFC-0044: Automated Sim-to-Paper-to-Live Gap Attribution Scorecard & Drift Trigger

- **Original ID:** `RFC-C17-03`
- **Status:** Open (design note & graduation path)
- **Component:** [C17 AutoFactory](../spec/components/C17_autonomous_alpha_loop.md) · [SUB-EXEC-RL](../spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md)
- **Owning Spec Section:** [`RFC-C17-03` — Automated Sim-to-Paper-to-Live Gap Attribution Scorecard & Drift Trigger](../spec/components/C17_autonomous_alpha_loop.md#rfc-c17-03--automated-sim-to-paper-to-live-gap-attribution-scorecard--drift-trigger)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Standardize a weekly Loop 1 scorecard persisted alongside `rl_feedback_directives` decomposing total `LIVE - SIM` Sharpe delta into four orthogonal bps buckets: (1) *Queue/Slippage Impact*, (2) *RTT & Partial-Fill Rate*, (3) *Broker Reject / OTR Friction*, and (4) *Model/Feature Calibration Drift (`ECE` / Brier)*. Any bucket drifting `> 2.0 bps` (or `> 20%` relative) for 2 consecutive weeks auto-opens a C11 calibration task and C12 `P1` review card. See [C02 / C05 / C17 Sub-Spec](../spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md).
