# ADR-0016: Deterministic Partial-Fill Chase Ladder, SEBI OTR Hard Brake (`35:1`), Orphan-Hedge Unwind & Realized-Slippage Circuit Breaker

- **Original ID:** `ADR-C02-05`
- **Status:** Proposed
- **Component:** [C02 OMS](../spec/components/C02_oms_l5_simulator.md) · [SUB-EXEC-RL](../spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md)
- **Owning Spec Section:** [`ADR-C02-05` — Exchange-Resident `Disaster SL-L` Mirror (`RACE-21`/`RACE-22`) & `OTR 35:1` / Slippage Circuit Hard Brakes](../spec/components/C02_oms_l5_simulator.md#adr-c02-05--exchange-resident-disaster-sl-l-mirror-race-21race-22--otr-351--slippage-circuit-hard-brakes)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** If the local host loses power or ISP connectivity during a fast directional move, software-only stop losses cannot execute. Likewise, runaway order loops breach SEBI Order-to-Trade Ratio (`OTR`) thresholds or bleed capital through bad fills.
- **Decision:** Mirror `100%` of live open quantities with an exchange-resident `SL-L` (`oms_disaster_sl_links`) protected by atomic Cancel-or-Replace (`RACE-21`) and monotonic `sl_resize_seq` (`RACE-22`), enforce a `35:1` OTR hard brake (`oms_otr_and_slippage_guards` tracking options `±40%` LTP / `±₹20` exemptions), and trip a realized slippage circuit breaker (`2.5×` rolling `5`-fill median OR `3` consecutive rejects) logging to `oms_execution_incident_log`.
- **Alternatives Considered:** Host-only synthetic stops (rejected: blind during ISP blackout or power loss).
- **Consequences:** Catastrophic tail loss capped at the exchange server even while offline, with zero accidental double-exit reversals.
