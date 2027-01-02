# ADR-0033: Decreasing House-Money Pyramiding & Default Anti-Martingale Block

- **Original ID:** `ADR-C07-01`
- **Status:** Proposed
- **Component:** [C07 Position](../spec/components/C07_position_management.md)
- **Owning Spec Section:** [`ADR-C07-01` — Decreasing House-Money Pyramiding & Default Anti-Martingale Block](../spec/components/C07_position_management.md#adr-c07-01--decreasing-house-money-pyramiding--default-anti-martingale-block)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Equal-size pyramiding pushes average entry dangerously close to current price, and martingale averaging down on losers is the leading cause of systematic account blowups.
- **Decision:** Enforce decreasing tranche weights (`[1.0, 0.5, 0.25]`), require exact integer-paise breakeven lock (`>= 0` net of exit costs) plus combined worst-case risk `<= 1.0R` before unlocking Tranche `k+1`, and set `allow_averaging_down = false` as a hard default requiring dual C07+C16 opt-in and strict bounded grid caps.
- **Alternatives Considered:** Unconstrained signal-based scaling or open-ended recovery grids (rejected: unbounded tail-loss risk).
- **Consequences:** Captures asymmetric convexity on trend days while strictly capping downside losses.
