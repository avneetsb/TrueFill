# RFC-0049: Monthly Live-Shadow Operator Fire Drill

- **Original ID:** `RFC-C20-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C20 Chaos](../spec/components/C20_chaos_verification_harness.md)
- **Owning Spec Section:** [`RFC-C20-01` — Monthly Live-Shadow Operator Fire Drill](../spec/components/C20_chaos_verification_harness.md#rfc-c20-01--monthly-live-shadow-operator-fire-drill)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** Emergency procedures and out-of-band credentials decay silently when they are only exercised during initial setup.
- **Proposal:** Schedule a `10`-minute monthly off-market `PAPER_SHADOW` exercise where the operator manually pulls Telegram `/kill`, CLI `truefill kill`, and UI `/oob-kill/trip`, then completes the 2-step TOTP re-arm to keep human muscle memory and notification credentials verified.
