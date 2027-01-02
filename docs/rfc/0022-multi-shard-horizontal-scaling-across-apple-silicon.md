# RFC-0022: Multi-Shard Horizontal Scaling Across Apple Silicon Performance Cores

- **Original ID:** `RFC-C09-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C09 Kernel](../spec/components/C09_unified_deterministic_kernel.md)
- **Owning Spec Section:** [`RFC-C09-01` — Multi-Shard Horizontal Scaling Across Apple Silicon Performance Cores](../spec/components/C09_unified_deterministic_kernel.md#rfc-c09-01--multi-shard-horizontal-scaling-across-apple-silicon-performance-cores)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** One pinned P-core comfortably processes `>= 1,000,000` events/sec (`4×` NSE expiry-day burst). If multi-account strategy portfolios ever approach `70%` single-core utilization, partition cleanly by independent `broker_account_id` onto shards `00..99` (each with its own P-core thread, SPSC rings, `TFWL` WAL stream, and `shard_2` namespace inside C02 `client_order_id`), preserving 100% lock-free single-threaded determinism per shard.
