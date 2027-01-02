# TrueFill Implementation Plan — Phase 3 (`tf-p3-f10`): Host-Native Local AI Engines (`Splash` & `oMLX`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p3-f10` (first-class host-native OpenAI-compatible Apple Silicon inference via **Splash** and **oMLX** over `http://127.0.0.1:8000/v1` / Docker `host.docker.internal:8000/v1`, shared MLX checkpoint tiers with **`mlx-community/Qwen3.6-35B-A3B-6bit`** + DFlash2 default on 128 GB Macs, deterministic `<think>…</think>` stripping, engine-agnostic `host_probe`, `api-gateway` probe/config routes, and React UI matching live Paper artboards `14.1`, `14.10`, and `09.7`). **Gemini API key integration is intentionally skipped for now**, and **100% pure-Rust fallback** remains mandatory when any local AI engine is stopped or unreachable.

## Module Feature Flow

```mermaid
flowchart LR
  T1["t1: app-llm & app-config\n(/v1/models, presets, <think> strip)"]
  T2["t2: host_probe & Compose\n(LocalAiEngineMode, host-gateway)"]
  T3["t3: api-gateway & Workers\n(/system/ai-engine*, C04/C08/C10)"]
  T4["t4: UI Panel & Callout\n(Paper 14.1, 14.10 & 09.7)"]

  T1 --> T2 --> T3 --> T4

  classDef llm fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef infra fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef api fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef ui fill:#fef3c7,stroke:#b45309,stroke-width:2px,color:#78350f

  class T1 llm
  class T2 infra
  class T3 api
  class T4 ui
```

---

## Hardware-Tiered Shared MLX Checkpoint Matrix (`ADR-C15-05`)

Both **Splash** (`M3+` Apple Silicon, custom Metal kernels + DFlash2 speculative decoding) and **oMLX** (all Apple Silicon Macs, MLX continuous batching + tiered RAM/SSD KV cache) expose keyless OpenAI-compatible HTTP APIs on `http://127.0.0.1:8000/v1` and can load the **exact same `mlx-community/*` safetensors weights** so zero duplicate disk space is consumed.

| Host RAM Tier | Primary Shared Checkpoint | Approx. Unified RAM | Recommended Engine & Speed | Alternate / Notes |
|---|---|---|---|---|
| **`>= 64 GB` (e.g., `128 GB M5 Max`)** | **`mlx-community/Qwen3.6-35B-A3B-6bit`** | `~28 GB` | **Splash** (+ `incoai/Qwen3.6-35B-A3B-DFlash2`, `~224 tok/s`) or **oMLX** | `3B` active MoE parameters; strong JSON Schema & analytical accuracy |
| **`36–63 GB` Apple Silicon** | `mlx-community/Qwen3.6-35B-A3B-4bit` | `~20 GB` | **Splash** (M3+) or **oMLX** | Alt pure-code/JSON: `mlx-community/Qwen3-Coder-30B-A3B-Instruct-4bit` (`~18 GB`) |
| **`16–35 GB` Laptop** | `mlx-community/Qwen3.5-9B-Instruct-4bit` | `~5.5 GB` | **oMLX** (no Docker Ollama RAM bloat) | Fast EOD post-mortems & circular drafts on portable Macs |
| **Linux Cloud VM / Engine Off** | *None required* | `0 GB` | Optional `openai_compatible` or `Disabled` (pure Rust) | Legacy `truefill-ollama` (`--profile llm`) remains optional fallback |

> **Hybrid-Thinking Parser Invariant:** `Qwen3.5` and `Qwen3.6` models may emit internal `<think>…</think>` reasoning blocks (or a separate `reasoning_content` JSON field). `app-llm` MUST strip `<think>…</think>` blocks deterministically prior to strict JSON Schema parsing across C04 `StrategyIr`, C08 `PostMortemFactsJson`, and C10 circular draft extraction.

---

### Feature `tf-p3-f10` — Support Host-Native OpenAI-Compatible Local AI Engines (`Splash` and `oMLX`)

#### `tf-p3-f10` — Support Host-Native OpenAI-Compatible Local AI Engines (Splash and oMLX)

