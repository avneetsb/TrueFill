# RFC-0009: Intraday SPAN Parameter Hot-Reload Without Engine Restart

- **Original ID:** `RFC-C03-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C03 RMS](../spec/components/C03_indian_rms_span_charges.md)
- **Owning Spec Section:** [`RFC-C03-02` — Intraday SPAN Parameter Hot-Reload Without Engine Restart](../spec/components/C03_indian_rms_span_charges.md#rfc-c03-02--intraday-span-parameter-hot-reload-without-engine-restart)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** NSE/BSE publish up to 5 intraday SPAN parameter revisions (`INTRA_1`..`INTRA_5`) during high-volatility sessions. `event-worker` (C11) downloads, verifies SHA-256, builds an immutable `Arc<SpanTable>`, and publishes `tf.risk.span.updated`; C09 kernel ingests it as a `KernelEvent::RulesSpanUpdate` (priority `4`, WAL-journaled), guaranteeing deterministic hot-reload in Live AND bit-exact replay offline.
