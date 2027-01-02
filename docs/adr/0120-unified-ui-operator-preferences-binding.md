# ADR-0120: Unified `ui_operator_preferences` Binding

- **Original ID:** `ADR-C27-05`
- **Status:** Not stated in source register (Phase 5 Control Plane register entry)
- **Component:** [C27 Global Auth](../spec/components/C27_global_auth_sessions_and_zero_trust_perimeter.md)
- **Source Register:** [CP_03 — Phase 5 Control Plane 20-ADR & 6-RFC Register](../spec/subspecs/CP_03_20_adr_and_6_rfc_register.md#1-architecture-decision-records-adr-c24c27-0105)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Register Entry (Verbatim)

| ID | Title | Decision Summary |
|---|---|---|
| `ADR-C27-05` | Unified `ui_operator_preferences` Binding | Links existing `m0020` `ui_operator_preferences` (incl. Okabe-Ito `colorblind_palette`) directly to `operator_accounts.operator_id`. |

## Decision Summary

Links existing `m0020` `ui_operator_preferences` (incl. Okabe-Ito `colorblind_palette`) directly to `operator_accounts.operator_id`.
