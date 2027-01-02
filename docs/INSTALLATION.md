# TrueFill Installation & Bootstrap Guide

## Host Requirements

- **Containerized Runtime (Linux / macOS / CI):** Only **Docker Engine + Docker Compose v2** is required on the host machine. No host Rust, Node, PostgreSQL, Valkey, NATS, CodeGraph, or Beads installation is required for the containerized stack.
- **Native Apple Silicon Hybrid Mode (Recommended for Live/Research):** macOS Apple Silicon (`aarch64-apple-darwin`) with `rustup` (`Rust 1.100.1` Edition 2024 pinned via [rust-toolchain.toml](../rust-toolchain.toml)) runs `tf-trading-engine`, `tf-market-ingestor`, `tf-watchdog`, `tf-research-worker`, and `tf-ml-service` natively on P-cores/E-cores/Metal while Docker hosts PostgreSQL 17, Valkey 8.1, NATS 2.15, OpenBao 2.7.4, Envoy 1.40 egress, Caddy 2 ingress, and the UI/gateway stack.

## Quick Setup Steps

1. **Install local Git guardrails (blocks direct commits/pushes to protected `main`):**
   ```bash
   make install-hooks
   ```
2. **Start from signed multi-arch GHCR images (`ghcr.io/avneetsb/truefill/*`) or build locally:**
   ```bash
   make up-ghcr      # Zero-compile pull of signed amd64/arm64 images
   # OR
   make bootstrap    # Non-destructively syncs .env from .env.example & starts lean stack
   ```
3. **Optional Observability, Local LLM, or Production Overlays:**
   ```bash
   make up-obs           # Prometheus + Alertmanager + Tempo + Grafana
   make up-llm           # Local Ollama inference (--profile llm)
   make up-prod-tailnet  # Hardened production stack over private Tailscale HTTPS
   ```
4. **Initialize CodeGraph & Beads (`tf` prefix):**
   ```bash
   make codegraph-init
   make beads-prime
   ```
5. **Verify ingress health:**
   ```bash
   curl http://127.0.0.1:8080/healthz
   ```

## Default Local Credentials & Next Guides

Inspect `.env` (synced non-destructively from [.env.example](../.env.example)) for `OWNER_USERNAME` and `OWNER_PASSWORD` (sign in at `http://127.0.0.1:8080/`). Replace all default dev secrets before running `APP_ENV=production`. For full Apple Silicon hybrid setup (`compose.native.yaml`, `infra/.env.host-auto`, OpenBao Raft+TLS, and Envoy static-IP allowlist), see [spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md](spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) and [spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md](spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md).
