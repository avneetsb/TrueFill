# TrueFill Wiki

Welcome to the official documentation wiki for **TrueFill** — a solo-maintained, pure-Rust (`1.100.1` Edition 2024) autonomous algorithmic trading, quantitative research, Indian RMS/SPAN risk, and Indian ITR tax platform for **NSE, BSE, NFO, BFO, and MCX**.

## TrueFill Platform Architecture

```mermaid
flowchart LR
  User["Solo Operator (Tailnet HTTPS PWA / tf-cli)"] --> Ingress["truefill-ingress (Caddy 2 :80/:443)"]
  Ingress --> UI["truefill-ui (React 19 + shadcn/ui + 102 Paper Screens)"]
  Ingress --> API["truefill-api-gateway (Axum + OpenAPI 3.1 + 150ms WS + /oob-kill/*)"]
  Ingress --> ML["truefill-ml-service (forust-ml + Candle Metal/AMX :3001)"]
  Ingress -. "profile: obs" .-> Grafana["truefill-grafana (/grafana/)"]
  API --> DB["truefill-db (PostgreSQL 17 + pgvector + pg_duckdb)"]
  API --> Redis["truefill-redis (Valkey 8.1)"]
  API --> NATS["truefill-nats (NATS Core + JetStream 2.15)"]
  API --> OpenBao["truefill-openbao (KVv2 + Transit Ed25519)"]
  API --> Watchdog["tf-watchdog (POSIX SHM /tf_kill_watchdog_v1)"]
  Ingestor["tf-market-ingestor (C01 3-Broker 4-Lane WS)"] --> NATS
  NATS --> Engine["tf-trading-engine (C09 Deterministic Kernel)"]
  Engine <--> Watchdog
  NATS --> Worker["truefill-event-worker (C08/C10/C11/C12/C13/C21/C22/C23)"]
  Research["tf-research-worker (C04/C14/C17 Isolated)"] --> DB
  GHCR["GHCR Multi-Arch (8 Signed Packages)"] -. "make up-ghcr" .-> UI
```

## Wiki Navigation

| Page | Covers |
|------|--------|
| [[Getting Started\|Getting-Started]] | Zero-compile `make up-ghcr`, local bootstrap, Apple Silicon hybrid mode, Tailnet PWA |
| [[Architecture Overview\|architecture-overview]] | 24 components (`C01..C23 + UI`), 22 `tf-*` + 23 foundation crates, 2-crate `unsafe` quarantine, network topology |
| [[Production Solo Ops & GHCR\|Production-Solo-Ops-and-GHCR]] | `compose.prod.yaml` (OpenBao Raft+TLS, `tailnet`/`public`), `--profile backup`, **8 multi-arch GHCR packages**, `doctor-prod.sh` |
| [[Day-2 Solo Runbooks\|Day-2-Solo-Runbooks]] | Weekday `<= 15 min` / Sunday `<= 60 min` trading ops + 6 copy-paste infrastructure DR runbooks |
| [[Git Workflow & Branch Governance\|Git-Workflow-and-Branch-Governance]] | Zero-bypass Rulesets + classic `main` protection, CodeQL, Secret Scanning Push Protection, `cargo factory tx` |
| [[Engineering Guidelines & Pitfalls\|Engineering-Guidelines-and-Pitfalls]] | Fixed-point precision, caching, pooling, `m0001..m0024` migrations, `ARCH-01..14` + 32 foundation `arch-tests` |
| [[Security, Secrets & Docker\|Security-Secrets-and-Docker]] | OpenBao KVv2 + Transit Ed25519 certs, Envoy `:3128` static-IP allowlist, blocking Trivy + Cosign/SBOM/SLSA |
| [[Observability & Background Jobs\|Observability-and-Background-Jobs]] | `--profile obs`, Prometheus/Grafana/Tempo/Alertmanager, C11 3-lane scheduler & 18 market-rule updaters |
| [[Software Factory & Lifecycle\|Software-Factory-and-Lifecycle]] | 18-stage lifecycle, `tf-*` Beads (`370` tasks), Verifier, `graph`, `patch`, 22-tool stdio MCP server |
| [[Factory Studio & Blueprints\|Factory-Studio-and-Blueprints]] | Opt-in non-production `factory-control` dev workbench, Doctor checklist, Blueprints & Time Machine |
| [[CI/CD & Operations\|CI-CD-and-Operations]] | `CI Gate`, `pr-hygiene.yml`, `security.yml`, `release.yml` (8 GHCR packages), `rollback.yml`, `wiki-sync.yml` |

## TrueFill Specification & Plan Links

- [Repository on GitHub](https://github.com/avneetsb/TrueFill)
- [TrueFill Master Specification Hub (`docs/README.md` — 106 Docs)](https://github.com/avneetsb/TrueFill/blob/main/docs/README.md)
- [TrueFill System Architecture (`docs/ARCHITECTURE.md`)](https://github.com/avneetsb/TrueFill/blob/main/docs/ARCHITECTURE.md)
- [Component Specs, Sub-Specs & Pillars (`docs/spec/`)](https://github.com/avneetsb/TrueFill/blob/main/docs/spec/README.md)
- [ADR & RFC Registry (`docs/adr/ADR_RFC_INDEX.md`)](https://github.com/avneetsb/TrueFill/blob/main/docs/adr/ADR_RFC_INDEX.md) · [ADRs (`docs/adr/`)](https://github.com/avneetsb/TrueFill/blob/main/docs/adr/README.md) · [RFCs (`docs/rfc/`)](https://github.com/avneetsb/TrueFill/blob/main/docs/rfc/README.md)
- [Development Lifecycle (`docs/lifecycle/DEVELOPMENT_LIFECYCLE.md`)](https://github.com/avneetsb/TrueFill/blob/main/docs/lifecycle/DEVELOPMENT_LIFECYCLE.md)
- [Recursive Beads Implementation Plan (`370` Beads)](https://github.com/avneetsb/TrueFill/blob/main/docs/implementation_plan/README.md)
- [Paper UI Design Book (`102` Screens)](https://github.com/avneetsb/TrueFill/blob/main/docs/design/paper/README.md)
- [Releases & 8 Multi-Arch GHCR Packages](https://github.com/avneetsb/TrueFill/releases)
- [MIT / Apache-2.0 License](https://github.com/avneetsb/TrueFill/blob/main/LICENSE)
- [Canonical Agent Rules (`AGENTS.md`)](https://github.com/avneetsb/TrueFill/blob/main/AGENTS.md)
