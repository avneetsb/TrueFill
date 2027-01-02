# ADR-0097: Strict `NetworkOnly` PWA Rules for Live & Safety Paths

- **Original ID:** `ADR-UI-03`
- **Status:** Proposed
- **Component:** [UI Cockpit](../spec/components/UI_operator_command_center.md)
- **Owning Spec Section:** [`ADR-UI-03` — Strict `NetworkOnly` PWA Rules for Live & Safety Paths](../spec/components/UI_operator_command_center.md#adr-ui-03--strict-networkonly-pwa-rules-for-live--safety-paths)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted
- **Decision:** Cache only content-hashed `/assets/*` files; enforce `NetworkOnly` for `/api/*`, `/ws/*`, `/oob-kill/*`, and `/auth/*`.
