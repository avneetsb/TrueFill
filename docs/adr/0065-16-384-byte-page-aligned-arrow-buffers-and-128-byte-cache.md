# ADR-0065: `16_384`-Byte Page-Aligned Arrow Buffers and `128`-Byte Cache-Line SPSC Rings

- **Original ID:** `ADR-C15-03`
- **Status:** Proposed
- **Component:** [C15 Compute](../spec/components/C15_apple_silicon_compute_engine.md)
- **Owning Spec Section:** [`ADR-C15-03` — `16_384`-Byte Page-Aligned Arrow Buffers and `128`-Byte Cache-Line SPSC Rings](../spec/components/C15_apple_silicon_compute_engine.md#adr-c15-03--16_384-byte-page-aligned-arrow-buffers-and-128-byte-cache-line-spsc-rings)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Standard x86 assumptions (`4_096`-byte pages and `64`-byte cache lines) fail silently on Apple Silicon: `newBufferWithBytesNoCopy` rejects 4 KiB-aligned buffers (forcing full `memcpy`s), and 64-byte-padded atomics still share a single 128-byte M-series cache line, causing severe cross-core bounce latency.
- **Decision:** Enforce `16_384`-byte page alignment (`PageAlignedAllocator`) for Arrow/Metal zero-copy shared buffers and `#[repr(C, align(128))]` on both `SpscRing128` atomics and `TickL5` payloads.
- **Alternatives Considered:** (1) Standard 64-byte Arrow allocation + copy to `MTLBuffer` (rejected: doubles peak Unified Memory consumption and stalls memory bandwidth).
- **Consequences:** True zero-copy CPU↔GPU Unified Memory sharing and sub-microsecond P-core SPSC ring handoff.
