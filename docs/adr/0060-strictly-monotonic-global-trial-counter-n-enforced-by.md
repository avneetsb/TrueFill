# ADR-0060: Strictly Monotonic Global Trial Counter `N` Enforced by PostgreSQL Trigger

- **Original ID:** `ADR-C14-01`
- **Status:** Proposed
- **Component:** [C14 Registry](../spec/components/C14_permutation_search_registry.md)
- **Owning Spec Section:** [`ADR-C14-01` — Strictly Monotonic Global Trial Counter `N` Enforced by PostgreSQL Trigger](../spec/components/C14_permutation_search_registry.md#adr-c14-01--strictly-monotonic-global-trial-counter-n-enforced-by-postgresql-trigger)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Per-campaign or resettable trial counters make it trivially easy for an autonomous overnight loop to quietly p-hack over months, deploying lucky noise that collapses on live capital.
- **Decision:** Persist `cumulative_unique_trials_n` per `(universe_key, dataset_family)` in PostgreSQL with a `BEFORE UPDATE OR DELETE` trigger (`trg_prevent_counter_decrement`) that makes decrementing, resetting, or deleting the counter impossible at the database layer. Feed this exact `N` directly into C04's Deflated Sharpe Ratio (DSR).
- **Alternatives Considered:** (1) Per-night campaign counter (rejected: hides cumulative selection bias). (2) Application-level check only (rejected: vulnerable to ad-hoc cleanup scripts).
- **Consequences:** Mathematically honest multiple-testing discipline across the entire lifetime of the dataset.
