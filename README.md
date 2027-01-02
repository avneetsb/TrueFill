# TrueFill — Autonomous Pure-Rust Algorithmic Trading, Research, Risk & Indian ITR Tax Platform

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE)
[![Rust 1.100.1 / Edition 2024](https://img.shields.io/badge/rust-1.100.1%20(Edition%202024)-orange.svg)](rust-toolchain.toml)
[![100% Free OSS](https://img.shields.io/badge/dependencies-100%25%20Free%20OSS-success.svg)](deny.toml)
[![Runtime](https://img.shields.io/badge/runtime-Docker%20Compose%20%2B%20Apple%20Silicon%20Native-2496ED.svg)](compose.yaml)
[![GHCR Multi-Arch](https://img.shields.io/badge/GHCR-amd64%20%7C%20arm64-2088FF.svg)](docs/RELEASE_PROCESS.md)
[![OpenAPI 3.1](https://img.shields.io/badge/OpenAPI-3.1-6BA539.svg)](docs/API.md)

**TrueFill** is a **solo-maintained, pure-Rust autonomous algorithmic trading, quantitative research, Indian RMS/SPAN risk, and Indian ITR tax platform** engineered for **NSE, BSE, NFO, BFO, and MCX**. Built with 100% free open-source dependencies, strict compile-time architectural guardrails (`ARCH-01..ARCH-14`), zero-bypass branch governance, and signed multi-arch GHCR releases.

> **North Star Mission:** Deliver consistent net profitability strictly after real L5 order-book slippage, broker RTT latency, SEBI 50:50 & 4-snapshot peak-margin rules, Indian statutory charges (including Union Budget 2026 STT: `0.05%` FUT / `0.15%` OPT), and ITR taxes — while keeping active weekday operator time to **`<= 15 min/day`** and weekly governance review to **`<= 60 min/week`**.

---

## Architecture Overview

```mermaid
flowchart LR
  User["Solo Operator (Tailnet HTTPS PWA / tf-cli)"] --> Ingress["truefill-ingress (Caddy 2 :80/:443)"]
  Ingress --> UI["truefill-ui (React 19 + shadcn/ui + 102 Paper Screens)"]
  Ingress --> API["truefill-api-gateway (Axum + OpenAPI 3.1 + 150ms WS + /oob-kill/*)"]
  Ingress --> ML["truefill-ml-service (forust-ml + Candle Metal/AMX :3001)"]
  Ingress -. "profile: obs" .-> Grafana["truefill-grafana (/grafana/)"]

  API --> DB["truefill-db (PostgreSQL 17 + pgvector + pg_duckdb)"]
  API --> Redis["truefill-redis (Valkey 8.1 RESP3)"]
  API --> NATS["truefill-nats (NATS Core + JetStream 2.15)"]
  API --> OpenBao["truefill-openbao (KVv2 + Transit Ed25519)"]
  API --> Watchdog["tf-watchdog (Native P-Core SHM /tf_kill_watchdog_v1)"]

  Ingestor["tf-market-ingestor (C01 3-Broker 4-Lane WS + C13 Bronze/Silver)"] --> NATS
  NATS --> Engine["tf-trading-engine (C09 Deterministic Kernel + C02/C03/C16/C18/C19)"]
  Engine <--> Watchdog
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

## Core System Capabilities

| Domain | TrueFill Specification & Enforced Guarantees |
|---|---|
| **Markets & 3 Segment-Locked Brokers** | `Dhan = 1` (NSE/BSE F&O), `Zerodha = 2` (Cash EQ), `Fyers = 3` (MCX Commodities), `Sim = 255`; 4 segregated WebSocket lanes (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`); 100% pure intraday `MIS`, zero CAS auction windows, zero overnight carry (`ADR-C01-04..05`, `ADR-C02-06`). |
| **Unified Deterministic Kernel (`C09`)** | Single pure-Rust `step()` state machine shared identically across Backtest, ML Training, Optimization, Paper, and Live (`< 36.21 µs` dispatch budget); fixed-point `Price(i64)` (`1e-4` INR) & `Paise(i64)` (`1e-2` INR) with `i128` intermediates; `TFWL` CRC32C WAL + bit-identical replay. |
| **OMS, RMS & Top-20 MIS Allocator (`C02`, `C03`, `C16`)** | 11-state OMS FSM (`Ambiguous` recovery), mandatory collared marketable limits (`MPP`), exchange-resident `Disaster SL-L`, SEBI `OTR <= 35:1` brake, 16-scenario SPAN + `+2%` expiry ELM + zero expiry calendar-spread benefit, `08:45 IST` pre-market per-broker risk derivation, Top-20 decreasing-conviction allocator (`ADR-C03-05`, `ADR-C16-05`). |
| **Human Sovereignty & Kill Switch (`C18`, `C19`, `C20`)** | Every live opening order requires a valid `283 B` OpenBao Ed25519 `TRUEFILL-CERT-V1` certificate (`< 200 ns` check); standalone `tf-watchdog` over `384 B` POSIX SHM `/tf_kill_watchdog_v1` (`< 10 ns` `AtomicU64`, `< 5 s` emergency cancel); **20 loopback Chaos Drills (`D01..D20`)** mandatory before risking ₹1. |
| **Bi-Temporal Rules & Medallion Lakehouse (`C10`, `C13`, `C22`, `C23`)** | PostgreSQL 17 `EXCLUDE USING gist` bi-temporal `2021–2026+` rules corpus (`< 25 MB`) fed by **18 automated updaters**; embedded Arrow + Parquet + DataFusion (`CompactL5Codec` v2 + `DeltaTickDedup`, `~15 GB/yr` live / `~29 GB` 5-yr bootstrap / `<= 45 GB` cap on `256 GB` SSD); C22 autonomous screener & C23 4-stage fail-closed readiness gates. |
| **Alpha Discovery, ML & Closed-Loop RL (`C04`, `C05`, `C06`, `C07`, `C08`, `C14`, `C15`, `C17`)** | Pure-Rust `forust-ml` + `Candle` Metal/AMX + `ndarray` + `faer`; single shared causal feature pipeline (`tf-strategy`); trigger-locked monotonic C14 `global_n` in DSR (`>= 0.95`); forward-only Student-t HMM + BOCPD regime engine; triple-walled C17 AutoFactory with DR-OPE 95% LCB anti-forgetting gate. |
| **Indian ITR Tax & Operator Cockpit (`C21`, `UI`)** | Live-only (`CHECK (mode = 'LIVE')`) cross-broker `(PAN, ISIN)` FIFO, Sec 112A grandfathering, ICAI turnover, Sec 44AB audit & 8-file CA pack; React 19 + shadcn/ui PWA covering **102 Paper UI screens (`16` pages)** with `150 ms` server-conflated WS and **zero manual custom trade controls (`ADR-UI-06`)**. |
| **Safety, Governance & Packaging** | `Rust 1.100.1` Edition 2024; global `#![forbid(unsafe_code)]` (2-crate FFI quarantine: `tf-sys-apple`, `tf-shm`), `ARCH-01..ARCH-14`, 120 PG17 tables across `m0007..m0024`, zero-bypass `main` rulesets + classic branch protection + CodeQL + Trivy + **8 signed multi-arch GHCR packages**. |

## Quick Start

Only **Docker Engine + Docker Compose v2** is required on the host machine (plus optional native `aarch64-apple-darwin` compilation for Apple Silicon P-core/Metal daemons):

```bash
# 1. Install local Git guardrails (blocks direct commits/pushes to main)
make install-hooks

# 2. Zero-compile fast start using signed multi-arch GHCR images (ghcr.io/avneetsb/truefill/*)
make up-ghcr

# 3. Or build locally & bootstrap (syncs .env non-destructively from .env.example)
make bootstrap

# 4. Optional runtime overlays & profiles
make up-obs           # Prometheus + Grafana + Tempo + Alertmanager
make up-llm           # Legacy optional Docker Ollama LLM inference (--profile llm); host Splash/oMLX preferred (ADR-C15-05)
make up-prod-tailnet  # Hardened production stack over private Tailscale HTTPS
make up-prod-public   # Hardened production stack with Caddy Let's Encrypt TLS

# 5. Isolated branch/worktree development & PR flow
cargo factory tx begin my-feature --from-origin
cargo factory tx pr my-feature --title "feat(core): implement Price and Paise fixed-point types" --auto-merge

# 6. Run every architecture, docs, Mermaid, lifecycle, migration, OSS license, and test gate
make check
```

## Live Endpoints (Routed via `truefill-ingress`)

| Surface | URL | Profile |
|---|---|---|
| **Operator Command Center UI (PWA)** | `http://127.0.0.1:8080/` | Lean (Default) |
| **API Gateway Health / Readiness / Metrics** | `http://127.0.0.1:8080/healthz`, `/readyz`, `/metrics` | Lean (Default) |
| **OpenAPI 3.1 Specs** | `/openapi.json`, `/openapi/ml.json` | Lean (Default) |
| **Grafana Dashboards & Tempo Traces** | `http://127.0.0.1:8080/grafana/` | `--profile obs` |
| **Prometheus Metrics & Rules** | `http://127.0.0.1:8080/prometheus/` | `--profile obs` |
| **Alertmanager (Forwarding to `app-notify`)** | `http://127.0.0.1:8080/alerts/` | `--profile obs` |
| **Host-Native Local AI (`Splash` / `oMLX`)** | `http://127.0.0.1:8000/v1` | Optional Host (`ADR-C15-05`, `$0`) |
| **Legacy Local LLM Inference (Ollama)** | `http://127.0.0.1:11434/` | `--profile llm` |

## TrueFill Specification & Implementation Suite (106 Interlinked Docs)

Start at [docs/README.md](docs/README.md) or browse the live [TrueFill GitHub Wiki](https://github.com/avneetsb/TrueFill/wiki):

| Suite | Contents | Link |
|---|---|---|
| **Master Specification Hub** | Complete 106-doc map, canonical system constants, 24 component specs & developer guides | [docs/README.md](docs/README.md) |
| **System Architecture** | End-to-end topology, `< 36.21 µs` budget, 4-lane WS, Top-20 MIS allocator, `~15 GB/yr` storage | [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) |
| **Development Lifecycle & Exit Gates** | 18-stage Agentic Lifecycle, Phase 0–4 DAG, 6-tier test pyramid | [docs/lifecycle/DEVELOPMENT_LIFECYCLE.md](docs/lifecycle/DEVELOPMENT_LIFECYCLE.md) |
| **Recursive Beads Implementation Plan** | Root epic `tf-root`, Phases 0–4 (`370` Beads, `298` `< 5 min` tasks, `6` spikes, `8` human gates) | [docs/implementation_plan/README.md](docs/implementation_plan/README.md) |
| **Machine-Synced Bead Dependency Ledger** | Acyclic DAG table & traceability matrix (`C01–C23`, `m0007–m0024`, `D01..D20`) | [docs/implementation_plan/BEAD_DEPENDENCY_LEDGER.md](docs/implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Bundled Paper UI Design Book** | `102` full-page scrollable screens (`16` pages), `93` tokens, `20` shared components, `102`-page PDF | [docs/design/paper/README.md](docs/design/paper/README.md) |
| **Engineering Pillars & Libraries** | 11 cross-cutting pillars + 5 live-verified Rust/npm library deep-dives | [docs/spec/pillars/PRD_SOLO_PROFITABILITY_MISSION.md](docs/spec/pillars/PRD_SOLO_PROFITABILITY_MISSION.md) · [docs/spec/pillars/libraries/README.md](docs/spec/pillars/libraries/README.md) |
| **Master ADR & RFC Index** | All **93 ADRs** and **58 RFCs** with direct links into owning component specs | [docs/adr/ADR_RFC_INDEX.md](docs/adr/ADR_RFC_INDEX.md) |
| **Living Context & Ledgers** | Agent orientation, decision ledger, pitfalls ledger & style guide | [docs/context/PROJECT_CONTEXT.md](docs/context/PROJECT_CONTEXT.md) · [docs/context/DECISION_LEDGER.md](docs/context/DECISION_LEDGER.md) · [docs/context/PITFALLS_LEDGER.md](docs/context/PITFALLS_LEDGER.md) · [docs/STYLE_GUIDE.md](docs/STYLE_GUIDE.md) |
| **Solo Day-2 Ops & Runbooks** | Weekday `<= 15 min` / Sunday `<= 60 min` trading ops runbook + 6 infrastructure DR runbooks | [docs/spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md](docs/spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) · [docs/runbooks/README.md](docs/runbooks/README.md) |

## Day-2 & Developer Operations

```bash
make contracts          # Export OpenAPI 3.1 JSON specs & regenerate TypeScript DTOs
make env-sync           # Non-destructively append missing .env.example keys into .env
make verify             # Run compact verifier (12 checks + Clippy JSON + repair hints)
make graph              # Pure-Rust workspace dependency & symbol blast-radius graph
make check-migrations   # Syn AST analyzer for destructive SQL in migration up() methods
make doctor             # Stack, .env, contract & transaction health check
make snapshot           # Reversible Git + DB safety snapshot
make restore-drill      # Verify backup archive integrity inside ephemeral tmpfs Postgres
make deploy-solo        # Zero-downtime deploy with :rollback tags, health gate & rollback
make doctor-prod        # Zero-secret-leak production readiness audit
make cut-release        # Prepare SemVer release (VERSION=0.2.0, syncs Cargo.lock & package-lock)
make mcp                # Launch 22-tool stdio MCP server for coding agents
```

## Governance & Engineering Standards

- [AGENTS.md](AGENTS.md) — Canonical TrueFill engineering rules & 7 non-negotiable system invariants
- [docs/GIT_WORKFLOW.md](docs/GIT_WORKFLOW.md) — Zero-bypass PR-only `main` rulesets, classic branch protection & `cargo factory tx`
- [docs/RELEASE_PROCESS.md](docs/RELEASE_PROCESS.md) — Multi-arch GHCR (`ghcr.io/avneetsb/truefill/*`), Cosign, SBOM & `cut-release.sh`
- [docs/PRODUCTION_OPS.md](docs/PRODUCTION_OPS.md) — Tailscale/Caddy prod overlays, OpenBao Raft+TLS, backups & restore drills
- [docs/ENGINEERING_GUIDELINES.md](docs/ENGINEERING_GUIDELINES.md) — Pooling, caching, SQL, config drift & testing rules
