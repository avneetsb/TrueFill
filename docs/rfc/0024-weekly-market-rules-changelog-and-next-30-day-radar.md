# RFC-0024: Weekly "Market Rules Changelog & Next-30-Day Radar" Operator Card

- **Original ID:** `RFC-C10-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C10 Rules](../spec/components/C10_bitemporal_market_rules_ledger.md)
- **Owning Spec Section:** [`RFC-C10-01` — Weekly "Market Rules Changelog & Next-30-Day Radar" Operator Card](../spec/components/C10_bitemporal_market_rules_ledger.md#rfc-c10-01--weekly-market-rules-changelog--next-30-day-radar-operator-card)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Open Parameters:** Digest schedule (candidate: Sunday `18:00 IST`), minimum materiality filter (`all circulars` vs `only instruments in active watchlists/positions`), and UI diff formatting (side-by-side old vs new fee/lot table).
- **Experimental Protocol:** Generate weekly summary payloads from `bitemporal_contract_rules`, `bitemporal_fee_schedules`, `bitemporal_tax_rules`, and `corporate_actions` over 8 live weeks and evaluate operator noise vs actionable catch rate in [C12](../spec/components/C12_notification_alerting_engine.md) digest cards.
- **Graduation Criteria:** `100%` of upcoming lot/expiry/fee/tax changes caught `>= 7 days` ahead with `< 1` false-positive alert per month.
