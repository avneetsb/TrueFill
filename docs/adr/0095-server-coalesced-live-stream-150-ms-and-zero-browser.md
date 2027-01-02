# ADR-0095: Server-Coalesced Live Stream (`150 ms`) & Zero Browser Trading Math

- **Original ID:** `ADR-UI-01`
- **Status:** Proposed
- **Component:** [UI Cockpit](../spec/components/UI_operator_command_center.md)
- **Owning Spec Section:** [`ADR-UI-01` — Server-Coalesced Live Stream (`150 ms`) & Zero Browser Trading Math](../spec/components/UI_operator_command_center.md#adr-ui-01--server-coalesced-live-stream-150-ms--zero-browser-trading-math)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted
- **Decision:** Keep the browser strictly a visual display and authenticated command shell driven by OpenAPI 3.1 DTOs and a `150 ms` server-coalesced stream. Zero pricing, margin, scaling, or tax math runs in TypeScript.
