# RFC-0040: Scoped Anti-Tilt Cooling Period for Scheduled Loosenings

- **Original ID:** `RFC-C16-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C16 Constraints](../spec/components/C16_user_constraints_policy_engine.md)
- **Owning Spec Section:** [`RFC-C16-02` — Scoped Anti-Tilt Cooling Period for Scheduled Loosenings](../spec/components/C16_user_constraints_policy_engine.md#rfc-c16-02--scoped-anti-tilt-cooling-period-for-scheduled-loosenings)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Introduce an optional `anti_tilt_cooling_hours` (default `0`, optional `[0..72]`) requiring scheduled loosenings to sit uncancelled for `N` off-market hours before activating, giving operators a deliberate night's sleep before raising risk ceilings.
