# RFC-0007: Broker-Native Modify-vs-Cancel-Replace Latency Profiler for Minimal OTR Footprint

- **Original ID:** `RFC-C02-03`
- **Status:** Open (design note & graduation path)
- **Component:** [C02 OMS](../spec/components/C02_oms_l5_simulator.md) · [SUB-EXEC-RL](../spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md)
- **Owning Spec Section:** [`RFC-C02-03` — Deterministic 3-Step Partial-Fill Chase Ladder & 4-Step Disconnect Reconnect Barrier](../spec/components/C02_oms_l5_simulator.md#rfc-c02-03--deterministic-3-step-partial-fill-chase-ladder--4-step-disconnect-reconnect-barrier)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Bound all partial-fill chasing strictly to `3` steps (`1.5 s` / `3.0 s` / `abort-or-flatten` within `max_chase_bps` and OTR headroom), enforce reverse short-first / `5 s` dust flatten for orphan hedges, and mandate a 4-step disconnect reconnect barrier (`pause entries -> verify EXEC_HOT + QUORUM_PEER + LiveBrokerAccountState -> reconcile Ambiguous + Disaster SL-L -> resume`) before resuming live trading after any socket drop or ISP blackout.
- **Rollout & Guardrails:** Mandatory v1 scope; verified continuously by C20 Drills `D15`, `D16`, and `D17` ([SUB-C02-C05-C17-EXEC-RL](../spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md)).
