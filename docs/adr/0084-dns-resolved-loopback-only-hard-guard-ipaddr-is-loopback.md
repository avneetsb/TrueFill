# ADR-0084: DNS-Resolved Loopback-Only Hard Guard (`IpAddr::is_loopback()`)

- **Original ID:** `ADR-C20-02`
- **Status:** Proposed
- **Component:** [C20 Chaos](../spec/components/C20_chaos_verification_harness.md)
- **Owning Spec Section:** [`ADR-C20-02` — DNS-Resolved Loopback-Only Hard Guard (`IpAddr::is_loopback()`)](../spec/components/C20_chaos_verification_harness.md#adr-c20-02--dns-resolved-loopback-only-hard-guard-ipaddris_loopback)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (Pending User Review)
- **Context:** Misconfigured `.env` files during chaos testing have triggered real broker outages and financial losses across trading firms.
- **Decision:** Enforce `LoopbackOnlyEndpoint::parse_and_resolve()` on every URL dialed by `tf-chaos` (rejecting non-loopback IPs and `https://`/`wss://` with exit code `4`) and ban `tf-chaos` from production service dependency graphs via `arch-tests`.
- **Alternatives Considered:** Environment flag warning only (rejected: human copy-paste error happens).
- **Consequences:** Physically impossible to fire chaos traffic at live brokers.
