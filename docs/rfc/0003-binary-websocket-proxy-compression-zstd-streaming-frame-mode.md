# RFC-0003: Binary WebSocket Proxy Compression (`zstd` Streaming Frame Mode)

- **Original ID:** `RFC-C01-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C01 Brokers](../spec/components/C01_broker_gateway_market_data.md)
- **Owning Spec Section:** [`RFC-C01-02` — Binary WebSocket Proxy Compression (`zstd` Streaming Frame Mode)](../spec/components/C01_broker_gateway_market_data.md#rfc-c01-02--binary-websocket-proxy-compression-zstd-streaming-frame-mode)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Open Parameters:** Frame batch size (`16` vs `64` `TickL5` structs = `4 KiB` vs `16 KiB`), dictionary training cadence, and remote WAN/VPN bandwidth threshold (`< 5 Mbps`).
- **Experimental Protocol:** Benchmark CPU overhead vs bandwidth savings for remote WAN/VPN PWA clients subscribing to `500` active option contracts at peak expiry rate (`5_000` conflated ticks/sec).
- **Graduation Criteria:** Achieves `>= 3.0x` wire bandwidth reduction while keeping proxy encode latency `< 200 µs` p99 on `api-gateway`.
