# RFC-0018: Cost-Aware Dynamic Delta-Hedge Deadband Sizing

- **Original ID:** `RFC-C07-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C07 Position](../spec/components/C07_position_management.md)
- **Owning Spec Section:** [`RFC-C07-01` — Cost-Aware Dynamic Delta-Hedge Deadband Sizing](../spec/components/C07_position_management.md#rfc-c07-01--cost-aware-dynamic-delta-hedge-deadband-sizing)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Scale the Delta rebalance deadband dynamically as `band_delta = max(min_delta_band, k_cost * (spread_bps + fee_bps) / max(iv_daily_bps, 1.0))` (inspired by Whalley-Wilmott asymptotic hedging theory). In tight liquid index options during high IV, deadbands tighten to control gamma risk; in wide illiquid stock options during low IV, deadbands widen automatically to eliminate costly whipsaw hedges.
