# RFC-0055: Unified Gap Classification Taxonomy & One-Click C11 Backfill Orchestration Protocol

- **Original ID:** `RFC-C23-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C23 Analytics](../spec/components/C23_data_analytics_and_readiness.md)
- **Owning Spec Section:** [`RFC-C23-01` — Unified Gap Classification Taxonomy & One-Click C11 Backfill Orchestration Protocol](../spec/components/C23_data_analytics_and_readiness.md#rfc-c23-01--unified-gap-classification-taxonomy--one-click-c11-backfill-orchestration-protocol)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** Missing intervals can stem from broker WebSocket drops, rate limits, exchange halts, corrupt Parquet files, or clock skew — each requiring a different remediation path.
- **Proposal:** Standardize the 10-value `GapKind` enum paired with 5 `backfill_strategy` values and an atomic-locked (`tf:analytics:backfill_lock:{gap_id}`) C11 Lane 2 backfill trigger. Future v1.5 adds automatic rate-limited intraday micro-backfill for `P1` disconnects outside opening/closing auctions.
- **Target:** Core taxonomy in v1; intraday auto-backfill in v1.5.
