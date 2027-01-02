# ADR-0012: Single Compiled OMS Core with Swappable `ExecutionVenue` & `OmsStateStore`

- **Original ID:** `ADR-C02-01`
- **Status:** Proposed
- **Component:** [C02 OMS](../spec/components/C02_oms_l5_simulator.md)
- **Owning Spec Section:** [`ADR-C02-01` — Single Compiled OMS Core with Swappable `ExecutionVenue` & `OmsStateStore`](../spec/components/C02_oms_l5_simulator.md#adr-c02-01--single-compiled-oms-core-with-swappable-executionvenue--omsstatestore)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Maintaining a separate Python/vectorized backtester and a Rust live OMS inevitably causes subtle divergences in rounding, freeze-qty slicing, partial fills, and hedge ordering.
- **Decision:** Keep one pure, I/O-free `crates/tf-oms` crate shared verbatim across Backtest, Optimization, Paper, and Live modes, swapping only `ExecutionVenue` (`LiveBrokerRouter` vs `L5MatchingSimulator`) and `OmsStateStore` (`DurableStore` vs `InMemoryStore`).
- **Alternatives Considered:** Vectorized Polars/Python backtester + Rust live OMS (rejected: cannot model hedge-first sequencing, STP netting, or passive L5 queues with 1:1 parity).
- **Consequences:** Requires zero-allocation discipline in `tf-oms` so backtests hit `>= 1.5M` ticks/sec; eliminates research-to-live execution drift permanently.
