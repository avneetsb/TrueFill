# ADR-0011: Segregated 4-Lane Broker Streaming (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`) & Plan-Tiered Load Distribution

- **Original ID:** `ADR-C01-05`
- **Status:** Proposed
- **Component:** [C01 Brokers](../spec/components/C01_broker_gateway_market_data.md) · [SUB-C01-WS](../spec/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md)
- **Owning Spec Section:** [`ADR-C01-05` — 4 Segregated Broker Lanes (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`) & Plan-Tier Auto-Allocation](../spec/components/C01_broker_gateway_market_data.md#adr-c01-05--4-segregated-broker-lanes-exec_hot-quorum_peer-archive_bulk-hist_backfill--plan-tier-auto-allocation)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Mixing live active-underlying ticks and private order callbacks with bulk Tier-A/B option-chain archival and REST historical backfills on shared sockets causes head-of-line blocking during expiry spikes, and FYERS enforces strict plan-tiered symbol caps (`Standard: 100` vs `Prime: 5,000`).
- **Decision:** Segregate all broker traffic across 4 dedicated lanes (`EXEC_HOT` zero-drop P-core + FYERS General WS private orders, `QUORUM_PEER` `< 50 ms` read-only failover with `RACE-23` monotonic watermark, `ARCHIVE_BULK` sheds-first incl. Dhan 20-Depth top-5 extraction, and `HIST_BACKFILL` rate-budgeted REST pausing automatically during reconnect storms), persisting assignments and failovers in `ws_lane_assignments` and `ws_lane_failover_events` (`m0023`).
- **Alternatives Considered:** Shared multi-purpose broker WebSocket per account (rejected: bulk option-chain bursts stall stop-loss ticks and order callbacks).
- **Quantified Consequences:** Zero head-of-line interference on `EXEC_HOT`, strict compliance with verified Zerodha/Dhan/FYERS limits, and automatic FYERS `STANDARD`/`PRIME` allocation.
- **Reversibility:** High — lane routing lives inside `crates/tf-brokers/src/l5_agg.rs`.
