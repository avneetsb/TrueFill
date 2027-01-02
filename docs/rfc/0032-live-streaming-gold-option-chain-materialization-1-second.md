# RFC-0032: Live Streaming Gold Option-Chain Materialization (1-Second Micro-Greeks)

- **Original ID:** `RFC-C13-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C13 Lakehouse](../spec/components/C13_medallion_data_pipeline.md)
- **Owning Spec Section:** [`RFC-C13-02` — Live Streaming Gold Option-Chain Materialization (1-Second Micro-Greeks)](../spec/components/C13_medallion_data_pipeline.md#rfc-c13-02--live-streaming-gold-option-chain-materialization-1-second-micro-greeks)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Open Parameters:** Cadence (`1 s` vs `5 s`), strike window (`ATM ±15` vs full chain), and memory cache TTL in Valkey (`tf:greeks:latest:{underlying}`).
- **Experimental Protocol:** Measure CPU/Metal overhead ([C15](../spec/components/C15_apple_silicon_compute_engine.md)) of publishing live 1-second Black-76 Greeks + GEX onto `tf.greeks.{underlying}` and writing Gold `option_chains` incrementally vs batch-building at EOD.
- **Graduation Criteria:** Live 1-second chain Greeks complete in `< 2 ms` p99 across `500` active strikes with zero measurable impact on P-core C09 tick latency.
