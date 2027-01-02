# RFC-0045: Batch Kernel-Patch Renewal Dossier

- **Original ID:** `RFC-C18-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C18 Gates](../spec/components/C18_lifecycle_broker_approval_gates.md)
- **Owning Spec Section:** [`RFC-C18-01` — Batch Kernel-Patch Renewal Dossier](../spec/components/C18_lifecycle_broker_approval_gates.md#rfc-c18-01--batch-kernel-patch-renewal-dossier)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** When a verified bug-fix release bumps `kernel_version` without altering strategy logic (proven by C20 determinism suite producing `0` order diffs on last 30 days of live WAL), allow the operator to review one consolidated diff table and re-sign all affected active deployments in a single TOTP-authenticated ceremony.
