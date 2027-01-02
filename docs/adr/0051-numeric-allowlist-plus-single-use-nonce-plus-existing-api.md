# ADR-0051: Numeric Allowlist + Single-Use Nonce + Existing `api-gateway` Gates for Two-Way Controls

- **Original ID:** `ADR-C12-02`
- **Status:** Proposed
- **Component:** [C12 Alerts](../spec/components/C12_notification_alerting_engine.md)
- **Owning Spec Section:** [`ADR-C12-02` — Numeric Allowlist + Single-Use Nonce + Existing `api-gateway` Gates for Two-Way Controls](../spec/components/C12_notification_alerting_engine.md#adr-c12-02--numeric-allowlist--single-use-nonce--existing-api-gateway-gates-for-two-way-controls)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (Pending User Review)
- **Context:** Adding chat-bot action buttons often leads teams to bypass core authentication or build duplicate execution logic inside webhook handlers, creating dangerous backdoors.
- **Decision:** Bind Telegram 2-way webhooks exclusively to numeric `chat_id` + `user_id` allowlists plus constant-time `X-Telegram-Bot-Api-Secret-Token` validation, enforce `300 s` single-use HMAC nonces on `/approve` and `/reject`, and forward every command to `api-gateway`'s standard authenticated endpoints (requiring RFC 6238 TOTP for `/approve`, while keeping `/kill` zero-MFA instant per `ADR-C19-01`).
- **Alternatives Considered:** Username-based allowlist (rejected: Telegram usernames can be changed or reassigned); separate Telegram-only OMS executor (rejected: splits security invariants).
- **Consequences:** Ergonomic mobile supervision with zero weakening of C18/C19 governance boundaries.
