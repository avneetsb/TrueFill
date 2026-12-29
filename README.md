# TrueFill — Autonomous Pure-Rust Algorithmic Trading, Research, Risk & Indian ITR Tax Platform

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE)
[![Rust 1.100.1 / Edition 2024](https://img.shields.io/badge/rust-1.100.1%20(Edition%202024)-orange.svg)](rust-toolchain.toml)
[![100% Free OSS](https://img.shields.io/badge/dependencies-100%25%20Free%20OSS-success.svg)](deny.toml)
[![Containerized](https://img.shields.io/badge/runtime-Docker%20Compose%20%2B%20Apple%20Silicon%20Native-2496ED.svg)](compose.yaml)
[![GHCR Multi-Arch](https://img.shields.io/badge/GHCR-amd64%20%7C%20arm64-2088FF.svg)](docs/RELEASE_PROCESS.md)
[![OpenAPI 3.1](https://img.shields.io/badge/OpenAPI-3.1-6BA539.svg)](docs/API.md)

**TrueFill** is a **solo-maintained, pure-Rust autonomous algorithmic trading, research, risk, and Indian ITR tax platform** built for **NSE, BSE, NFO, BFO, and MCX** on top of `rust-app-scaffold v1.2.3` (Edition 2024, 100% free open-source dependencies, zero-bypass branch governance, and multi-arch GHCR releases).

> **North Star Mission:** Consistent net profitability strictly after real L5 depth slippage, broker RTT latency, SEBI 50:50 & peak-margin rules, Indian statutory charges (including Union Budget 2026 STT), and ITR taxes — while holding active weekday operator time to **`<= 15 min/day`** and weekly governance review to **`<= 60 min/week`**.

---

## Architecture Overview

```mermaid
flowchart LR
  User["Solo Operator (Tailnet HTTPS PWA / CLI)"] --> Ingress["truefill-ingress (Caddy 2 :80/:443)"]
  Ingress --> UI["truefill-ui (React 19 + shadcn/ui + 102 Paper Screens)"]
  Ingress --> API["truefill-api-gateway (Axum + OpenAPI 3.1 + 150ms WS + /oob-kill/*)"]
  Ingress --> ML["truefill-ml-service (Pure-Rust ML / Metal + AMX)"]
  Ingress -. "profile: studio (localhost)" .-> Studio["factory-control (:3099)"]
  Ingress -. "profile: obs" .-> Grafana["truefill-grafana (/grafana/)"]

  API --> DB["truefill-db (PostgreSQL 17 + pgvector + pg_duckdb)"]
  API --> Redis["truefill-redis (Valkey 8.1)"]
  API --> NATS["truefill-nats (NATS Core + JetStream 2.15)"]
  API --> OpenBao["truefill-openbao (KVv2 + Transit Ed25519)"]
  API --> Watchdog["tf-watchdog (Native P-Core SHM /tf_kill_watchdog_v1)"]

  NATS --> Engine["tf-trading-engine (C09 Deterministic Kernel + C02/C03/C16/C18/C19)"]
  Ingestor["tf-market-ingestor (C01 3-Broker 4-Lane WS + C13 Bronze/Silver)"] --> NATS
  NATS --> Worker["truefill-event-worker (C08/C10/C11/C12/C13/C21/C22/C23)"]
  Research["tf-research-worker (C04/C14/C17 Isolated E-Core + Metal)"] --> DB

  Ingestor --> Egress["truefill-egress (Envoy 1.40 Static-IP Allowlist :3128)"]
  Engine --> Egress
  Watchdog --> Egress
  Worker --> Egress
  Egress --> Brokers["Dhan (F&O) | Zerodha (EQ) | Fyers (MCX) | NSE/BSE/MCX"]

  Prom["truefill-prometheus"] --> API
  Prom --> Engine
  Prom --> Worker
  Grafana --> Prom
  Grafana --> Tempo["truefill-tempo (OTLP :4318)"]
```

## Quick Start (Zero Host Toolchain Dependency)

Only **Docker Engine + Docker Compose v2** is required on the host machine (with optional native Apple Silicon `aarch64-apple-darwin` compilation for P-core/Metal daemons in Phase 0–3):

```bash
# 1. Install local Git guardrails (blocks direct commits/pushes to main)
make install-hooks

# 2. Sync .env non-destructively from .env.example & start lean containerized stack
make bootstrap

# 3. Optional overlays & profiles
make up-obs           # Prometheus + Grafana + Tempo + Alertmanager
make up-llm           # Local Ollama LLM inference (--profile llm)
make up-studio        # Interactive Factory Studio control plane (127.0.0.1:3099)
make up-prod-tailnet  # Hardened production stack over private Tailscale HTTPS
make up-prod-public   # Hardened production stack with Caddy Let's Encrypt TLS

# 4. Branch-protected development via isolated worktrees & pull requests
cargo factory tx begin my-feature --from-origin
cargo factory tx pr my-feature --title "feat(core): add fixed-point Price and Paise" --auto-merge

# 5. Run every architecture, docs, Mermaid, lifecycle, migration, OSS license, and test gate
make check
```

## TrueFill Specification & Implementation Suite (106 Interlinked Docs)

Start at [docs/README.md](docs/README.md) (Master Specification Hub & Scaffold Guide Index) or browse the live [GitHub Wiki](https://github.com/avneetsb/TrueFill/wiki):

| Suite | Contents | Link |
|---|---|---|
| **Master Specification Hub** | Complete 106-doc map, system constants, component directory & scaffold guides | [docs/README.md](docs/README.md) |
| **System Architecture** | End-to-end topology, `< 36.21 µs` budget, 4-lane WS, Top-20 MIS allocator, `~15 GB/yr` storage | [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) |
| **Development Lifecycle & Exit Gates** | 18-stage Agentic Lifecycle, Phase 0–4 DAG, 6-tier test pyramid | [docs/DEVELOPMENT_LIFECYCLE.md](docs/DEVELOPMENT_LIFECYCLE.md) |
| **Recursive Beads Implementation Plan** | Root epic `tf-root`, Phases 0–4 (`370` Beads, `298` `< 5 min` atomic tasks, `6` spikes, `8` human gates) | [docs/implementation_plan/README.md](docs/implementation_plan/README.md) |
| **Machine-Synced Bead Dependency Ledger** | Acyclic DAG table & traceability matrix (`C01–C23`, `m0007–m0024`, `D01..D20`) | [docs/implementation_plan/BEAD_DEPENDENCY_LEDGER.md](docs/implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Bundled Paper UI Design Book** | `102` full-page scrollable screens (`16` pages), `93` tokens, `20` shared components, `102`-page PDF | [docs/design/paper/README.md](docs/design/paper/README.md) |
| **Engineering Pillars & Libraries** | 11 cross-cutting pillars + 5 live-verified Rust/npm library deep-dives | [docs/pillars/PRD_SOLO_PROFITABILITY_MISSION.md](docs/pillars/PRD_SOLO_PROFITABILITY_MISSION.md) · [docs/pillars/libraries/README.md](docs/pillars/libraries/README.md) |
| **Master ADR & RFC Index** | All **93 ADRs** and **58 RFCs** with direct component links | [docs/ADR_RFC_INDEX.md](docs/ADR_RFC_INDEX.md) |
| **Living Context & Ledgers** | Single-read agent orientation, decision ledger, pitfalls ledger & style guide | [docs/context/PROJECT_CONTEXT.md](docs/context/PROJECT_CONTEXT.md) · [docs/context/DECISION_LEDGER.md](docs/context/DECISION_LEDGER.md) · [docs/context/PITFALLS_LEDGER.md](docs/context/PITFALLS_LEDGER.md) · [docs/STYLE_GUIDE.md](docs/STYLE_GUIDE.md) |
| **Solo Day-2 Ops & Runbooks** | TrueFill weekday/weekly/FY solo runbook + 6 scaffold operational runbooks | [docs/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md](docs/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) · [docs/runbooks/README.md](docs/runbooks/README.md) |

## Live Endpoints (All Routed via Caddy Ingress)

| Surface | URL | Profile |
|---------|-----|---------|
| **Operator Command Center UI (PWA)** | `http://127.0.0.1:8080/` | Lean (Default) |
| **API Gateway Health / Readiness / Metrics** | `http://127.0.0.1:8080/healthz`, `/readyz`, `/metrics` | Lean (Default) |
| **OpenAPI 3.1 Specs** | `/openapi.json`, `/openapi/ml.json` | Lean (Default) |
| **Factory Studio Control Plane** | `http://127.0.0.1:3099/` (or `/studio-api/*` in dev) | `--profile studio` |
| **Grafana Dashboards & Tempo Traces** | `http://127.0.0.1:8080/grafana/` | `--profile obs` |
| **Prometheus Metrics & Rules** | `http://127.0.0.1:8080/prometheus/` | `--profile obs` |
| **Alertmanager (Forwarding to `app-notify`)** | `http://127.0.0.1:8080/alerts/` | `--profile obs` |
| **Local LLM Inference (Ollama)** | `http://127.0.0.1:11434/` | `--profile llm` |

## Solo Factory Operations

```bash
make contracts          # Export OpenAPI 3.1 JSON specs & regenerate TypeScript DTOs
make env-sync           # Non-destructively append missing .env.example keys into .env
make verify             # Compact Software Factory Verifier v4 (12 checks + repair hints)
make graph              # Pure-Rust workspace dependency & symbol blast-radius graph
make check-migrations   # Syn AST analyzer for destructive SQL in migration up() methods
make doctor             # Plain-English stack, .env, contract & transaction health check
make snapshot           # Reversible Git + DB safety snapshot
make restore-drill      # Verify backup archive integrity inside ephemeral tmpfs Postgres
make deploy-solo        # Zero-downtime deploy with :rollback tags, health gate & rollback
make doctor-prod        # Zero-secret-leak production readiness audit
make cut-release        # Prepare SemVer release (VERSION=1.3.0, syncs Cargo.lock & package-lock)
make mcp                # Launch 22-tool stdio MCP v3 server for agent harnesses
```

## Platform Governance & Guidelines

- [docs/GIT_WORKFLOW.md](docs/GIT_WORKFLOW.md) — Strict zero-bypass PR-only rulesets & `cargo factory tx` workflow
- [docs/RELEASE_PROCESS.md](docs/RELEASE_PROCESS.md) — Multi-arch GHCR publishing, Cosign, SBOM & `cut-release.sh`
- [docs/PRODUCTION_OPS.md](docs/PRODUCTION_OPS.md) — Tailscale/Caddy prod overlays, backups & restore drills
- [docs/ENGINEERING_GUIDELINES.md](docs/ENGINEERING_GUIDELINES.md) — Pooling, caching, SQL, config drift & testing rules
- [AGENTS.md](AGENTS.md) — Canonical agentic engineering rules & 18-stage lifecycle
