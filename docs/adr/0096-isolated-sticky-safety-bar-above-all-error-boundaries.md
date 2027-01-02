# ADR-0096: Isolated Sticky Safety Bar Above All Error Boundaries

- **Original ID:** `ADR-UI-02`
- **Status:** Proposed
- **Component:** [UI Cockpit](../spec/components/UI_operator_command_center.md)
- **Owning Spec Section:** [`ADR-UI-02` — Isolated Sticky Safety Bar Above All Error Boundaries](../spec/components/UI_operator_command_center.md#adr-ui-02--isolated-sticky-safety-bar-above-all-error-boundaries)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted
- **Decision:** Mount `SafetyHeader` outside all route/widget error boundaries inside `SafetyHeaderErrorBoundary`, whose raw-HTML fallback calls `POST /oob-kill/trip` directly.
