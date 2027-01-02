# ADR-0068: Risk-Reducing Orders Exempt From Entry Throttles

- **Original ID:** `ADR-C16-01`
- **Status:** Proposed
- **Component:** [C16 Constraints](../spec/components/C16_user_constraints_policy_engine.md)
- **Owning Spec Section:** [`ADR-C16-01` — Risk-Reducing Orders Exempt From Entry Throttles](../spec/components/C16_user_constraints_policy_engine.md#adr-c16-01--risk-reducing-orders-exempt-from-entry-throttles)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Applying uniform trade-count, cool-off, or time-window blocks to all orders traps open losing positions when a stop-loss triggers after the limit is hit.
- **Decision:** Classify every order into canonical `OrderIntent::{Opening, ScaleIn, RiskReducing, EmergencyFlatten}`. Exempt `RiskReducing` and `EmergencyFlatten` from all entry throttles while enforcing the `qty <= abs(open_pos)` position-flip guard.
- **Alternatives Considered:** Blocking all orders uniformly once daily limits hit (rejected: catastrophic trapped tail risk).
- **Consequences:** Protective exits always execute cleanly; accidental position flips remain impossible.
