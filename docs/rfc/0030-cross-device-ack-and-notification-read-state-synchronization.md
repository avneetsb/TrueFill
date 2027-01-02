# RFC-0030: Cross-Device `ACK` & Notification Read-State Synchronization

- **Original ID:** `RFC-C12-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C12 Alerts](../spec/components/C12_notification_alerting_engine.md)
- **Owning Spec Section:** [`RFC-C12-02` — Cross-Device `ACK` & Notification Read-State Synchronization](../spec/components/C12_notification_alerting_engine.md#rfc-c12-02--cross-device-ack--notification-read-state-synchronization)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** Acknowledging a `P0` alert on Telegram while the desktop cockpit is open leaves stale badges on the desktop until manual reload.
- **Proposal:** Broadcast every Telegram or UI `ACK` event over `tf.alerts.ack` -> `api-gateway` conflated WebSocket proxy so all connected desktop, iPad, and mobile PWA sessions clear the siren and mark the alert `ACKED` within `500 ms`.
