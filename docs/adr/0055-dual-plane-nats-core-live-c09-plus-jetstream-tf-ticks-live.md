# ADR-0055: Dual-Plane NATS Core (Live C09) + JetStream (`TF_TICKS_LIVE` / `TF_BROKER_EVENTS`)

- **Original ID:** `ADR-C13-03`
- **Status:** Proposed
- **Component:** [C13 Lakehouse](../spec/components/C13_medallion_data_pipeline.md)
- **Owning Spec Section:** [`ADR-C13-03` — Dual-Plane NATS Core (Live C09) + JetStream (`TF_TICKS_LIVE` / `TF_BROKER_EVENTS`)](../spec/components/C13_medallion_data_pipeline.md#adr-c13-03--dual-plane-nats-core-live-c09--jetstream-tf_ticks_live--tf_broker_events)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Synchronizing disk writes on the hot live tick stream introduces tail-latency spikes into [C09 Kernel](../spec/components/C09_unified_deterministic_kernel.md), yet broker execution updates (`tf.broker.updates.*`) can never be dropped silently.
- **Decision:** Deliver live `TickL5` to C09 via zero-fsync NATS Core while mirroring ticks into a `4 h` / `8 GiB` `DiscardOld` JetStream buffer for crash-safe Bronze/Silver capture, and place execution reports on a separate `7 d` / `DiscardNew` JetStream stream (`TF_BROKER_EVENTS`).
- **Alternatives Considered:** (1) Synchronous JetStream Ack on C09 live tick path — rejected (adds `1–5 ms` disk jitter); (2) Pure fire-and-forget NATS Core for execution updates — rejected (risks losing fills during brief worker restarts).
- **Quantified Consequences:** `< 1 ms` p99 live tick fan-out, zero dropped broker fills, and complete isolation between live execution and disk/UI consumers.
- **Reversibility:** High — encapsulated behind `tf-lakehouse` publisher/subscriber wrappers.
