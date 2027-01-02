# RFC-0004: Dynamic Broker Plan-Tier Discovery & Auto-Sharding Across Dhan 20-Depth & Fyers TBT Sockets

- **Original ID:** `RFC-C01-03`
- **Status:** Open (design note & graduation path)
- **Component:** [C01 Brokers](../spec/components/C01_broker_gateway_market_data.md) · [SUB-C01-WS](../spec/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md)
- **Owning Spec Section:** [`RFC-C01-03` — Dynamic `EXEC_HOT` Reconnect-Storm Cooldown & `QUORUM_PEER` Failback Hysteresis](../spec/components/C01_broker_gateway_market_data.md#rfc-c01-03--dynamic-exec_hot-reconnect-storm-cooldown--quorum_peer-failback-hysteresis)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Open Parameters:** Reconnect-storm threshold (`>= 2` reconnects in `60 s`), `QUORUM_PEER` silence trigger (`500 ms`), failback consecutive clean ticks (`3`), and failback hysteresis cooldown (`30 s`).
- **Experimental Protocol:** Validate under simulated expiry-day packet-loss bursts (`C20 Drill D17`) verifying zero stale ticks bypass `RACE-23` watermark and `HIST_BACKFILL` resumes cleanly once `EXEC_HOT` stays stable for `60 s`.
- **Graduation Criteria:** `< 50 ms` failover p99, `0` stale ticks accepted, and `<= 2` lane switches per session under transient jitter.
