# ADR-0074: "Zero Winners Is a Valid Result" — Immutable Statistical Thresholds

- **Original ID:** `ADR-C17-02`
- **Status:** Proposed
- **Component:** [C17 AutoFactory](../spec/components/C17_autonomous_alpha_loop.md)
- **Owning Spec Section:** [`ADR-C17-02` — "Zero Winners Is a Valid Result" — Immutable Statistical Thresholds](../spec/components/C17_autonomous_alpha_loop.md#adr-c17-02--zero-winners-is-a-valid-result--immutable-statistical-thresholds)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Autonomous optimization loops often tempt builders to adopt "top-K promotion" or dynamically loosen DSR/PBO thresholds after consecutive empty nightly runs, which mathematically guarantees deploying pure noise during choppy/random periods.
- **Decision:** Keep all Stage 4 gauntlet thresholds (`dsr_min = 0.95`, `pbo_max = 0.10`) and Stage 5 ablation lift bars (`+0.10` Sharpe, `<=` Max DD) strictly immutable at runtime. Report `0` passing strategies cleanly in the nightly C12 P3 `AUTOFACTORY_ZERO_WINNERS_REPORT` digest as evidence that the filter is protecting capital.
- **Alternatives Considered:** (1) Adaptive rank-top-K nightly promotion (rejected: destroys OOS expectancy).
- **Consequences:** Fewer, dramatically higher-conviction C18 Promotion Dossiers.