- **Bead ID:** `tf-p3-f10`
- **Parent:** `tf-p3`
- **Type:** `feature`
- **Estimated Effort:** `~20 min` (`4` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** [C15](../../spec/components/C15_apple_silicon_compute_engine.md), [C04](../../spec/components/C04_automated_strategy_discovery.md), [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md), [C10](../../spec/components/C10_bitemporal_market_rules_ledger.md), [C17](../../spec/components/C17_autonomous_alpha_loop.md), [UI](../../spec/components/UI_operator_command_center.md) (`crates/app-llm`, `crates/app-config`, `crates/tf-lakehouse`, `crates/tf-compute`, `services/api-gateway`, `services/research-worker`, `services/event-worker`, `ui/`)

##### Objective
Integrate host-native OpenAI-compatible Apple Silicon local AI engines (**Splash** and **oMLX**) as first-class optional backends in TrueFill without requiring Docker Ollama, keeping Gemini API keys out of scope for now and keeping 100% pure-Rust fallback always active.

##### Description
Extends `app-llm`, `app-config`, `host_probe` (`tf-lakehouse` & `tf-compute`), Docker Compose `host-gateway` bridging, `api-gateway` probe/config endpoints, off-market workers (C04/C08/C10/C17), and the React Operator Command Center UI matching live Paper artboards `14.1`, `14.10`, and `09.7`. Primary shared checkpoint on 128 GB M5 Max: `mlx-community/Qwen3.6-35B-A3B-6bit` (with Splash DFlash2 drafter `incoai/Qwen3.6-35B-A3B-DFlash2`); fallback tiers: `mlx-community/Qwen3.6-35B-A3B-4bit` (`36–63 GB`, alt `Qwen3-Coder-30B-A3B-Instruct-4bit`) and `mlx-community/Qwen3.5-9B-Instruct-4bit` (`16–35 GB`).

##### Context
Grounded in `ADR-C15-05` and live Paper design file `TrueFill — Operator Command Center` (pages `09` and `14`, **187 total screens** including `14.10 · This Machine — Local AI Engine (Splash / oMLX)`). Blocks final release gate `tf-p5-f5-t08`.

##### Priority
`P1` (blocks `tf-p5-f5-t08`)

##### Dependencies
- Parent: `tf-p3`
- Blocks: `tf-p5-f5-t08`

##### Predecessors
- `tf-p3-f2` (`host_probe` & C15 foundation)

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] All 4 leaves (`tf-p3-f10-t1..t4`) implemented, verified, and closed in `bd`.
- [ ] Gemini API key integration intentionally skipped per operator request.
- [ ] Live Paper designs updated: `14.1`, new `14.10` (Local AI Engine Setup), and `09.7` callout.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, or raw credentials; all LLM calls stay strictly off the live trading path.
- [ ] **Single Machine Verifier:** `cargo test -p app-llm -p app-config -p tf-lakehouse -p tf-compute -p api-gateway && make contracts && make ui-check`

##### Activity Log
- `2026-12-31`: Feature `tf-p3-f10` and 4 atomic leaves created per operator request for host-native Splash/oMLX OpenAI-compatible support (`ADR-C15-05`).

##### Decisions
- Prefer shared MLX checkpoints (`mlx-community/Qwen3.6-35B-A3B-6bit` on 128 GB hosts) so Splash and oMLX reuse identical weights on disk.
- Strip `<think>…</think>` blocks deterministically before JSON parsing for hybrid-thinking `Qwen3.5`/`3.6` models.
- Never place orders or expose live broker secrets to any LLM endpoint; keep pure-Rust fallback mandatory.

---

#### `tf-p3-f10-t1` — Extend `app-llm` `OpenAiCompatible` Client for Splash and oMLX

- **Bead ID:** `tf-p3-f10-t1`
- **Parent:** `tf-p3-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/app-llm/src/lib.rs`, `crates/app-config/src/lib.rs`

##### Objective
Extend `crates/app-llm/src/lib.rs` and `crates/app-config/src/lib.rs` for first-class host-native Splash and oMLX OpenAI-compatible inference (keyless loopback default `http://127.0.0.1:8000/v1`, default model `mlx-community/Qwen3.6-35B-A3B-6bit`), skipping Gemini API key support for now.

