# RFC-0059: OpenAPI-Backed Journal/Risk/Top-20/Rules Permutation Contract

- **Original ID:** `RFC-UI-03`
- **Status:** Open (design note & graduation path)
- **Component:** [UI Cockpit](../spec/components/UI_operator_command_center.md) · [P4_f11](../implementation_plan/phase4/P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md)
- **Owning Spec Section:** [`RFC-UI-03` — OpenAPI-Backed Journal/Risk/Top-20/Rules Permutation Contract](../spec/components/UI_operator_command_center.md#rfc-ui-03--openapi-backed-journalrisktop-20rules-permutation-contract)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Bind all `38` new Paper permutation screens (`01.5..15.8`) directly to typed OpenAPI 3.1 endpoints documented in [`API_DESIGN_AND_CONTRACTS.md`](../spec/pillars/API_DESIGN_AND_CONTRACTS.md) and backed by `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs` (`8` tables):
  - **Rules & Windows:** `/api/v1/rules/history`, `/api/v1/rules/updater-runs`, `/api/v1/rules/contiguous-windows`
  - **Risk & Top-20:** `/api/v1/risk/premarket-plan`, `/api/v1/risk/short-margins`, `/api/v1/risk/rate-limits`, `/api/v1/conviction/top20`
  - **Journal Permutations:** `/api/v1/journal/periods/{period}`, `/api/v1/journal/group-by/{axis}`, `/api/v1/journal/trades/{id}/counterfactuals`, `/api/v1/journal/model-vs-strategy`, `/api/v1/journal/rl-learnings`
  - **Screener & Analytics:** `/api/v1/screener/excluded`, `/api/v1/screener/fno-history`, `/api/v1/analytics/coverage-5yr`, `/api/v1/analytics/ws-lanes`
  - **CI Contract Enforcement:** Fail `make contracts` if any manual custom order endpoint (`POST /api/v1/orders/manual`, `POST /api/v1/orders/custom`, or ad-hoc order creation route) appears in `openapi.json`, or if any UI view fails `PRE-UI-08`.
