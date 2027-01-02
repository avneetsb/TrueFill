# RFC-0008: MCX Commodity Tender-Period & Staggered Delivery Guardrails

- **Original ID:** `RFC-C03-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C03 RMS](../spec/components/C03_indian_rms_span_charges.md)
- **Owning Spec Section:** [`RFC-C03-01` — MCX Commodity Tender-Period & Staggered Delivery Guardrails](../spec/components/C03_indian_rms_span_charges.md#rfc-c03-01--mcx-commodity-tender-period--staggered-delivery-guardrails)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Mirror NSE single-stock physical delivery ramps onto MCX deliverable futures (`GOLD`, `GOLDM`, `SILVER`, `CRUDEOIL`, `NATURALGAS`) using C10 tender-period dates (`T-5: 25%`, `T-4: 50%`, `T-3: 75%`, `T-2: 100%` + auto-square-off at `T-2 21:00 IST`), preventing accidental physical warehouse tender allocation.
