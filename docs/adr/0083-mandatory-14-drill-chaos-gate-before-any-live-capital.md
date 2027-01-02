# ADR-0083: Mandatory 14-Drill Chaos Gate Before Any Live Capital Deployment

- **Original ID:** `ADR-C20-01`
- **Status:** Proposed
- **Component:** [C20 Chaos](../spec/components/C20_chaos_verification_harness.md)
- **Owning Spec Section:** [`ADR-C20-01` — Mandatory 20-Drill Chaos Gate (`D01..D20`) Before Any Live Capital Deployment](../spec/components/C20_chaos_verification_harness.md#adr-c20-01--mandatory-20-drill-chaos-gate-d01d20-before-any-live-capital-deployment)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (Pending User Review)
- **Context:** Unit tests verify isolated algorithms while real capital losses happen at messy integration boundaries (mid-basket disconnects, HTTP `500` during flatten, hung processes, partial pre-market auth failures, paper-to-tax contamination, concurrent second-host locks or stale broker capital, disk-cap pinning races, `Disaster SL-L` races, `OTR 35:1` loops, WS failover storms, unsafe RL updates, CAS/PCA boundaries, expiry `+2%` short ELM/spread relief removal, `08:45 IST` fetch failures, and Fyers 3-strike rate-limit surges).
- **Decision:** Require `100%` pass (`exit code 0`) across **`20` Drills (`D01..D20`)**, 3-mode determinism, and causality checks before Phase 2 live trading opens and before every subsequent `kernel_version` upgrade.
- **Alternatives Considered:** Manual paper smoke testing only (rejected: cannot systematically reproduce TCP resets, `SIGSTOP`, or mid-basket drops).
- **Consequences:** High confidence before risking `₹1` of real money.