##### Description
Add `list_models()` (`GET {base_url}/models`) and `probe_health()` to `LlmClient` / `OpenAiCompatibleLlmClient`; add deterministic `strip_thinking_blocks()` and `reasoning_content` extraction for hybrid-thinking `Qwen3.5`/`3.6` models prior to JSON Schema parsing; support engine presets (`splash`, `omlx`, `openai_compatible`, `ollama`, `disabled`, `memory`) with zero required API key for loopback endpoints and graceful typed errors.

##### Context
Reuses existing `OpenAiCompatibleLlmClient`, `HttpClientPool`, `RateLimiter`, and `CircuitBreaker` from `rust-app-scaffold v1.2.3`.

##### Priority
`P1`

##### Dependencies
- Parent: `tf-p3-f10`

##### Predecessors
- `none`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing `OpenAiCompatibleLlmClient`, `HttpClientPool`, `RateLimiter`, and `CircuitBreaker`.
- [ ] Unit tests cover `/models` discovery, keyless loopback calls, `<think>` tag stripping, and preset validation.
- [ ] Zero `.unwrap()`, `.expect()`, or `panic!` outside tests.
- [ ] **Single Machine Verifier:** `cargo test -p app-llm && cargo test -p app-config`

##### Activity Log
- `2026-12-31`: Leaf created under `tf-p3-f10`.

##### Decisions
- Loopback URLs (`127.0.0.1`, `localhost`, `host.docker.internal`) never require `LLM_API_KEY`; non-loopback `openai_compatible` URLs accept optional bearer keys via OpenBao/env.

---

#### `tf-p3-f10-t2` — Decouple `host_probe` and Docker Compose Bridge for Host Splash/oMLX

- **Bead ID:** `tf-p3-f10-t2`
- **Parent:** `tf-p3-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/tf-lakehouse/src/host_probe.rs`, `crates/tf-compute/src/host_probe.rs`, `compose.yaml`, `compose.native.yaml`, `.env.example`

##### Objective
Replace Ollama-only `total_ram_gb >= 64` gating in `host_probe` with engine-agnostic `LocalAiEngineMode` and bridge Dockerized off-market workers to host-native Splash/oMLX via `host.docker.internal`.

##### Description
Update `crates/tf-lakehouse/src/host_probe.rs`, `crates/tf-compute/src/host_probe.rs`, `compose.yaml`, `compose.native.yaml`, `.env.example`, and relevant docs (`C04`, `C08`, `C10`, `C17`, `PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md`). Add `LocalAiEngineMode` (`ExternalHostOpenAi`, `DockerOllama`, `Disabled`) plus hardware-tiered recommended model IDs (`>= 64 GB`: `mlx-community/Qwen3.6-35B-A3B-6bit`; `36..63 GB`: `mlx-community/Qwen3.6-35B-A3B-4bit`; `16..35 GB`: `mlx-community/Qwen3.5-9B-Instruct-4bit`). Add `extra_hosts: ["host.docker.internal:host-gateway"]` and `LLM_*` env passthrough to `event-worker` and `api-gateway`.

##### Context
Allows 16–32 GB Macs to use fast quantized MLX checkpoints on host `oMLX` without launching Docker Ollama (`--profile llm`), and lets Dockerized C08/C10 workers call the host engine directly.

##### Priority
`P1`

##### Dependencies
- `tf-p3-f10-t1`

##### Predecessors
- `tf-p3-f10-t1`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Dockerized services can reach host Splash/oMLX without launching `--profile llm` / `truefill-ollama`.
- [ ] Docs and `.env.example` document Splash, oMLX, and shared MLX checkpoints accurately.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse host_probe && cargo test -p tf-compute host_probe && docker compose -f compose.yaml -f compose.native.yaml config --quiet`

##### Activity Log
- `2026-12-31`: Leaf created under `tf-p3-f10`.

##### Decisions
- Keep legacy `compose.llm.yaml` (`truefill-ollama`) intact as an optional fallback profile rather than deleting it.

---

#### `tf-p3-f10-t3` — Expose Host Local AI Engine Probe and Config Routes in `api-gateway`

- **Bead ID:** `tf-p3-f10-t3`
- **Parent:** `tf-p3-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `services/api-gateway/src/routes/ai_engine.rs`, `services/research-worker/src/discovery_handler.rs`, `services/event-worker`

