# ADR-0063: Hybrid Native macOS ARM64 Workers + Docker Compose Stateful Infrastructure

- **Original ID:** `ADR-C15-01`
- **Status:** Proposed
- **Component:** [C15 Compute](../spec/components/C15_apple_silicon_compute_engine.md)
- **Owning Spec Section:** [`ADR-C15-01` — Hybrid Native macOS ARM64 Workers + Docker Compose Stateful Infrastructure](../spec/components/C15_apple_silicon_compute_engine.md#adr-c15-01--hybrid-native-macos-arm64-workers--docker-compose-stateful-infrastructure)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** `rust-app-scaffold` ships a clean Docker Compose stack for Postgres, Valkey, NATS, OpenBao, Envoy, Prometheus, and UI, yet macOS Docker Desktop runs Linux inside a VM that strips access to Apple Metal GPU, Unified Memory zero-copy, and Apple AMX/Accelerate while adding network/timer jitter.
- **Decision:** Keep all stateful infrastructure and UI inside Docker Compose, and execute the four compute/latency Rust services (`trading-engine`, `market-ingestor`, `research-worker`, `ml-service`) natively as `aarch64-apple-darwin` host processes communicating over `127.0.0.1`, while maintaining full portable Linux container builds via `CpuSimdBackend` for CI and cloud deployment.
- **Alternatives Considered:** (1) Pure Docker on macOS (rejected: forfeits 10×–30× Metal/AMX speed and P-core determinism). (2) Native Homebrew installation of Postgres/Valkey/NATS/OpenBao (rejected: loses `rust-app-scaffold` reproducibility and clean container isolation).
- **Consequences:** Peak Apple Silicon performance locally with zero sacrifice to CI or Linux portability.
