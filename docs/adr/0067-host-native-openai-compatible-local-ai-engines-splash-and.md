# ADR-0067: Host-Native OpenAI-Compatible Local AI Engines (`Splash` & `oMLX`) With Shared MLX Checkpoints Over Mandatory Docker Ollama

- **Original ID:** `ADR-C15-05`
- **Status:** Accepted
- **Component:** [C15 Compute](../spec/components/C15_apple_silicon_compute_engine.md) · [P3_f10](../implementation_plan/phase3/P3_f10_host_local_ai_engines.md)
- **Owning Spec Section:** [`ADR-C15-05` — Host-Native OpenAI-Compatible Local AI Engines (`Splash` & `oMLX`) With Shared MLX Checkpoints Over Mandatory Docker Ollama](../spec/components/C15_apple_silicon_compute_engine.md#adr-c15-05--host-native-openai-compatible-local-ai-engines-splash--omlx-with-shared-mlx-checkpoints-over-mandatory-docker-ollama)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1 — tracked by [`tf-p3-f10`](../implementation_plan/phase3/P3_f10_host_local_ai_engines.md))
- **Context:** Running `truefill-ollama` inside Docker Desktop forces Linux VM indirection, drops Apple Silicon speculative-decoding & tiered KV-cache performance, and previously gated local AI strictly on `total_ram_gb >= 64`. Meanwhile, native Apple Silicon engines **Splash** (`M3+`, custom Metal kernels + **DFlash2** speculative decoding) and **oMLX** (all Apple Silicon Macs, MLX continuous batching + RAM/SSD tiered KV cache) expose keyless OpenAI-compatible HTTP endpoints (`http://127.0.0.1:8000/v1`) with superior `response_format` JSON Schema and tool-calling support.
- **Decision:** Standardize on host-native OpenAI-compatible inference as the primary optional local AI path (`$0/day`, strictly off the live trading hot path, zero access to broker keys):
  - **Shared Checkpoint Tiers (zero duplicate weights on disk):**
    - `>= 64 GB` (e.g. `128 GB M5 Max`): **`mlx-community/Qwen3.6-35B-A3B-6bit`** (`~28 GB`; paired on Splash with `incoai/Qwen3.6-35B-A3B-DFlash2`, `~224 tok/s`).
    - `36–63 GB`: `mlx-community/Qwen3.6-35B-A3B-4bit` (`~20 GB`; alt pure-code/JSON: `mlx-community/Qwen3-Coder-30B-A3B-Instruct-4bit`, `~18 GB`).
    - `16–35 GB`: `mlx-community/Qwen3.5-9B-Instruct-4bit` (`~5.5 GB`, ideal on **oMLX** without Docker Ollama overhead).
  - **Docker-to-Host Bridge & Presets:** Extend `app-llm` with presets (`splash`, `omlx`, `openai_compatible`, `ollama`, `disabled`, `memory`), `/v1/models` discovery, `probe_health()`, and deterministic `<think>…</think>` stripping + `reasoning_content` extraction prior to JSON parsing. Add `extra_hosts: ["host.docker.internal:host-gateway"]` + `LLM_*` passthrough to `event-worker` and `api-gateway` in `compose.native.yaml`. Expose `GET/PUT /api/v1/system/ai-engine` and `POST /api/v1/system/ai-engine/probe` (SSRF-safe loopback/host-gateway check) powering Paper `14.1`, `14.10`, and `09.7`.
  - **Cloud Subscription / Gemini Key Scope:** Do **not** integrate consumer subscription OAuth tokens (restricted partner pilot / ToS violation risk). **Skip official Gemini API key integration for now** per operator decision; keep `max_llm_usd_per_day = 0.0` default.
- **Alternatives Considered:** (1) Keeping Docker `truefill-ollama` as the sole local engine (rejected: slower decode, VM overhead, misses JSON Schema parity, unnecessary RAM lockout on `24–32 GB` Macs). (2) Scraping/proxying consumer Google AI Ultra session tokens (rejected: violates ToS and risks account suspension).
- **Consequences:** Much faster off-market C04/C08/C10/C17 inference on Apple Silicon, zero duplicate model weights between Splash and oMLX, zero Docker Ollama bloat, and preserved 100% pure-Rust fallback whenever any host engine is closed or on battery.
