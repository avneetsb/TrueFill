# ADR-0118: Rotating Dual-Cookie Sessions + `RACE-30`

- **Original ID:** `ADR-C27-03`
- **Status:** Not stated in source register (Phase 5 Control Plane register entry)
- **Component:** [C27 Global Auth](../spec/components/C27_global_auth_sessions_and_zero_trust_perimeter.md)
- **Source Register:** [CP_03 — Phase 5 Control Plane 20-ADR & 6-RFC Register](../spec/subspecs/CP_03_20_adr_and_6_rfc_register.md#1-architecture-decision-records-adr-c24c27-0105)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Register Entry (Verbatim)

| ID | Title | Decision Summary |
|---|---|---|
| `ADR-C27-03` | Rotating Dual-Cookie Sessions + `RACE-30` | `15 m` `tf_access` + `12 h` `tf_refresh` + `tf_csrf` with `5 s` multi-tab grace and full `family_id` revocation on later replay. |

## Decision Summary

`15 m` `tf_access` + `12 h` `tf_refresh` + `tf_csrf` with `5 s` multi-tab grace and full `family_id` revocation on later replay.
