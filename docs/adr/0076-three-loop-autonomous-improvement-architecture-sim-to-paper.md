# ADR-0076: Three-Loop Autonomous Improvement Architecture (Sim-to-Paper-to-Live Auto-Calibrator, Weighted Paper+Live+Journal Offline RL & Journal-Guided Discovery Priors)

- **Original ID:** `ADR-C17-04`
- **Status:** Proposed
- **Component:** [C17 AutoFactory](../spec/components/C17_autonomous_alpha_loop.md) · [SUB-EXEC-RL](../spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md)
- **Owning Spec Section:** [`ADR-C17-04` — Three-Loop Autonomous Improvement Architecture (Sim-to-Paper-to-Live Auto-Calibrator, Weighted Paper+Live+Journal Offline RL & Journal-Guided Discovery Priors)](../spec/components/C17_autonomous_alpha_loop.md#adr-c17-04--three-loop-autonomous-improvement-architecture-sim-to-paper-to-live-auto-calibrator-weighted-paperlivejournal-offline-rl--journal-guided-discovery-priors)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** TrueFill generates rich live, paper-shadow, and post-exit counterfactual evidence every week (`C02`, `C05`, `C08`), yet without a structured closed-loop harness those insights either sit unused in dashboards or risk unsafe ad-hoc tuning.
- **Decision:** Orchestrate three strictly bounded, weekend C11-scheduled improvement loops backed by `m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` (`rl_replay_manifests`, `rl_ope_evaluations`, `rl_feedback_directives`) — all stopping strictly behind human TOTP approval in C18:
  1. **Loop 1 — Sim-to-Paper-to-Live Auto-Calibrator (Sat `09:00 IST`):** Compares realized `LIVE` vs `PAPER` vs C02 L5 simulator slippage, fill-rate, partial-fill, and RTT gaps; emits bounded calibration proposals without auto-modifying live configs.
  2. **Loop 2 — Weighted Paper+Live+Journal Offline RL (Sat `11:00 IST`):** Trains C05 `CQL`/`IQL` + `LinUCB`/Thompson contextual bandits over `rl_replay_manifests` (`LIVE = 1.0`, `PAPER = 0.65`, `JOURNAL_COUNTERFACTUAL = 0.40`, `>= 5%` stratified skips, `-0.30 * cvar_tail_penalty_bps`), enforcing **DR-OPE 95% bootstrap LCB**, **5-regime anti-catastrophic-forgetting matrix** (max `-5%` drop), **`ECE <= 0.04`**, **20-day Paper Shadow probation**, and instant rollback (`POST /api/v1/rl/rollback/{policy_id}`).
  3. **Loop 3 — Journal-Guided Discovery Priors (Sat `14:00 IST`):** Synthesizes weekly C08 `JournalLearningBrief` rows into `rl_feedback_directives` that bias Stage 1–2 discovery ordering toward underserved regimes and real execution friction winners — **never** relaxing C04 thresholds or resetting C14 `global_n`.
  Mid-campaign snapshot pinning enforces **`RACE-24`** reproducibility. Full spec: [C02 / C05 / C17 Execution Hardening & Closed-Loop RL Sub-Spec](../spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md).
- **Alternatives Considered:** Uncoupled manual weekly spreadsheet tweaks (rejected: slow, error-prone); unsupervised live auto-tuning (rejected: unacceptable real-capital risk).
- **Consequences:** Continuous compounding across realism, execution policies, and discovery targeting with 100% human sovereignty and deterministic `RACE-24` replayability.