##### Objective
Expose read/probe/configure routes for host-native Splash/oMLX engines in `services/api-gateway` and wire `OpenAiCompatibleLlmClient` into off-market workers with pure-Rust fallback.

##### Description
Add `services/api-gateway/src/routes/ai_engine.rs` implementing `GET /api/v1/system/ai-engine`, `POST /api/v1/system/ai-engine/probe` (SSRF-safe loopback/host-gateway `/v1/models` check returning loaded models + latency), and `PUT /api/v1/system/ai-engine` (`preset`, `base_url`, `model`, `strip_thinking`, `strict_json_schema`, audited via `app-audit`). Wire into `services/research-worker/src/discovery_handler.rs` and `services/event-worker` (C08 post-mortems, C10 circular drafts) falling back cleanly to pure Rust when unreachable. Regenerate OpenAPI/TS SDK via `make contracts`.

##### Context
Enforces SSRF safety and zero browser-to-engine calls while exposing live model discovery and latency telemetry to Paper `14.10` and `09.7`.

##### Priority
`P1`

##### Dependencies
- `tf-p3-f10-t2`

##### Predecessors
- `tf-p3-f10-t2`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Zero live broker credentials or hot-path execution coupling.
- [ ] `make contracts` yields zero drift and integration tests pass.
- [ ] **Single Machine Verifier:** `cargo test -p api-gateway ai_engine && make contracts`

##### Activity Log
- `2026-12-31`: Leaf created under `tf-p3-f10`.

##### Decisions
- All config mutations log immutable entries via `app-audit`; unreachable host engine returns `reachable: false` (`200 OK`) on probe rather than crashing.

---

#### `tf-p3-f10-t4` — Build Local AI Engine UI Panel Matching Paper `14.10` and `09.7`

- **Bead ID:** `tf-p3-f10-t4`
- **Parent:** `tf-p3-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [UI Operator Command Center](../../spec/components/UI_operator_command_center.md) (`ui/src/views/`)

##### Objective
Implement the React Local AI Engine configuration view and active-engine banner matching live Paper designs `14.1`, `14.10` (Local AI Engine Setup), and `09.7` (AI & Market Mood callout).

##### Description
Add the host-native Splash/oMLX settings panel under `/fleet` (`This Machine & Backup`) and active-engine status callout on `/ml-autofactory` (`AI & Market Mood`) consuming generated `openapi-fetch` types. Support engine preset selector (`Splash (M3+ Fastest)` / `oMLX (All Macs)` / `Custom OpenAI` / `Off (Pure Rust)`), endpoint URL field, `Test Connection` probe button, `/v1/models` dropdown, recommended 3-tier shared MLX checkpoint comparison + CLI quick-start strip, guardrailed off-market job status rows, and plain-English pure-Rust & battery fallback callouts (`ADR-UI-04`).

##### Context
Implements live Paper file `TrueFill — Operator Command Center` artboards `14.1`, `14.10`, and `09.7` (187 total screens across pages `00`–`19`).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f10-t3`

##### Predecessors
- `tf-p3-f10-t3`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Matches live Paper artboards `14.1`, `14.10`, and `09.7` with zero engineering jargon leaks (`ADR-UI-04`).
- [ ] Zero browser-side LLM calls (all probes/saves route through `api-gateway`).
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- --run LocalAiEngine && make ui-check`

##### Activity Log
- `2026-12-31`: Leaf created under `tf-p3-f10`.

##### Decisions
- Never display Gemini API key inputs or paid-cloud prompts in v1 UI; emphasize `$0` host-native operation and zero live-trade access.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P3_f9_backtest_hardening_and_compute_autotuner.md](P3_f9_backtest_hardening_and_compute_autotuner.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
