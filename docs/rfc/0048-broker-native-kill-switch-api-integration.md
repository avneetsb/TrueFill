# RFC-0048: Broker-Native Kill Switch API Integration

- **Original ID:** `RFC-C19-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C19 Kill Switch](../spec/components/C19_failsafe_kill_switch.md)
- **Owning Spec Section:** [`RFC-C19-02` — Broker-Native Kill Switch API Integration](../spec/components/C19_failsafe_kill_switch.md#rfc-c19-02--broker-native-kill-switch-api-integration)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Standardize an optional Phase-4 hook calling broker-side account lock endpoints (where offered by Dhan/Zerodha/Fyers) during `Global FLATTEN_ALL` to lock order entry at the broker server itself.
