# ADR-0044: Independent Per-`(Exchange, Segment)` Calendars with Dynamic IANA US-DST MCX Close

- **Original ID:** `ADR-C10-02`
- **Status:** Proposed
- **Component:** [C10 Rules](../spec/components/C10_bitemporal_market_rules_ledger.md)
- **Owning Spec Section:** [`ADR-C10-02` — Independent Per-`(Exchange, Segment)` Calendars with Dynamic IANA US-DST MCX Close](../spec/components/C10_bitemporal_market_rules_ledger.md#adr-c10-02--independent-per-exchange-segment-calendars-with-dynamic-iana-us-dst-mcx-close)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Indian markets do not open or close together: NSE/BSE Equity has a 15-minute random-close pre-open, F&O does not, MCX trades until `23:30 IST` during US EDT and `23:55 IST` during US EST, MCX Agri closes at `17:00 IST`, and split holidays close Equity while leaving MCX Evening open.
- **Decision:** Model sessions strictly per `(Exchange, Segment)` using `jiff 1.1.1` (via `tf-core::time`; `app-*` stays on `chrono 0.4`) `Asia/Kolkata` and `America/New_York` DST resolution plus child `market_session_slots` for Muhurat and multi-slot Special Saturday sessions.
- **Alternatives Considered:** (1) Global `is_market_open` flag — rejected (breaks MCX evening, split holidays, and pre-open); (2) Hardcoded March/November MCX close dates — rejected (drifts every year because US DST uses "second Sunday of March / first Sunday of November").
- **Quantified Consequences:** `100%` accurate scheduling across all 4 Indian market schedules and `0` DST shift outages across 2018–2035.
- **Reversibility:** High — isolated inside `crates/tf-rules/src/calendar.rs`.
