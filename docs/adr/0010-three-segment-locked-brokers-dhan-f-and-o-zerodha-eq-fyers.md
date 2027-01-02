# ADR-0010: Three Segment-Locked Brokers (`Dhan=F&O`, `Zerodha=EQ`, `Fyers=MCX`) — Removing Redundant AngelOne & Upstox

- **Original ID:** `ADR-C01-04`
- **Status:** Proposed
- **Component:** [C01 Brokers](../spec/components/C01_broker_gateway_market_data.md)
- **Owning Spec Section:** [`ADR-C01-04` — Three Segment-Locked Brokers (`Dhan=F&O`, `Zerodha=EQ`, `Fyers=MCX`) — Removing Redundant AngelOne & Upstox](../spec/components/C01_broker_gateway_market_data.md#adr-c01-04--three-segment-locked-brokers-dhanfo-zerodhaeq-fyersmcx--removing-redundant-angelone--upstox)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Maintaining five concurrent retail broker adapters (`Dhan`, `Zerodha`, `AngelOne`, `Fyers`, `Upstox`) imposed redundant daily SEBI 2FA/TOTP auth failures, extra instrument-master sync pipelines, `2` additional `112 KiB` `zstd` Bronze dicts, and unnecessary surface area in Envoy allowlists and Protobuf codegen without adding unique asset-class execution capability or deeper historical coverage.
- **Decision:** Prune **`AngelOne`** and **`Upstox`** from all active adapter code, feature flags (`broker-{dhan,zerodha,fyers}` only), capability tables, auth flows, wire protocols, health checks, and `zstd` Bronze dicts (`3 × 112 KiB`). Lock execution strictly to three best-in-class segment specialists *(historical v1 default `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`, superseded by `ADR-C16-05` Top-20 conviction intraday MIS per broker, `<= 52` active live symbols total)*:
  1. **`Dhan = 1` → `NSE/BSE Equity & Index F&O (NFO/BFO)`:** 5-yr 1m expired rolling options (`/v2/charts/rollingoption` `ATM ± 10`), `25,000` L5 tokens, `25/s` order RPS, `₹20`/order, native hedge-basket margin.
  2. **`Zerodha = 2` → `NSE/BSE Cash Equities (EQ)`:** `₹0` Delivery brokerage, `0.03%`/`₹20` MIS, Kite v3 `9,000` L5 tokens, cleanest demat/CDSL holdings & Tax P&L.
  3. **`Fyers = 3` → `MCX Commodities (COM)`:** MCX expired/continuous F&O 1m Oct 2018+ (`cont_flag=1`/`oi_flag=1`), `10/s` historical RPS, `₹20`/order, HSM v3 + Protobuf TBT top-5 L5.
  Maintain **read-only live L5 WebSocket cross-subscription quorum** (`Dhan + Zerodha` on EQ/NFO, `Fyers + Dhan` on MCX) for `< 50 ms` failover and `>= 99.90%` real-tick completeness (`Sim = 255` unchanged).
- **Alternatives Considered:** (1) Retaining all 5 brokers for theoretical order-routing optionality — rejected due to `67%` higher daily auth/CAPTCHA babysitting overhead and zero unique segment/history advantage over `Dhan + Zerodha + Fyers`; (2) Single all-in-one broker — rejected because it eliminates read-only L5 feed quorum and forfeits Zerodha `₹0` EQ delivery and Fyers Oct-2018+ MCX continuous history.
- **Quantified Consequences:** Zero loss in data quality, failover SLA (`< 50 ms`), or historical depth (`5 yr` expired options + Oct-2018+ MCX continuous + cleanest EQ tax ledger); `40%` fewer daily auth failure surfaces, `40%` fewer `zstd` Bronze dicts (`5 → 3 × 112 KiB`), and simpler single-operator runbook (`<= 15 min/day`).
- **Reversibility:** High — `BrokerId` reserves `4..254`; any future broker re-enters cleanly as an additive `crates/tf-brokers/src/adapters/<name>.rs` module behind its own `broker-<name>` Cargo feature flag.
