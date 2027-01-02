# ADR-0052: Compile-Time Enforced `RedactedText` Newtype Pre-Persistence Gate

- **Original ID:** `ADR-C12-03`
- **Status:** Proposed
- **Component:** [C12 Alerts](../spec/components/C12_notification_alerting_engine.md)
- **Owning Spec Section:** [`ADR-C12-03` — Compile-Time Enforced `RedactedText` Newtype Pre-Persistence Gate](../spec/components/C12_notification_alerting_engine.md#adr-c12-03--compile-time-enforced-redactedtext-newtype-pre-persistence-gate)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (Pending User Review)
- **Context:** Error messages from broker HTTP libraries and stack traces regularly embed `Authorization: Bearer ...` headers, API keys, or query-string tokens. Once persisted into Postgres or sent to Telegram/Discord, secrets are permanently compromised.
- **Decision:** Require `AlertEnvelope` fields to hold `RedactedText`, constructible *only* through `SecretScrubber::scrub()`, and run a blocking 12-canary self-test at service boot (`PRE-C12-04`).
- **Alternatives Considered:** Best-effort redaction inside individual channel adapters (rejected: leaves plaintext secrets stored in PostgreSQL and risks missing new adapters).
- **Consequences:** Structurally impossible to persist or transmit unredacted alert text across any channel.
