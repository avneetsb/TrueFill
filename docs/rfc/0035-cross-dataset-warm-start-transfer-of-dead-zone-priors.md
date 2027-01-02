# RFC-0035: Cross-Dataset Warm-Start Transfer of Dead-Zone Priors

- **Original ID:** `RFC-C14-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C14 Registry](../spec/components/C14_permutation_search_registry.md)
- **Owning Spec Section:** [`RFC-C14-02` — Cross-Dataset Warm-Start Transfer of Dead-Zone Priors](../spec/components/C14_permutation_search_registry.md#rfc-c14-02--cross-dataset-warm-start-transfer-of-dead-zone-priors)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** When the quarterly C13 Lakehouse data snapshot rolls forward (new `dataset_snapshot_hash`), exact fingerprints change even though deeply broken regions (`KILLED_BY_SLIPPAGE_FEES`, `NEGATIVE_ALPHA`) rarely turn profitable overnight.
- **Proposal:** Allow C04/C17 to inherit prior-snapshot `DeadZonePrior` hyperboxes at a decayed initial penalty weight (`0.50` instead of `1.0`) for the first 30 days after a snapshot roll, permitting selective re-probing while still avoiding the worst dead zones first.
