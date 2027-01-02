# ADR-0007: Fixed-Point `Price(i64)` (`1e-4`) and 128-Byte Aligned 256-Byte `TickL5`

- **Original ID:** `ADR-C01-01`
- **Status:** Proposed
- **Component:** [C01 Brokers](../spec/components/C01_broker_gateway_market_data.md)
- **Owning Spec Section:** [`ADR-C01-01` — Fixed-Point `Price(i64)` (`1e-4`) and 128-Byte Aligned 256-Byte `TickL5`](../spec/components/C01_broker_gateway_market_data.md#adr-c01-01--fixed-point-pricei64-1e-4-and-128-byte-aligned-256-byte-tickl5)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Indian equities and F&O trade on `₹0.05` ticks (and MCX commodities vary down to `₹0.01` / `₹0.05`). IEEE-754 `f64` introduces rounding drift in spreads, deduplication hashes, and PnL sums. Additionally, Apple Silicon M-series chips use **128-byte L1/L2 cache lines** (unlike x86's 64-byte lines); unaligned structs cause false sharing across P-core SPSC ring buffers.
- **Decision:** Represent all prices as `Price(i64)` scaled by `10_000` (`₹0.05 = 500`), ledger sums as `Paise(i64)` (`₹1.00 = 100`), and lay out `TickL5` as `#[repr(C, align(128))]` totaling exactly `256` bytes (two full cache lines).
- **Alternatives Considered:** (1) `f64` prices — rejected due to binary float inaccuracy and unstable dedup hashing; (2) `rust_decimal` (16 bytes/price) — rejected because it inflates `TickL5` past `400` bytes and disables single-cycle integer SIMD; (3) `align(64)` — rejected due to Apple Silicon cache-line false sharing.
- **Quantified Consequences:** Exact integer equality/hashing (`0` rounding errors), `0` heap allocations per tick, `< 20 µs` p99 decode+agg latency, and clean `256 B` stride across SPSC rings and Arrow batch builders.
- **Reversibility:** Low (foundational wire/storage contract shared with C02, C09, C13, C15); requires versioned migration if ever changed.
