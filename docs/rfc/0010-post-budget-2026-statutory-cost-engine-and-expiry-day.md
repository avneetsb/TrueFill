# RFC-0010: Post-Budget-2026 Statutory Cost Engine & Expiry-Day Margin Shock Stress Test

- **Original ID:** `RFC-C03-03`
- **Status:** Open (design note & graduation path)
- **Component:** [C03 RMS](../spec/components/C03_indian_rms_span_charges.md) · [SUB-C03-C16-PREMKT](../spec/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md)
- **Owning Spec Section:** [`RFC-C03-03` — Post-Budget-2026 Statutory Cost Engine & Expiry-Day Margin Shock Stress Test](../spec/components/C03_indian_rms_span_charges.md#rfc-c03-03--post-budget-2026-statutory-cost-engine--expiry-day-margin-shock-stress-test)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Seed bi-temporal Union Budget 2026 rates (`effective_from = 2026-04-01`: FUT STT `0.02% -> 0.05%`, OPT STT `0.10% -> 0.15%`) alongside historical Finance Act 2023 (`0.0125% / 0.0625%`) and Budget 2024 (`0.02% / 0.10%`) rows plus MCX CTT (`0.01%` fut sell, `0.05%` opt sell, `0.01%` exercised) and True-to-Label MCX (`₹2.10/L` fut, `₹41.80/L` opt) so `post_budget2026_net_expectancy` feeds directly into the Top-20 conviction scorer (`ADR-C16-05`). Couple with C20 Chaos Drill **`D20`** stress-testing simultaneous `+2%` expiry ELM, zero calendar-spread relief (index & single-stock), and `08:45 IST` fetch failure.
