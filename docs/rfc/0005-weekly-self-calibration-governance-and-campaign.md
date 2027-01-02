# RFC-0005: Weekly Self-Calibration Governance & Campaign Reproducibility Pinning

- **Original ID:** `RFC-C02-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C02 OMS](../spec/components/C02_oms_l5_simulator.md)
- **Owning Spec Section:** [`RFC-C02-01` — Weekly Self-Calibration Governance & Campaign Reproducibility Pinning](../spec/components/C02_oms_l5_simulator.md#rfc-c02-01--weekly-self-calibration-governance--campaign-reproducibility-pinning)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Run simulator self-calibration every Saturday at `06:00 IST` via C11 over a rolling 28-day window of live C08 fills, fitting `(base_bps, k, gamma, alpha_liq, trade_through_alpha, p_cancel_ahead)` under a `25%` per-week step cap. Every C04 discovery / C14 permutation / C17 AutoFactory campaign MUST pin an immutable `calibration_version` at launch so historical trial comparisons never drift mid-campaign.
- **Rollout & Guardrails:** New versions start in `PENDING_REVIEW`; UI shows side-by-side Implementation Shortfall error before/after on held-out live days before activation.
