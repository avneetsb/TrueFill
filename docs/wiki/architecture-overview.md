# TrueFill Architecture Overview

**TrueFill** is a pure-Rust (`1.100.1`, Edition 2024) libraries-first monorepo combining **21 foundation `app-*` crates** + `arch-tests` + `xtask` with **22 TrueFill domain/hardware `tf-*` crates** (`20` `#![forbid(unsafe_code)]` + `2` audited FFI leaves `tf-sys-apple` & `tf-shm`), **9 production binaries** (`7` services + `tf-watchdog` + `tf-cli`), `1` CI-only `tf-chaos-runner`, and a **React 19 + shadcn/ui dark-mode PWA** (`102` approved Paper UI screens, zero manual custom trade controls).

## Layered Architecture & Execution Topology

```mermaid
flowchart TB
  subgraph Foundation["Foundation & Platform Layer (21 app-* Crates)"]
    Core["app-core | app-config | app-telemetry | app-pools"]
    Ports["app-auth | app-secrets | app-cache | app-events | app-db | app-migrations (m0001..m0024)"]
    Ops["app-jobs (C11) | app-notify (C12) | app-storage | app-audit | app-io | app-webhooks | app-resilience"]
  end
  subgraph Domain["TrueFill Domain Layer (20 Safe tf-* Crates + 2 Audited FFI Leaves)"]
    Base["tf-core (Price/Paise/TickL5) | tf-black76 | tf-rules (C10) | tf-lakehouse (C13) | tf-brokers (C01) | tf-compute (C15)"]
    Exec["tf-oms (C02) | tf-rms (C03) | tf-constraints (C16) | tf-governance (C18/C19) | tf-kernel (C09 <36.21us)"]
    Alpha["tf-strategy (C04) | tf-ml (C05) | tf-regime (C06) | tf-position (C07) | tf-ledger (C08/C14) | tf-tax (C21) | tf-screener (C22) | tf-analytics (C23)"]
    FFI["Quarantined FFI Only: tf-sys-apple (Metal/AMX/16KiB) | tf-shm (/tf_kill_watchdog_v1 384B)"]
  end
  subgraph Runtime["Runtime Services & Native Apple Silicon Daemons"]
    PCore["Native P-Core: tf-market-ingestor | tf-trading-engine | tf-watchdog"]
    ECore["Native E-Core + Metal: tf-research-worker (C17 Isolated) | tf-ml-service"]
    Docker["Docker Internal Net: truefill-api-gateway | truefill-event-worker | truefill-migrator | truefill-ui"]
  end

  Foundation --> Domain
  Domain --> Runtime
  FFI --> Base
  FFI --> Exec
```

## Key Architectural Guarantees

- **One Engine Rule (`C09`, `ARCH-01`):** Backtest, ML training, optimization, paper, and live run the exact same deterministic pure-Rust `step()` kernel (`BTreeMap`-only state, `ChaCha8` RNG, `TFWL` CRC32C WAL).
- **Strict Perimeter Isolation:** Only `truefill-ingress` (Caddy 2 over private Tailscale HTTPS) terminates external operator traffic, and only `truefill-egress` (Envoy 1.40 `:3128` static SEBI-whitelisted IP) dials external brokers (`Dhan`, `Zerodha`, `Fyers`), Indian exchanges (`NSE`, `BSE`, `MCX`), and alerting endpoints (`Telegram`, `ntfy`).
- **Storage & Hardware Envelope:** `~15 GB/yr` live capture / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD) with zero-hardware-lock-in auto-sizing via `tf-cli host detect` (`infra/.env.host-auto`).

For full deep-dive architecture specs, see [docs/ARCHITECTURE.md](https://github.com/avneetsb/TrueFill/blob/main/docs/ARCHITECTURE.md) and [docs/spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md](https://github.com/avneetsb/TrueFill/blob/main/docs/spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md).
