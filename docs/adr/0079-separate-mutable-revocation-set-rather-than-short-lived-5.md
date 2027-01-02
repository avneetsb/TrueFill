# ADR-0079: Separate Mutable Revocation Set Rather Than Short-Lived 5-Minute Certs

- **Original ID:** `ADR-C18-03`
- **Status:** Proposed
- **Component:** [C18 Gates](../spec/components/C18_lifecycle_broker_approval_gates.md)
- **Owning Spec Section:** [`ADR-C18-03` — Separate Mutable Revocation Set Rather Than Short-Lived 5-Minute Certs](../spec/components/C18_lifecycle_broker_approval_gates.md#adr-c18-03--separate-mutable-revocation-set-rather-than-short-lived-5-minute-certs)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Short-lived certificates would require OpenBao to stay on the live trading critical path every few minutes; long-lived certs need instant killability.
- **Decision:** Default 90-day certs verified offline in C09 paired with a lightweight `cert_revocations` table + NATS `tf.certs.updated` + Valkey `tf:governance:rev_epoch` safety net.
- **Alternatives Considered:** 5-minute rolling auto-signed certs (rejected: adds OpenBao availability risk to live hot path).
- **Consequences:** OpenBao outage never disrupts live trading, yet manual or automatic revocation takes effect in `< 100 ms`.
