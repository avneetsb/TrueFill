# RFC-0029: Distinct Audio & Browser Notification Profiles for P0–P3 in the PWA Cockpit

- **Original ID:** `RFC-C12-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C12 Alerts](../spec/components/C12_notification_alerting_engine.md)
- **Owning Spec Section:** [`RFC-C12-01` — Distinct Audio & Browser Notification Profiles for P0–P3 in the PWA Cockpit](../spec/components/C12_notification_alerting_engine.md#rfc-c12-01--distinct-audio--browser-notification-profiles-for-p0p3-in-the-pwa-cockpit)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** Uniform browser notification chimes desensitize the operator during active trading sessions.
- **Proposal:** Ship three distinct Web Audio API / PWA notification profiles configurable per severity: `P0` urgent repeating two-tone siren (ignores mute switch unless globally silenced with explicit confirmation banner), `P1` crisp double-chime for Action Center approvals, `P2` soft single ping for coalesced fills, and `P3` silent badge increment only.
