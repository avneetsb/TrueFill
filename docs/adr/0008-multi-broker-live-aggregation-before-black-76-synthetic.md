# ADR-0008: Multi-Broker Live Aggregation Before Black-76 Synthetic Backfill

- **Original ID:** `ADR-C01-02`
- **Status:** Proposed
- **Component:** [C01 Brokers](../spec/components/C01_broker_gateway_market_data.md)
- **Owning Spec Section:** [`ADR-C01-02` — Multi-Broker Live Aggregation Before Black-76 Synthetic Backfill](../spec/components/C01_broker_gateway_market_data.md#adr-c01-02--multi-broker-live-aggregation-before-black-76-synthetic-backfill)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Single retail Indian broker WebSockets routinely drop bursts on NIFTY weekly expiry days. Filling gaps with independent random Brownian bridges across option strikes breaks put-call parity and creates illusory arbitrage signals in backtests.
- **Decision:** Simultaneously connect to multiple brokers for Tier-1 instruments first; trigger `BACKFILL_SYNTH` only when *all* subscribed brokers miss `>= 5_000 ms`, deriving option mids from real Futures ticks via Black-76 + SVI and permanently stamping `Provenance`.
- **Alternatives Considered:** (1) Single primary broker with REST-only backfill — rejected because REST 1m candles lack L5 depth and omit illiquid strikes; (2) Independent strike-by-strike Brownian bridge — rejected because it violates put-call parity and monotonicity across strikes.
- **Quantified Consequences:** Raises real-tick completeness from `~97.5%` (single broker) to `>= 99.90%` (dual broker); synthetic gaps remain arbitrage-free within `1 tick` (`₹0.05`) and are transparently filterable via `provenance`.
- **Reversibility:** High — backfill engine is modular behind `BackfillStrategy` trait.
