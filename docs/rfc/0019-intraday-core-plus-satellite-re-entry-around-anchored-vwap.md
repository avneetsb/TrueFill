# RFC-0019: Intraday Core + Satellite Re-Entry Around Anchored VWAP

- **Original ID:** `RFC-C07-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C07 Position](../spec/components/C07_position_management.md)
- **Owning Spec Section:** [`RFC-C07-02` — Intraday Core + Satellite Re-Entry Around Anchored VWAP](../spec/components/C07_position_management.md#rfc-c07-02--intraday-core--satellite-re-entry-around-anchored-vwap)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Add an optional v1.1 `CoreSatelliteSpec` that retains a `50%` core trend tranche while trimming `50%` at `+2.5 * ATR` overextension above Anchored VWAP and re-adding strictly once price pulls back to within `0.5 * ATR` of Anchored VWAP with C05 continuation `p >= 0.60` and House-Money stop protection intact.
