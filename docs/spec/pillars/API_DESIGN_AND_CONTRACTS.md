# TrueFill — Cross-Cutting Pillar: API Design, Wire Protocols & CLI Contracts

[Home](../../README.md) | [Architecture](../../ARCHITECTURE.md) | [Lifecycle](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | [Glossary](../../GLOSSARY.md) | [ADRs & RFCs](../../adr/ADR_RFC_INDEX.md) | [Implementation Plan](../../implementation_plan/README.md) | [Bead Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) | [Naming & Topology](NAMING_AND_TOPOLOGY_REGISTRY.md) | [Coding Practices](CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Database & Schema](DATABASE_AND_SCHEMA_DESIGN.md) | [Async Events & Updaters](ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [Library Research](libraries/README.md) | [Solo Ops Runbook & DR](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

---

## 1. Plain-English Purpose & API Governance Principles

Every interaction between the solo operator, the React 19 PWA cockpit ([UI](../components/UI_operator_command_center.md)), external signal tools (TradingView, Chartink, Python notebooks), Telegram commands ([C12](../components/C12_notification_alerting_engine.md)), and TrueFill's Rust engine passes through **`truefill-api-gateway`** (`services/api-gateway`, Axum 0.8 + `utoipa 6.0`) or the standalone out-of-band **`tf-watchdog`** listener (`bins/tf-watchdog`, `127.0.0.1:9199`) and **`tf-cli`** operator binary (`bins/tf-cli`).

This cross-cutting pillar locks every HTTP route, error envelope, authentication/TOTP gate, WebSocket frame, inbound webhook signature rule, out-of-band kill switch payload, and CLI subcommand across all **`24` components (`C01..C23 + UI`)** — spanning **`22` workspace `crates/tf-*`** (`20` `#![forbid(unsafe_code)]` domain crates incl. single shared pure-Rust feature pipeline in `crates/tf-strategy/src/features.rs`, **`crates/tf-screener`** & **`crates/tf-analytics`**, single `crates/tf-brokers` with **`3` segment-locked broker modules** [`Dhan = 1` F&O, `Zerodha = 2` Cash EQ, `Fyers = 3` MCX COM; `Sim = 255`] + `crates/tf-ml`, plus `2` audited unsafe leaves `crates/tf-sys-apple` & `crates/tf-shm`), **`106` total `.md` docs**, **`18` migrations (`m0007..m0024`, `120` unique tables)**, **`93` ADRs**, **`58` RFCs**, **`102` Paper screens (`16` pages, `13` UI views, `93` semantic tokens, `20` shared components)**, **`26` races (`RACE-01..RACE-26`)**, **`14` `ARCH-*` rules (`ARCH-01..ARCH-14`)**, **`20` C20 Chaos Drills (`D01..D20`)**, **`18` external updaters**, **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap)**, and **`370` total beads (`298` atomic `< 5 min` tasks)** (see [Naming & Topology](NAMING_AND_TOPOLOGY_REGISTRY.md)) — so backend Rust DTOs and frontend TypeScript stay `100%` compile-time synchronized via `make contracts`.

### 1.1 API Gateway, Security Tiers & Out-of-Band Kill Architecture
```mermaid
flowchart TB
  subgraph CLIENTS["Authenticated Solo Clients (Tailscale HTTPS Only)"]
    PWA["React 19 PWA Cockpit\n(Session Cookie + CSRF + TOTP)"]
    CLI["tf-cli (bins/tf-cli)\n(Direct 384 B SHM + OOB HTTP + REST)"]
    TG["Telegram Bot Webhook\n(X-Telegram-Bot-Api-Secret-Token +\nNumeric Allowlist + 300s Nonce)"]
    HOOK["TradingView / Chartink / Python\n(HMAC-SHA256 + 30s Window + WS JWT)"]
  end

  subgraph EDGE["Caddy 2 TLS + Axum 0.8 Gateway (truefill-api-gateway)"]
    OOB_R["Isolated OOB Router (Zero Rate Limit)\nPOST /oob-kill/trip\nOPTIONS /oob-kill/health"]
    REST_R["Versioned REST Router (/api/v1/*)\nRFC 7807 | X-Idempotency-Key (24h)\nX-TOTP-Code | Rate Classes"]
    WS_R["Conflated WS Proxy\nGET /ws/v1/stream (150 ms UI)\nWSS /ws/v1/market-data (100 ms Ext)"]
    WH_R["Inbound Webhooks\nPOST /webhooks/v1/signals/{source_id}\nPOST /webhooks/v1/telegram"]
  end

  subgraph BACK["Core Planes & Independent Watchdog"]
    WD["tf-watchdog (bins/tf-watchdog, 127.0.0.1:9199)\nPOST /oob-kill/trip | GET /oob-kill/status\n+ /tf_kill_watchdog_v1 (384 B = 3x128 B SHM)"]
    ENG["trading-engine (C09 Kernel)\n+ Valkey Safety + PG17 + OpenBao"]
    NATS["NATS 2.15 Core & JetStream\n(tf.kill.latch 0 ms Bypass)"]
  end

  PWA -->|"Panic Kill"| OOB_R
  TG -->|"/kill"| OOB_R
  OOB_R -->|"Zero Queue Wait"| WD
  CLI -->|"Triple-Path Kill"| WD
  PWA --> REST_R & WS_R
  CLI --> REST_R
  HOOK --> WH_R & WS_R
  TG --> WH_R
  REST_R --> ENG & NATS
  WH_R --> NATS
  WS_R <--> NATS

  classDef kill fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef edge fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef client fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef core fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f

  class OOB_R,WD kill
  class REST_R,WS_R edge
  class WH_R warn
  class PWA,CLI,TG,HOOK client
  class ENG,NATS core
```

---

## 2. Global API Standards (`Axum 0.8` + `utoipa 6.0` + `make contracts`)

### 2.1 Code-First OpenAPI 3.1 & Zero-Drift TypeScript Codegen
```mermaid
flowchart LR
  DTO["Rust Domain & API DTOs\n(#[derive(ToSchema, Serialize, Deserialize)]\nPrice(i64) _1e4 | Paise(i64) _paise)"] --> AX["Axum 0.8 Router +\nutoipa 6.0 OpenApi Macro\n(services/api-gateway)"]
  AX --> SPEC["Generated openapi.json\n(OpenAPI 3.1 Spec)"]
  SPEC --> GEN["make contracts\n(openapi-typescript -> ui/src/api/schema.d.ts)"]
  GEN --> UI["React 19 UI (openapi-fetch)\nCompile-Time Type Check (tsc --noEmit)"]
  SPEC --> CI["CI Drift Gate\n(git diff --exit-code ui/src/api/schema.d.ts)"]

  classDef rust fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef gen fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ui fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f

  class DTO,AX rust
  class SPEC,GEN gen
  class UI ui
  class CI gate
```

- **Strict Integer Monetary Wire Representation:** All money and price fields serialize strictly as exact signed 64-bit integers (`_paise: i64` or `_1e4: i64`; values exceeding JS `Number.MAX_SAFE_INTEGER` are prevented by Indian equity/F&O bounds and verified by `i64` range tests). Frontend code formats integer rupees/paise strictly for display and performs **zero** Black-76, SPAN, slippage, or FIFO tax math (`FR-UI-03`).
- **Response Version Header:** Every `/api/v1/*` response attaches `X-TrueFill-Api-Version: <semver+git_sha>` so the PWA detects backend deployments and displays a clean reload banner (`EC-UI-15`).
- **Mandatory Scaffold Runtime Wiring (`rust-app-scaffold v1.2.3`, commit `6a22eaa`):** `truefill-api-gateway` listens on container port **`3000`** (`services/api-gateway/Cargo.toml` requires `axum = { workspace = true, features = ["ws", "multipart"] }`) and `truefill-ml-service` listens on **`3001`** (`3002` was removed `scaffold-demo`). Every HTTP service (`api-gateway`, `ml-service`, and internal HTTP endpoints) invokes `app_http::bootstrap_service_config()` (`load_raw` -> hydrate -> `validate` -> `app_telemetry::init`), wraps routers in `app_http::observe_router` (`.route_layer` + `InFlightGuard` + `build_prometheus_builder()` explicit buckets), guards operator routes with `app_auth::require_auth` (`SingleOwnerAuth`, `10 req/min/user` login cap), exposes `/healthz`, `/readyz`, `/metrics`, and `--dump-openapi` (`api-gateway`), and shuts down gracefully on `app_http::shutdown_signal` (`SIGINT` + `SIGTERM`). Outbound HTTP probes validate URLs through `app_pools::validate_external_url_with_proxy` via Envoy `:3128`.

### 2.2 Canonical URL Namespaces
| Namespace | Purpose | Auth Mechanism | Cache / PWA Policy |
|---|---|---|---|
| `/api/v1/*` | Operator REST control plane, telemetry, research, governance, and tax APIs | `HttpOnly` `SameSite=Strict` session cookie (or Operator JWT for CLI) + CSRF + optional `X-TOTP-Code` | `Cache-Control: no-store`; SW `NetworkOnly` |
| `/ws/v1/*` | Server-conflated operator UI stream (`/ws/v1/stream`) & external L5 proxy (`/ws/v1/market-data`) | Session cookie (UI) or scoped `app-auth` bearer token (external) | SW `NetworkOnly` pass-through |
| `/oob-kill/*` | Dedicated non-rate-limited Kill Switch proxy (`/oob-kill/trip`, `/oob-kill/health`) -> `127.0.0.1:9199` | Session cookie + CSRF (UI) or `emergency_token` (Telegram/CLI); **zero TOTP** | SW `NetworkOnly` (never cached) |
| `/webhooks/v1/*` | External signed ingress (`/webhooks/v1/signals/{source_id}`, `/webhooks/v1/telegram`) | Per-source HMAC-SHA256 (`±30 s` replay window) or Telegram secret header | `Cache-Control: no-store` |
| `/internal/*` | Loopback / Docker-network-only operational receivers (`/internal/alerts/alertmanager`) | Docker internal network + shared bearer token (blocked at Caddy edge) | Not exposed publicly |
| `/healthz`, `/readyz`, `/metrics` | Liveness probe, dependency readiness probe (PG/Valkey/NATS/OpenBao), Prometheus scrape | Loopback / Docker monitoring network only | Uncached |

### 2.3 Unified `ErrorBody` + RFC 7807 `application/problem+json` Error Envelope & Code Taxonomy
Reconciling `SPEC-0001` `ErrorBody { code, message, correlation_id }` with RFC 7807 `application/problem+json`, every `4xx` and `5xx` error returns `Content-Type: application/problem+json` using one **unified superset error JSON** carrying all 11 fields below with zero internal stack/secret leaks (sanitized via C12 `RedactedText`):
```json
{
  "code": "ERR_ANTI_TILT_LOCKED",
  "message": "max_daily_loss_paise cannot be loosened while NSE:FNO is in CONTINUOUS session; pass schedule_if_anti_tilt=true to queue for next trading day.",
  "correlation_id": "0195f7a4-2c1e-7a91-84c3-5f0d92a11c08",
  "status": 409,
  "type": "https://truefill.local/errors/anti-tilt-locked",
  "title": "Risk Loosening Blocked by Anti-Tilt Lock",
  "detail": "max_daily_loss_paise cannot be loosened while NSE:FNO is in CONTINUOUS session; pass schedule_if_anti_tilt=true to queue for next trading day.",
  "instance": "/api/v1/policies/activate",
  "request_id": "0195f7a4-2c1e-7a91-84c3-5f0d92a11c08",
  "retryable": false,
  "fields": { "max_daily_loss_paise": "loosening_prohibited_intraday" }
}
```
*Contract note:* `correlation_id` and `request_id` carry the same UUIDv7 trace identifier on direct calls (`message` mirrors sanitized `detail`), guaranteeing seamless compatibility for both `SPEC-0001` scaffold clients and RFC 7807 consumers.

| HTTP | Canonical `code` | Trigger Condition & Client Handling |
|---|---|---|
| `400` | `ERR_VALIDATION_FAILED`, `ERR_UNSAFE_SQL` | Schema violation, lot/tick mismatch, or non-`SELECT` AST on `/api/v1/lakehouse/query`. |
| `401` | `ERR_AUTH_FAILED`, `ERR_TOTP_REQUIRED_OR_INVALID`, `ERR_BAD_WEBHOOK_SIGNATURE` | Expired session, missing/invalid RFC 6238 `X-TOTP-Code`, bad HMAC-SHA256, or `|now - ts| > 30 s`. |
| `403` | `ERR_CSRF_INVALID`, `ERR_CERT_INVALID_OR_REVOKED`, `ERR_ROLE_FORBIDDEN` | Missing CSRF header, revoked/missing 283B C18 certificate, or paper/autofactory role boundary breach. |
| `404` | `ERR_NOT_FOUND` | Unknown order, strategy, dossier, snapshot hash, or FY entity. |
| `409` | `ERR_IDEMPOTENCY_CONFLICT`, `ERR_ANTI_TILT_LOCKED`, `ERR_UNSEALED_PARTITIONS`, `ERR_DOSSIER_STALE_MARGIN`, `ERR_TAX_UNRESOLVED_DIFFS`, `ERR_DUPLICATE_DELIVERY`, `ERR_HOST_SESSION_LOCKED`, `ERR_PINNED_ACTIVE_RISK`, `ERR_BROKER_SINGLE_SYMBOL_LOCK` | Reused `X-Idempotency-Key` with different payload, C16 intraday loosening block, C13 unsealed snapshot, C18 stale margin, unresolved C21 `> ₹1` / `MISSING_OPENING_LOT` diff blocking FY lock, duplicate webhook delivery ID, stale `host_session_locks` / broker active-session conflict (`RACE-19`), C22 demotion blocked while active position/cert/shadow or single-symbol pin holds (`RACE-20`), or breach of `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05)` (`BlockReason::BrokerSingleSymbolLock`). |
| `422` | `ERR_BOUNDS_VIOLATION` | Out-of-range bounded config value (for example `[autofactory]` budget caps or `limit > 200`). |
| `423` | `ERR_KILL_SWITCH_TRIPPED` | Live opening/scale-in mutation attempted while C19 Kill Latch is tripped (returns active `scope`, `mode`, `latch_epoch`). |
| `429` | `ERR_RATE_LIMITED` | Rate class exhausted; returns `Retry-After` header (never returned on `/oob-kill/*`). |
| `503` | `ERR_DEPENDENCY_UNAVAILABLE`, `ERR_STALE_BROKER_CAPITAL` | PostgreSQL, Valkey safety pool, OpenBao Transit, or broker session unreachable (fail-closed), or `LiveBrokerAccountState` poll age `> 30 s` (`BlockReason::StaleBrokerCapital`; pre-order freshness requires `<= 5 s`). |

### 2.4 Security, Idempotency, Pagination & Rate-Limit Rules
1. **`X-Idempotency-Key` (`24 h` Valkey Dedup via `app_resilience`):** Mandatory on all state-mutating `POST`/`PUT`/`PATCH` requests (`UUIDv4` or `16–64` char ASCII key). `api-gateway` reuses **`app_resilience::{claim_idempotency, complete_idempotency, check_or_store_idempotency}`** to store `{request_sha256, http_status, response_body}` in `truefill-redis-safety` under `tf:api:idem:{operator_id}:{key}` (`TTL = 86_400 s`). Identical retries return the cached response verbatim; mismatched payloads with the same key return `409 ERR_IDEMPOTENCY_CONFLICT`.
2. **`X-TOTP-Code` Header (Risk-Increasing Mutation Tier):** Required (6-digit RFC 6238 code verified via OpenBao `transit/keys/app-auth-totp` and `totp-rs 6.0.0`, single-use window rejecting replay within the same 30 s step) on every high-trust mutation (`TOTP` tier in Section 3). Plain-English UI prompts label this **"6-Digit Phone Code (Authenticator App)"** (Apple Passwords / Google Authenticator / 1Password / Authy; **never** an SMS OTP, **never** required for Emergency Stop or tightening risk limits) via optional `totp_prompt_meta` (§2.5). For backward compatibility with existing component DTOs, endpoints that also accept `totp_code` in JSON validate exact equality if both header and body are sent, preferring `X-TOTP-Code` as the canonical header.
3. **CSRF Protection:** All browser mutations require `X-CSRF-Token` matching the session's bound CSRF token alongside `Origin`/`Referer` host verification on the private Tailscale domain.
4. **Cursor Pagination:** List endpoints accept `?cursor=<opaque_base64url>&limit=<1..200>` (default `50`, hard max `200`; `> 200` returns `422 ERR_BOUNDS_VIOLATION`) and return a uniform cursor envelope:
```typescript
export interface PaginatedResponse<T> {
  items: T[];
  next_cursor: string | null; // Opaque base64url(last_sort_key_tuple); null on final page
  has_more: boolean;
  total_estimate?: number;    // Optional planner/indexed estimate; never runs full-table COUNT(*)
}
```
5. **Rate-Limit Classes (`app_resilience::RateLimiter`; `tower_governor 0.8.0` evaluated Axum 0.8 alternative):**
   - `RL_OOB_BYPASS`: **Unlimited** (dedicated Tokio runtime handle, zero middleware queue — `/oob-kill/*` ONLY).
   - `RL_READ_FAST`: `120 req/min` burst `40` (status, blotters, margins, notifications, matrix).
   - `RL_READ_HEAVY`: `20 req/min` burst `5` (DataFusion SQL query, `pgvector` similarity, C08 replay, CSV/ZIP exports).
   - `RL_MUTATE_STD`: `60 req/min` burst `15` (job pause/replay, tags, notifications ack, autofactory toggle).
   - `RL_MUTATE_TOTP`: `10 req/min` burst `3` (C18 cert sign, C19 re-arm confirm, C16 activate, C10 override, C21 FY lock; `5` failed TOTP attempts trigger `5 min` lockout + C12 `P0` alert).
   - `RL_WEBHOOK_INBOUND`: `30 req/min` per `source_id` burst `10` (TradingView/Chartink/Telegram).
6. **Global Request Body Limit (`2 MiB` Default + Single `50 MiB` Override):** Per `SPEC-0001`, `api-gateway` enforces a hard **`2 MiB`** (`2 * 1024 * 1024` bytes) global request body limit via `DefaultBodyLimit::max(...)` across all routes. Exactly **one** route applies a higher route-level override: `POST /api/v1/tax/fy/{fy_label}/import-csv` (`50 MiB` for broker tradebook/contract-note CSV uploads). Oversized requests return HTTP `413 Payload Too Large` using the unified superset error envelope (`code: "ERR_PAYLOAD_TOO_LARGE"`).

### 2.5 Additive `v1` Detail Expansion, Storage Summary & Authenticator Prompt DTOs
To power full-page scrollable UI drawers (`ADR-UI-05`) while maintaining `#![forbid(unsafe_code)]`, `Int64` paise (`ARCH-02`), and strictly `3` segment-locked brokers (`Dhan = 1`, `Zerodha = 2`, `Fyers = 3`), the following **optional** additive `v1` fields are standardized on existing OpenAPI DTOs:

```typescript
export interface OrderLifecycleEventDto {
  stage: "CREATED" | "SENT" | "ACK" | "PARTIAL" | "FILLED" | "CANCELLED" | "REJECTED";
  ts_ist: string;             // Exact ISO-8601 +05:30 timestamp
  qty_cum: number;
  note?: string;              // Plain-English status note (zero internal IDs)
}

/** Optional row-expansion fields on OmsOrderDto, PositionSummaryDto & DecisionSummaryDto. */
export interface ExpandableTradeDetailFields {
  order_lifecycle_events?: OrderLifecycleEventDto[];
  slippage_bps?: number;      // Integer basis points vs expected fill
  slippage_paise?: number;    // Exact Int64 paise (ARCH-02; never float INR)
  plain_explainer?: string;   // Plain-English "What this means" summary (ADR-UI-04)
}

/** Optional lean-lakehouse telemetry on tier-budgets, host/profile, memo/stats & status DTOs. */
export interface StorageSummaryDto {
  total_gb_yr: 15;                    // ~15 GB/yr live / ~29 GB 5-yr / <= 45 GB cap (ADR-C13-07)
  silver_gb_yr: number;               // ~11.8 GB/yr Silver (DeltaTickDedup + >90d ATM ± 6 + >180d ZSTD19)
  gold_gb_yr: number;                 // ~2.0 GB/yr Gold (Float16 + BYTE_STREAM_SPLIT + ZSTD19)
  pg_meta_mb_yr: number;              // < 120 MB/yr permanent PG records
  tier_b_aged_partitions: number;     // >90d outer-wing & >180d Tier-B partitions aged/archived
  registry_memo_cap_gib: number;           // Auto-sized C14 memo cap within [2..16] GiB
  gold_float16_non_monetary?: boolean; // true: Float16 strictly for non-monetary features
}

/** Optional UX helper metadata attached to TOTP-tier preflight/challenge & UI copy endpoints. */
export interface TotpPromptMetaDto {
  app_name_hint: "Authenticator App (offline 30s code)";
  delivery_type?: "TOTP_OFFLINE_30S";  // Never SMS OTP
  required_for_emergency_stop?: false;
  required_for_tightening_limits?: false;
}
```

---

## 3. Complete REST Endpoint Inventory Across All 24 Components (`C01..C23 + UI`)

*Auth/TOTP Tiers:* `INTERNAL` (Docker/loopback network), `SESSION` (Operator session cookie or JWT), `CSRF` (Session + CSRF + `X-Idempotency-Key`), `TOTP` (`CSRF` + `X-TOTP-Code` RFC 6238), `OOB` (Session+CSRF or `emergency_token`, **zero TOTP**), `HMAC` (Signed webhook).

### 3.1 System, Health, Portfolio & UI Preferences (`UI` / Core)
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/healthz` | `INTERNAL` | `200 OK { status: "ok", version }` (pure process liveness) | `RL_OOB_BYPASS` |
| `GET` | `/readyz` | `INTERNAL` | `200 OK / 503` checking PG17, Valkey safety/cache, NATS JS, OpenBao | `RL_READ_FAST` |
| `GET` | `/metrics` | `INTERNAL` | Prometheus text exposition format (`tf_*` metrics) | `RL_READ_FAST` |
| `GET` | `/api/v1/system/status` | `SESSION` | `SystemStatusDto` (`mode`, `kill_state`, `feeds_ok`, `regime`, `open_pos`, `ts_ist`) | `RL_READ_FAST` |
| `GET` | `/api/v1/system/header-snapshot` | `SESSION` | `HeaderSnapshotDto` (hydrates Sticky Safety Header: MTM, Greeks, 50:50, 3 segment-locked broker dots [`Dhan F&O`, `Zerodha EQ`, `Fyers MCX`], unacked count) | `RL_READ_FAST` |
| `GET` | `/api/v1/portfolio/pnl` | `SESSION` | `?mode=LIVE\|PAPER` -> `PortfolioPnlDto` (`realized_paise`, `unrealized_paise`, `fees_paise`, `net_paise`, `margin_used_bps`, `cash_ratio_bps`) | `RL_READ_FAST` |
| `GET` | `/api/v1/portfolio/positions` | `SESSION` | `?mode=LIVE\|PAPER&cursor=&limit<=200` -> `Paginated<PositionSummaryDto>` | `RL_READ_FAST` |
| `GET` | `/api/v1/search` | `SESSION` | `?q=<query>&limit<=50` -> `GlobalSearchDto` (strategies, decisions, instruments, jobs, tax diffs) | `RL_READ_FAST` |
| `GET` | `/api/v1/ui/preferences` | `SESSION` | `UiOperatorPreferencesDto` (`default_mode`, `ws_conflation_ms`, `audio_profile`) | `RL_READ_FAST` |
| `PUT` | `/api/v1/ui/preferences` | `CSRF` | `UpdateUiPreferencesReq` -> `UiOperatorPreferencesDto` | `RL_MUTATE_STD` |
| `GET` | `/api/v1/ui/saved-views` | `SESSION` | `?route_path=` -> `Vec<UiSavedViewDto>` | `RL_READ_FAST` |
| `POST` | `/api/v1/ui/saved-views` | `CSRF` | `CreateSavedViewReq` -> `201 Created UiSavedViewDto` | `RL_MUTATE_STD` |

### 3.2 Auth & Brokers ([C01](../components/C01_broker_gateway_market_data.md))
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/brokers/health` | `SESSION` | `?broker_account_id=` -> `Vec<BrokerHealthDto>` (`auth_state`, `feed_p95_us`, `order_rtt_p95_ms`, `health_score`, `active_sockets`, `pinned_underlying_key`, `live_capital_state`: `LiveBrokerAccountState` age/freshness) | `RL_READ_FAST` |
| `POST` | `/api/v1/brokers/{id}/manual-auth` | `TOTP` | `{ request_token_or_code }` -> `{ state: "ACTIVE", expires_at }` (anti-CAPTCHA manual OAuth completion) | `RL_MUTATE_TOTP` |
| `POST` | `/api/v1/brokers/{broker_id}/manual-login` | `TOTP` | `{ request_token_or_code, redirect_uri? }` -> `{ broker_id, state: "ACTIVE", expires_at_ist }` (**View 01** manual login fallback alias for `/manual-auth`; zero CAPTCHA bypass) | `RL_MUTATE_TOTP` |
| `GET` | `/api/v1/brokers/balance-history` | `SESSION` | `?days=30&broker_id=` -> `BrokerBalanceHistoryDto` (daily `cash_balance_paise`, `free_margin_paise`, `used_margin_paise`, `collateral_after_haircut_paise` per segment-locked broker; **View 01** 30-day sparkline) | `RL_READ_FAST` |
| `GET` | `/api/v1/instruments/chain` | `SESSION` | `?exchange=NSE&underlying=NIFTY&expiry=20261231&strikes_around_atm=10` -> `OptionChainSnapshotDto` (`spot_or_fut_ltp_1e4`, `atm_strike_1e4`, strikes with L5 + Black-76 Greeks) | `RL_READ_FAST` |
| `POST` | `/api/v1/instruments/chain/payoff-preview` | `SESSION` | `{ broker_id, underlying, expiry, legs: [{ instrument_key, side, lots, limit_price_1e4 }] }` -> `PayoffPreviewDto` (expiry & T+0 payoff points in `Paise(i64)`, max profit/loss, breakevens, est charges & margin; **View 02** payoff drawer; zero browser math) | `RL_READ_FAST` |
| `GET` | `/api/v1/brokers/reconciliation/diffs` | `SESSION` | `?state=OPEN&severity=P0&cursor=&limit<=200` -> `Paginated<ReconciliationDiffDto>` | `RL_READ_FAST` |
| `POST` | `/api/v1/brokers/reconciliation/diffs/{diff_id}/resolve` | `TOTP` | `{ resolution_action, reason }` -> `ReconciliationDiffDto` (`OPERATOR_RESOLVED`, logged in `app-audit`) | `RL_MUTATE_TOTP` |

### 3.3 OMS & Action Center ([C02](../components/C02_oms_l5_simulator.md))
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/oms/{mode}/approvals` | `SESSION` | `mode=live\|paper` -> `Vec<PendingApprovalCardDto>` (with live L5 mid, est margin, TTL countdown) | `RL_READ_FAST` |
| `POST` | `/api/v1/oms/{mode}/approvals/{order_id}/decide` | `TOTP` (if `live`) / `CSRF` (`paper`) | `{ decision: "APPROVE"\|"REJECT", reason }` -> `OrderDecisionAckDto` | `RL_MUTATE_TOTP` |
| `POST` | `/api/v1/action-center/{req_id}/approve` | `TOTP` (if `live`) / `CSRF` (`paper`) | Action Center facade forwarding cleanly to `/api/v1/oms/{mode}/approvals/{order_id}/decide` (used by UI + C12 Telegram `/approve`) | `RL_MUTATE_TOTP` |
| `POST` | `/api/v1/action-center/{req_id}/reject` | `CSRF` | `{ reason }` -> rejects pending Semi-Auto order (used by UI + C12 Telegram `/reject`) | `RL_MUTATE_STD` |
| `GET` | `/api/v1/oms/{mode}/orders` | `SESSION` | `?state=&strategy_id=&cursor=&limit<=200` -> `Paginated<OmsOrderDto>` (incl. `client_order_id`, `broker_tag`, `order_intent`) | `RL_READ_FAST` |
| `GET` | `/api/v1/oms/calibration` | `SESSION` | Weekly Loop 1 fill-realism calibration review (`active_version`, `pending_version`, 3-broker slippage drift, KS stats) | `RL_READ_FAST` |
| `POST` | `/api/v1/oms/calibration/{version}/approve` | `TOTP` | `{ notes, totp_code? }` -> verifies persisted C27 step-up TOTP and activates weekly L5 simulator calibration in `app-audit` | `RL_MUTATE_TOTP` |
| `POST` | `/api/v1/oms/calibration/{version}/reject` | `CSRF` | `{ notes }` -> keeps conservative slippage assumptions and records rejection in `app-audit` | `RL_MUTATE_STD` |

### 3.4 RMS, SPAN & Charges ([C03](../components/C03_indian_rms_span_charges.md))
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/rms/accounts/{broker_account_id}/margin` | `SESSION` | `MarginSnapshotDto` (`LiveBrokerAccountState` polled every `15 s` / `<= 5 s` pre-order freshness / `> 30 s` `BlockReason::StaleBrokerCapital`, `local_span_paise`, `broker_used_paise`, `cash_avail_paise`, `effective_collateral_paise`, `cash_shortfall_paise`, `daily_interest_paise`, `drift_bps`, `strategy_capital_spec`: `StrategyCapitalSpec`, `active_underlying_lock`: `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05)`) | `RL_READ_FAST` |
| `GET` | `/api/v1/rms/accounts/{broker_account_id}/stress` | `SESSION` | `StressMatrixDto` (`7x3` Spot `-10%..+10%` x IV `-20%..+20%` PnL grid in `Paise(i64)` + per-underlying Greeks) | `RL_READ_FAST` |
| `POST` | `/api/v1/rms/what-if/margin` | `SESSION` | `{ broker_account_id, strategy_capital_spec?, legs: [{ instrument_id, side, qty, limit_price_1e4 }] }` -> `WhatIfMarginDto` (incremental SPAN, `LiveBrokerAccountState` freshness check, `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05)` lock check, full SEBI pre-trade checklist, 50:50 impact, projected charges, `DossierFitnessReport`) | `RL_READ_FAST` |
| `PUT` | `/api/v1/rms/profiles/{level}/{target_key}` | `TOTP` | `RmsLimitProfileReq` -> updates limit profile (enforces C16 Anti-Tilt Lock if loosening intraday) | `RL_MUTATE_TOTP` |

### 3.5 Discovery & Strategy Lab ([C04](../components/C04_automated_strategy_discovery.md))
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/discovery/overview` | `SESSION` | Complete Paper `07.1`–`07.9` Strategy Discovery payload (KPIs, 5-stage funnel, scatter, coverage, 3 segment-locked winners, 6-pillar matrix, edge cases, system states, shadow slots) | `RL_READ_FAST` |
| `GET` | `/api/v1/discovery/campaigns` | `SESSION` | Lists Strategy Discovery campaigns and checkpoint progress | `RL_READ_FAST` |
| `POST` | `/api/v1/discovery/campaigns` | `CSRF` | `{ segment, payoff_template, max_micro_batches, max_trials_budget?, stop_time_cutoff_ist? }` -> `202 Accepted` (enqueues C11 Lane 3 `c04.discovery_campaign`) | `RL_MUTATE_STD` |
| `POST` | `/api/v1/discovery/campaigns/{campaign_id}/retry` | `CSRF` | Resumes an interrupted discovery campaign from its last saved checkpoint batch -> `202 Accepted` | `RL_MUTATE_STD` |
| `GET` | `/api/v1/strategies` | `SESSION` | Summary list of discovered strategies with broker segment lock, verdict, fingerprint, and paper shadow status | `RL_READ_FAST` |
| `GET` | `/api/v1/strategies/{strategy_id}/ir` | `SESSION` | `StrategyIrDto` (typed dimensional AST, canonical CBOR hash, 7 feature families) | `RL_READ_FAST` |
| `GET` | `/api/v1/strategies/{strategy_id}/gauntlet` | `SESSION` | `GauntletReportDto` (6-stage CPCV paths, WFO, DSR with `global_n`, PBO, plateau surface, `2x` cost stress, provenance split) | `RL_READ_FAST` |
| `POST` | `/api/v1/strategies/{strategy_id}/send-to-paper` | `CSRF` | `{ operator_note? }` -> enrolls passing strategy strictly into `PAPER_SHADOW` (`409` if non-passing, duplicate, or shadow slots full; zero live broker secrets) | `RL_MUTATE_STD` |

### 3.6 Strategy ML & Drift ([C05](../components/C05_strategy_ml_runtime_management.md))
*Backed by pure-Rust `crates/tf-ml` and `services/ml-service` (`:3001`, `forust-ml 0.8.1` + `candle-core 0.11.1`/`candle-nn 0.11.1` + `objc2-metal 0.3.2` + `ndarray 0.17`; zero Python runtime).*

| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/ml/models` | `SESSION` | `AllMlModelsRespDto` (all registered helper & trained models with drift, calibration & version history) | `RL_READ_FAST` |
| `GET` | `/api/v1/ml/models/{strategy_id}` | `SESSION` | `Vec<MlModelScorecardDto>` (Champion, Challenger, Retired models with Brier/lift/ablation metrics) | `RL_READ_FAST` |
| `GET` | `/api/v1/ml/drift/{ml_model_hash}` | `SESSION` | `MlDriftReportDto` (10-bin PSI breakdown, live vs baseline Brier, `ModelHealth` fallback state) | `RL_READ_FAST` |
| `POST` | `/api/v1/ml/models/{ml_model_hash}/health-check` | `SESSION` | `MlHealthCheckRespDto` (re-evaluates drift via `tf_ml::drift::DriftMonitor` and persists health state) | `RL_READ_FAST` |
| `POST` | `/api/v1/ml/models/{ml_model_hash}/rollback` | `SESSION` | `{ target_version, reason }` -> zero-TOTP safety-brake rollback to archived model version | `RL_MUTATE_STD` |
| `POST` | `/api/v1/ml/models/{ml_model_hash}/clear-fallback` | `TOTP` | `{ reason }` -> clears auto-fallback after C27 TOTP + replay/lockout guard (`app-audit`) | `RL_MUTATE_TOTP` |

### 3.7 Market Regime Engine ([C06](../components/C06_market_regime_engine.md))
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/regime/current` | `SESSION` | `CurrentRegimeDto` (6-Macro + 4-Intraday probability vectors, GEX, BOCPD `changepoint_prob`, dwell timers, 60d timeline, 2h shift curve, market-structure KPIs) | `RL_READ_FAST` |
| `GET` | `/api/v1/regime/affinity-matrix` | `SESSION` | `RegimeAffinityMatrixRespDto` (Bayesian affinity cells, Top-20 compatibility rows, underserved regimes) | `RL_READ_FAST` |
| `GET` | `/api/v1/regime/allocations` | `SESSION` | `RegimeAllocationsRespDto` (per-strategy directives, `<= 0.65` correlation cap, `12%` target vol) | `RL_READ_FAST` |
| `GET` | `/api/v1/regime/affinity-matrix` | `SESSION` | `RegimeAffinityMatrixDto` (NIG Bayesian posteriors + `UnderservedRegimeReport` rankings) | `RL_READ_FAST` |
| `GET` | `/api/v1/regime/allocations` | `SESSION` | `RegimeAllocationsDto` (`StrategyAllocation`, pairwise correlation `<= 0.65`, portfolio vol vs `12%` target) | `RL_READ_FAST` |

### 3.8 Position Management ([C07](../components/C07_position_management.md))
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/positions/{position_id}/tranches` | `SESSION` | `PositionTranchesDto` (weighted avg entry `_1e4`, `combined_stop_1e4`, `locked_risk_paise <= 1.0R`, roll history) | `RL_READ_FAST` |
| `GET` | `/api/v1/positions/{position_id}/attribution` | `SESSION` | `PositionAttributionDto` (`base_entry_paise`, `pyramid_alpha_paise`, `scale_out_alpha_paise`, `roll_hedge_paise`) | `RL_READ_FAST` |

### 3.9 Decision Ledger, Complete Trade Journal & Post-Exit Replay ([C08](../components/C08_decision_ledger_post_exit_rl.md))
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/ledger/decisions` | `SESSION` | `?mode=&strategy_id=&taken=&from_ts=&to_ts=&cursor=&limit<=200` -> `Paginated<DecisionSummaryDto>` + aggregate zero-paise waterfall | `RL_READ_FAST` |
| `GET` | `/api/v1/ledger/decisions/{decision_id}/replay` | `SESSION` | `?include_ghost_ticks=true` -> `DecisionReplayDto` (`PreTradeSnapshot`, `trade_actions[]`, `AttributionWaterfall`, `post_exit_outcomes[]` `+5m..Expiry`) | `RL_READ_HEAVY` |
| `POST` | `/api/v1/ledger/decisions/{decision_id}/similar` | `SESSION` | `{ k: 20, mode_filter?, min_coverage_pct?: 98.0 }` -> `Vec<SimilarSetupDto>` (`pgvector` HNSW cosine search `< 50 ms` via `app_db::format_vector_literal`, coalesced via `app_cache::SingleFlightGroup`) | `RL_READ_HEAVY` |
| `PATCH` | `/api/v1/ledger/decisions/{decision_id}/tags` | `CSRF` | `{ tags: string[], notes: string }` -> updates operator annotations only (financial columns immutable) | `RL_MUTATE_STD` |
| `GET` | `/api/v1/ledger/postmortems/latest` | `SESSION` | `?cadence=DAILY\|WEEKLY` -> `PostMortemReportDto` (`PostMortemFactsJson`, grounded narrative, `hallucination_guard_passed`) | `RL_READ_FAST` |
| `POST` | `/api/v1/ledger/exports` | `CSRF` | `{ format: "CSV"\|"NDJSON"\|"PARQUET", from_date, to_date, mode }` -> `202 Accepted { job_id, sha256? }` | `RL_READ_HEAVY` |
| `GET` | `/api/v1/journal/rollups` | `SESSION` | `?period=daily\|weekly\|monthly\|yearly&calendar=fy\|cal&group_by=broker\|strategy\|symbol\|segment\|regime\|dow\|hour\|side\|playbook\|mistake&from=&to=` -> `JournalRollupsResponseDto` (exact `Paise(i64)` net/gross/fees/slippage buckets, win rate, profit factor, avg edge ratio, avg giveback bps; **View 07**) | `RL_READ_FAST` |
| `GET` | `/api/v1/journal/calendar` | `SESSION` | `?year=&calendar=fy\|cal` -> `JournalCalendarResponseDto` (daily net P&L in `Paise(i64)`, trade count, skipped count, best/worst day for Monthly P&L Heatmap SVG; **View 07**) | `RL_READ_FAST` |
| `GET` | `/api/v1/journal/trades/{decision_id}/timing-counterfactual` | `SESSION` | `TradeTimingCounterfactualDto` (Entry Score `0–100`, shifted-entry curve `-15m..Actual..+15m` w/ `stopped_out` flags, Exit Score `0–100`, Edge Ratio, Giveback %, Price & Position MAE/MFE, risk-bounded shifted-exit curve `-15m..Actual..+60m..Close`, itemized fees & slippages waterfall, structured entry/exit reasons; **View 07** deep-dive) | `RL_READ_HEAVY` |
| `GET` | `/api/v1/journal/comparisons/models` | `SESSION` | `?window=&regime=` -> `ModelComparisonMatrixDto` (Model A vs Model B vs Simple Rules stats matrix: accuracy, lift, Brier, profit factor, win rate, entry/exit efficiency, slippage bps; **View 07**) | `RL_READ_FAST` |
| `GET` | `/api/v1/journal/comparisons/strategies` | `SESSION` | `?window=&regime=` -> `StrategyComparisonMatrixDto` (Strategy vs Strategy stats matrix across trades, net `Paise(i64)`, win rate, profit factor, max DD, Sharpe, avg edge ratio, cost drag %; **View 07**) | `RL_READ_FAST` |
| `GET` | `/api/v1/journal/rl-evolution` | `SESSION` | `?entity_type=model\|strategy&entity_id=` -> `RlEvolutionTimelineDto` (`v1 -> v2 -> v3 -> v4` version snapshots: accuracy, profit factor, win rate, entry/exit efficiency, slippage bps; **View 07**) | `RL_READ_FAST` |
| `PATCH` | `/api/v1/journal/trades/{decision_id}/tags` | `CSRF` | `UpdateJournalTradeTagsReq` (`playbook_tags`, `mistake_tags`, `notes`) -> `JournalTradeTagsDto` (financial columns strictly immutable; emits `tf.journal.rollups.updated`; **View 07**) | `RL_MUTATE_STD` |

#### Canonical `C08` Complete Trade Journal Rust DTOs (`services/api-gateway/src/dto/journal.rs`, `#![forbid(unsafe_code)]`)
```rust
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JournalPeriod { Daily, Weekly, Monthly, Yearly }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JournalCalendarKind { Fy, Cal }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JournalGroupBy {
    Broker, Strategy, Symbol, Segment, Regime, Dow, Hour, Side, Playbook, Mistake,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JournalRollupBucketDto {
    pub bucket_key: String,
    pub display_label: String,
    pub period_start_ist: String,
    pub taken_trades: u32,
    pub skipped_signals: u32,
    pub gross_pnl_paise: i64,         // ARCH-02 Int64 paise
    pub fees_paise: i64,
    pub slippage_paise: i64,
    pub net_pnl_paise: i64,
    pub win_rate_bps: u32,            // 0..=10_000
    pub profit_factor_1e4: i64,       // e.g. 18_500 = 1.85x
    pub avg_entry_score: u8,          // 0..=100
    pub avg_exit_score: u8,           // 0..=100
    pub avg_edge_ratio_1e4: i64,
    pub avg_giveback_bps: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JournalRollupsResponseDto {
    pub period: JournalPeriod,
    pub calendar: JournalCalendarKind,
    pub group_by: JournalGroupBy,
    pub from_ist: String,
    pub to_ist: String,
    pub total_net_pnl_paise: i64,
    pub buckets: Vec<JournalRollupBucketDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JournalCalendarDayDto {
    pub trade_date_ist: String,       // YYYY-MM-DD
    pub net_pnl_paise: i64,
    pub fees_paise: i64,
    pub taken_trades: u32,
    pub skipped_signals: u32,
    pub best_symbol: Option<String>,
    pub dominant_regime: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JournalCalendarResponseDto {
    pub year: i32,
    pub calendar: JournalCalendarKind,
    pub ytd_net_pnl_paise: i64,
    pub green_days: u16,
    pub red_days: u16,
    pub flat_days: u16,
    pub days: Vec<JournalCalendarDayDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TimingShiftPointDto {
    pub offset_label: String,         // "-15m", "-10m", "-5m", "ACTUAL", "+5m", "+15m", "+60m", "CLOSE"
    pub offset_minutes: i32,
    pub hypothetical_price_1e4: i64,
    pub net_pnl_delta_paise: i64,     // Relative to actual fill, Int64 paise
    pub slippage_bps: i32,
    pub stopped_out: bool,            // True if shifted entry/exit breached stop rule
    pub risk_bounded: bool,           // True when C03/C07 max-risk cap applied
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ItemizedCostWaterfallDto {
    pub brokerage_paise: i64,
    pub stt_ctt_paise: i64,
    pub exchange_turnover_paise: i64,
    pub sebi_charges_paise: i64,
    pub stamp_duty_paise: i64,
    pub ipft_paise: i64,
    pub gst_paise: i64,
    pub decision_to_arrival_slippage_paise: i64,
    pub market_impact_slippage_paise: i64,
    pub total_cost_paise: i64,        // Exact sum == 0 paise discrepancy
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TradeTimingCounterfactualDto {
    pub decision_id: Uuid,
    pub broker_id: u8,                // 1=Dhan F&O, 2=Zerodha EQ, 3=Fyers MCX, 255=Sim
    pub symbol: String,
    pub entry_score: u8,              // 0..=100 ("Was Entry Perfect?")
    pub exit_score: u8,               // 0..=100 ("Was Exit Perfect?")
    pub edge_ratio_1e4: i64,
    pub giveback_bps: i32,
    pub price_mae_bps: i32,           // Price-space max adverse excursion
    pub price_mfe_bps: i32,           // Price-space max favorable excursion
    pub position_mae_paise: i64,      // Position-space Int64 paise
    pub position_mfe_paise: i64,
    pub entry_shifts: Vec<TimingShiftPointDto>,
    pub exit_shifts: Vec<TimingShiftPointDto>,
    pub itemized_costs: ItemizedCostWaterfallDto,
    pub structured_entry_reasons: Vec<String>,
    pub structured_exit_reasons: Vec<String>,
    pub playbook_tags: Vec<String>,
    pub mistake_tags: Vec<String>,
    pub coverage_pct_bps: u32,        // 9800 = 98.00%
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ComparisonMatrixRowDto {
    pub entity_id: String,
    pub display_name: String,
    pub kind: String,                 // "MODEL" | "BASELINE_RULES" | "STRATEGY"
    pub sample_trades: u32,
    pub net_pnl_paise: i64,
    pub win_rate_bps: u32,
    pub profit_factor_1e4: i64,
    pub accuracy_bps: Option<u32>,
    pub brier_1e4: Option<i64>,
    pub avg_entry_score: u8,
    pub avg_exit_score: u8,
    pub avg_slippage_bps: i32,
    pub cost_drag_bps: u32,
    pub max_drawdown_paise: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ModelComparisonMatrixDto {
    pub window: String,
    pub regime: Option<String>,
    pub rows: Vec<ComparisonMatrixRowDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StrategyComparisonMatrixDto {
    pub window: String,
    pub regime: Option<String>,
    pub rows: Vec<ComparisonMatrixRowDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RlEvolutionPointDto {
    pub version_label: String,        // "v1", "v2", "v3", "v4"
    pub deployed_at_ist: String,
    pub accuracy_bps: u32,
    pub profit_factor_1e4: i64,
    pub win_rate_bps: u32,
    pub entry_efficiency_score: u8,   // 0..=100
    pub exit_efficiency_score: u8,    // 0..=100
    pub avg_slippage_bps: i32,
    pub sample_trades: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RlEvolutionTimelineDto {
    pub entity_type: String,          // "model" | "strategy"
    pub entity_id: String,
    pub points: Vec<RlEvolutionPointDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UpdateJournalTradeTagsReq {
    pub playbook_tags: Vec<String>,
    pub mistake_tags: Vec<String>,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JournalTradeTagsDto {
    pub decision_id: Uuid,
    pub playbook_tags: Vec<String>,
    pub mistake_tags: Vec<String>,
    pub notes: String,
    pub updated_at_ist: String,
}
```

### 3.10 Unified Deterministic Kernel & Replay ([C09](../components/C09_unified_deterministic_kernel.md))
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/kernel/{mode}/shards/{shard_id}/status` | `SESSION` | `KernelShardStatusDto` (`kernel_version`, `seq_processed`, `rolling_state_hash`, 4 SPSC utilizations, `p99_step_us`, C19 heartbeat) | `RL_READ_FAST` |
| `POST` | `/api/v1/kernel/replay/verify` | `CSRF` | `{ segment_id, counterfactual_override? }` -> `ReplayVerifyReportDto` (BLAKE3 `state_hash` parity + `0 paise` delta check) | `RL_READ_HEAVY` |
| `POST` | `/api/v1/kernel/{mode}/shards/{shard_id}/checkpoint` | `CSRF` | Triggers out-of-cycle `PersistWalCheckpoint` without pausing the hot loop (`202 Accepted`) | `RL_MUTATE_STD` |

### 3.11 Bi-Temporal Market Rules & Circular Radar ([C10](../components/C10_bitemporal_market_rules_ledger.md))
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/rules/as-of` | `SESSION` | `?exchange=NSE&segment=FNO&underlying=NIFTY&effective_ts=&knowledge_ts=` -> `RulesAsOfDto` (`rules_snapshot_hash`, contract/fee/tax/ban state) | `RL_READ_FAST` |
| `GET` | `/api/v1/rules/session` | `SESSION` | `?exchange=MCX&segment=COM&broker_id=1&ts_ns=` -> `SessionStateDto` (`phase`, `mcx_close_ist`, `next_transition_ns`, `amo_eligibility`) | `RL_READ_FAST` |
| `GET` | `/api/v1/rules/upcoming` | `SESSION` | `?horizon_days=30` -> `Vec<CircularImpactReportDto>` (`days_until_effective`, `impact_json`, `requires_governance_regate`) | `RL_READ_FAST` |
| `GET` | `/api/v1/rules/history` | `SESSION` | `?limit=50` -> `Paginated<RuleChangeHistoryDto>` (recent bi-temporal rule/limit/circular revisions w/ operator/source ref & effective timestamp; **View 04**) | `RL_READ_FAST` |
| `POST` | `/api/v1/rules/overrides` | `TOTP` | `{ table, key_fields, value_json, valid_from, valid_until, source_circular_ref, reason }` -> `201 Created` (closes prior `known_range`, recomputes `Arc<RulesSnapshot>`) | `RL_MUTATE_TOTP` |

### 3.12 Resumable Jobs & DAGs ([C11](../components/C11_resumable_job_workflow_engine.md))
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/jobs` | `SESSION` | `?lane=1\|2\|3&state=&cursor=&limit<=200` -> `Paginated<JobSummaryDto>` (`progress_pct`, `eta_secs`, `lease_token`) | `RL_READ_FAST` |
| `GET` | `/api/v1/jobs/{job_id}/logs` | `SESSION` | `?tail=200` -> `JobLogsTailDto` (redacted structured tail lines, timestamped IST, worker lane & checkpoint cursor; **View 05** live log drawer) | `RL_READ_FAST` |
| `GET` | `/api/v1/jobs/dags/{dag_run_id}` | `SESSION` | `DagRunGraphDto` (nodes, edges, `HARD_BLOCK` / `DEGRADED_CONTINUE` states, warnings) | `RL_READ_FAST` |
| `POST` | `/api/v1/jobs/dags/{dag_run_id}/cancel` | `CSRF` | `{ reason }` -> transactionally cancels all `QUEUED`/`WAITING_DEPS` nodes + signals `RUNNING` nodes | `RL_MUTATE_STD` |
| `POST` | `/api/v1/jobs/{job_id}/pause` | `CSRF` | Sets `pause_requested = true` + publishes `tf.jobs.control.{lane}` | `RL_MUTATE_STD` |
| `POST` | `/api/v1/jobs/{job_id}/resume` | `CSRF` | Resumes paused job from fenced `CheckpointCursor` | `RL_MUTATE_STD` |
| `POST` | `/api/v1/jobs/{job_id}/cancel` | `CSRF` | Cancels single job + publishes `tf.jobs.control.{lane}` | `RL_MUTATE_STD` |
| `POST` | `/api/v1/jobs/dlq/{dlq_id}/replay` | `CSRF` | `{ preserve_checkpoint: bool }` -> clones job with fresh `idempotency_key` and links `replayed_job_id` | `RL_MUTATE_STD` |

### 3.13 Notifications & Alerting ([C12](../components/C12_notification_alerting_engine.md))
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/notifications` | `SESSION` | `?severity=0..3&unacked_only=true&cursor=&limit<=100` -> `Paginated<NotificationDto>` | `RL_READ_FAST` |
| `POST` | `/api/v1/notifications/{notif_id}/ack` | `CSRF` | Publishes zero-conflation `tf.alerts.ack` and stops P0 `120 s` repeat escalation | `RL_MUTATE_STD` |
| `POST` | `/api/v1/notifications/push-subscriptions` | `CSRF` | Registers browser Web Push VAPID keys into `ui_push_subscriptions` | `RL_MUTATE_STD` |
| `POST` | `/api/v1/notifications/test-failover` | `CSRF` | Synthetic failover probe verifying Telegram -> PWA -> ntfy -> Email cascade (`< 5 s`) | `RL_MUTATE_STD` |
| `POST` | `/internal/alerts/alertmanager` | `INTERNAL` | Ingests Prometheus Alertmanager v4 webhook JSON -> maps labels to `P0`/`P1`/`P3` C12 envelopes | `RL_WEBHOOK_INBOUND` |

### 3.14 Medallion Lakehouse ([C13](../components/C13_medallion_data_pipeline.md))
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `POST` | `/api/v1/lakehouse/snapshots` | `CSRF` | `{ layer, dataset_name, exchanges, underlyings, date_from, date_to, rules_snapshot_hash }` -> `201 Created` (`dataset_snapshot_hash`) / `409 ERR_UNSEALED_PARTITIONS` | `RL_MUTATE_STD` |
| `GET` | `/api/v1/lakehouse/snapshots/{hash}/verify` | `SESSION` | `?deep_file_hash=true` -> `SnapshotVerifyDto` (`valid`, `verified_partitions`, `mismatched_files[]`) | `RL_READ_HEAVY` |
| `GET` | `/api/v1/lakehouse/quality` | `SESSION` | `?date=YYYY-MM-DD&exchange=NSE` -> `LakehouseQualityDto` (`real_coverage_pct`, `synth_pct`, `quarantined_count`, `open_issues`) | `RL_READ_FAST` |
| `POST` | `/api/v1/lakehouse/query` | `SESSION` | `{ snapshot_hash, sql, limit: 10000 }` (`SELECT`-only AST validated, `datafusion 56.0.0` / `arrow 60.1.0` / `parquet 60.3.0`) -> Arrow IPC or JSON rows | `RL_READ_HEAVY` |

### 3.15 Permutation Registry ([C14](../components/C14_permutation_search_registry.md)) & Apple Silicon Compute ([C15](../components/C15_apple_silicon_compute_engine.md))
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/registry/coverage` | `SESSION` | `?universe_key=&underlying=&strategy_family=&status=` -> 7D coverage matrix + white-space counts | `RL_READ_FAST` |
| `GET` | `/api/v1/registry/counters` | `SESSION` | `?universe_key=` -> `cumulative_unique_trials_n`, `holdout_touches_count`, per-family touch table | `RL_READ_FAST` |
| `GET` | `/api/v1/registry/trials/{trial_id}` | `SESSION` | Full 7-pass CBOR AST hash, 9 fingerprint dimensions, verdict, `FailReason`, staleness flags | `RL_READ_FAST` |
| `POST` | `/api/v1/registry/invalidate` | `TOTP` | `{ dimension: "KERNEL"\|"RULES"\|"DATASET", old_version, reason }` -> marks `is_stale = true` & purges Valkey keys | `RL_MUTATE_TOTP` |
| `GET` | `/api/v1/registry/memo/stats` | `SESSION` | Used GiB vs active auto-detected host cap (**`2–16 GiB`** C14 memo cap scaled by free disk), hit ratio %, active layer counts, last LRU eviction, optional `storage_summary` (`total_gb_yr: 20`, `silver_gb_yr`, `gold_gb_yr`, `tier_b_aged_partitions`, `registry_memo_cap_gib`) | `RL_READ_FAST` |
| `GET` | `/api/v1/system/compute/status` | `SESSION` | `BackendCapabilities`, CPU-vs-Metal crossovers, live VRAM vs `50%` cap, `MemoryPressureLevel`, last parity run | `RL_READ_FAST` |
| `POST` | `/api/v1/system/compute/self-test` | `CSRF` | `{ re_autotune: bool }` -> runs 5-kernel CPU-vs-Metal parity check (`<= 1e-5`) & refreshes Valkey auto-tune | `RL_READ_HEAVY` |
| `GET` | `/api/v1/system/ai-engine` | `SESSION` | Active `LocalAiEngineConfigDto` (`mode`, `provider`, `base_url`, `effective_container_url`, `model`, `recommended_model`, `status`, `discovered_models[]`, `last_probe_at`, `ac_only_guardrail`, `strip_thinking_tags`) — zero secrets (`ADR-C15-05`) | `RL_READ_FAST` |
| `POST` | `/api/v1/system/ai-engine/probe` | `CSRF` | `{ base_url?: string }` -> probes loopback `/v1/models` (`Splash` / `oMLX` / custom OpenAI-compatible; rejects non-loopback unless explicitly enabled), returns latency ms, model list, & detected engine family | `RL_READ_HEAVY` |
| `PUT` | `/api/v1/system/ai-engine` | `CSRF` | `{ mode: "auto"\|"splash"\|"omlx"\|"custom_openai"\|"ollama_legacy"\|"off", base_url?, model?, ac_only_guardrail?, strip_thinking_tags? }` -> validates bounds, persists host runtime profile, & hot-reloads non-hot-path LLM client (`C04`/`C08`/`C10`) | `RL_MUTATE_STD` |

### 3.16 User Constraints ([C16](../components/C16_user_constraints_policy_engine.md)) & Autonomous Alpha Loop ([C17](../components/C17_autonomous_alpha_loop.md))
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/policies/active` | `SESSION` | Active `PolicySet`, flat `EffectivePolicyTable` summary, any `SCHEDULED_NEXT_SESSION` pending version | `RL_READ_FAST` |
| `POST` | `/api/v1/policies/dry-run` | `SESSION` | `{ candidate: PolicySet, lookback_days }` -> `PolicyDryRunReport` (C08 replay diff) + `LooseningReport` + `shadowed_warnings` | `RL_READ_HEAVY` |
| `PUT` | `/api/v1/policies/activate` | `TOTP` (if loosening) / `CSRF` (tightening) | `{ candidate, reason, schedule_if_anti_tilt }` -> `200 OK` (applied), `202 Accepted` (scheduled next day), or `409 ERR_ANTI_TILT_LOCKED` | `RL_MUTATE_TOTP` |
| `GET` | `/api/v1/policies/runtime-state` | `SESSION` | Live daily/weekly/monthly loss in `Paise(i64)`, trade counts, cool-off timers, drawdown step-down multiplier | `RL_READ_FAST` |
| `GET` | `/api/v1/autofactory/status` | `SESSION` | `autonomy_enabled`, active campaign stage/progress, budget utilization bars, active `PAPER_SHADOW` slots (`<= 10`) | `RL_READ_FAST` |
| `POST` | `/api/v1/autofactory/toggle` | `CSRF` | `{ autonomy_enabled: bool, reason }` -> updates `tf:autonomy_enabled` (independent of C19 Kill Switch) | `RL_MUTATE_STD` |
| `PATCH` | `/api/v1/autofactory/config` | `CSRF` | Bounded `[autofactory]` budget/slot update (out-of-range returns `422 ERR_BOUNDS_VIOLATION`) | `RL_MUTATE_STD` |
| `GET` | `/api/v1/autofactory/campaigns/{campaign_id}/funnel` | `SESSION` | 7-stage funnel counts, Stage 1 gap scores, C14 rejection breakdown, C18 dossier links | `RL_READ_FAST` |
| `GET` | `/api/v1/autofactory/shadow-slots` | `SESSION` | `?status=ACTIVE\|GRADUATED\|EVICTED_LOW_RANK` -> ranked shadow slots + C08 parity metrics | `RL_READ_FAST` |

### 3.17 Lifecycle Gates ([C18](../components/C18_lifecycle_broker_approval_gates.md)), Kill Switch ([C19](../components/C19_failsafe_kill_switch.md)), Chaos ([C20](../components/C20_chaos_verification_harness.md)) & Tax Desk ([C21](../components/C21_indian_itr_tax_accounting.md))
| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/governance/matrix` | `SESSION` | All `(strategy_id, broker_account_id)` cells, 9-stage FSM status, cert expiry countdowns, CUSUM gauges | `RL_READ_FAST` |
| `POST` | `/api/v1/governance/dossiers` | `CSRF` | `{ strategy_id, broker_account_id, target_stage, max_capital_paise, max_lots }` -> compiles machine check scorecard | `RL_MUTATE_STD` |
| `POST` | `/api/v1/governance/dossiers/{dossier_id}/approve` | `TOTP` | `{ ttl_days, notes }` -> verifies TOTP, signs 283B `TRUEFILL-CERT-V1` via OpenBao Ed25519, broadcasts `tf.certs.updated` | `RL_MUTATE_TOTP` |
| `POST` | `/api/v1/governance/dossiers/{dossier_id}/reject` | `CSRF` | `{ reason_code, notes }` -> feeds structured rejection tag back to C14/C17 | `RL_MUTATE_STD` |
| `POST` | `/api/v1/governance/deployments/transition` | `CSRF` (zero-TOTP brake!) | `{ strategy_id, broker_account_id, target_stage: "DRAIN_ONLY"\|"RETIRED", reason_code, notes }` -> revokes cert & tags `180d` C14 zombie | `RL_MUTATE_STD` |
| `POST` | `/api/v1/governance/migrations` | `TOTP` | `{ strategy_id, from_broker_account_id, to_broker_account_id }` -> initiates Zero-Overlap Broker Migration | `RL_MUTATE_TOTP` |
| `POST` | `/oob-kill/trip` | `OOB` (**Zero TOTP!**) | `{ scope, target, mode: "HALT"\|"CANCEL_ALL"\|"FLATTEN_ALL", reason }` -> zero-rate-limit proxy to `127.0.0.1:9199/oob-kill/trip` | `RL_OOB_BYPASS` |
| `POST` | `/api/v1/kill/rearm/preflight` | `CSRF` | Step 1: runs live C01/C02 recon + quorum check -> `{ rearm_challenge_id, recon_snapshot_hash, expires_at_ns }` | `RL_MUTATE_TOTP` |
| `POST` | `/api/v1/kill/rearm/confirm` | `TOTP` | Step 2: `{ rearm_challenge_id, reason (>= 12 chars) }` -> clears latch, returns `{ armed: true, latch_epoch }` | `RL_MUTATE_TOTP` |
| `GET` | `/api/v1/chaos/scorecards` | `SESSION` | `?cursor=&limit<=50` -> read-only history of C20 20-drill (`D01..D20`) release scorecards (fault injection never exposed over API!) | `RL_READ_FAST` |
| `GET` | `/api/v1/tax/fy/{fy_label}/summary` | `SESSION` | `?pan_entity_id={uuid}` -> `TaxFySummaryDto` (`LIVE`-only, `!is_virtual_netting`: CG pre/post `2024-07-23`, 112A, BP, ICAI turnover, 44AB, Loss Set-Off, 234B/C) | `RL_READ_FAST` |
| `POST` | `/api/v1/tax/fy/{fy_label}/import-csv` | `CSRF` | Multipart (`axum` `"multipart"` feature) broker tradebook/contract-note CSV (`<= 50 MiB`; **sole route-level override above `2 MiB` global cap**) -> `{ inserted, skipped_duplicates, new_diffs }` | `RL_READ_HEAVY` |
| `POST` | `/api/v1/tax/fy/{fy}/reconcile-diff` | `CSRF` | `{ pan_entity_id, broker_id?, tolerance_paise?: 100 }` -> `TaxReconcileDiffDto` (re-runs ledger vs imported broker statement match, emits line-by-line diffs `> ₹1` & `MISSING_OPENING_LOT`; **View 10**) | `RL_READ_HEAVY` |
| `GET` | `/api/v1/tax/fy/{fy_label}/tlh-radar` | `SESSION` | `?pan_entity_id={uuid}` -> unrealized losing EQ Delivery lots + unused Sec 112A exemption | `RL_READ_FAST` |
| `POST` | `/api/v1/tax/fy/{fy_label}/expenses` | `CSRF` | `{ category, amount_paise, date_ist, invoice_ref }` -> adds deductible Schedule BP overhead row | `RL_MUTATE_STD` |
| `POST` | `/api/v1/tax/fy/{fy_label}/lock` | `TOTP` | `{ pan_entity_id, notes }` -> creates immutable `tax_fy_snapshots` version (fails `409 ERR_TAX_UNRESOLVED_DIFFS` if `MISSING_OPENING_LOT` or `> ₹1` diff) | `RL_MUTATE_TOTP` |
| `GET` | `/api/v1/tax/fy/{fy_label}/export-pack` | `SESSION` | `?pan_entity_id={uuid}&version=` -> streams signed 8-file `app-io` CA ZIP bundle (`< 2 s`) | `RL_READ_HEAVY` |

### 3.18 Dynamic Universe Screener (`C22` / `SUB-C22`), Host Runtime Auto-Detection & Offline Portable Switch
*Backed by `crates/tf-screener` (`#![forbid(unsafe_code)]`, `ARCH-13`), `m0021_tf_screener_and_host_runtime.rs` (`host_runtime_profiles`, `host_session_locks`), `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05)`, and offline portable export/import (zero peer-to-peer LAN/Tailscale multi-Mac sync).*

| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/screener/universe` | `SESSION` | `?tier=1\|2\|3&segment=&pinned_only=false&cursor=&limit<=200` -> `Paginated<UniverseMemberDto>` (active `ActiveUniverseSnapshot`, `tier`, `broker_id` [`1=Dhan F&O, 2=Zerodha EQ, 3=Fyers MCX`], `pinned_reason`, `pending_demotion`, `demote_eligible_at`) | `RL_READ_FAST` |
| `GET` | `/api/v1/screener/scores` | `SESSION` | `?run_id=&underlying=&min_score=&cursor=&limit<=200` -> `Paginated<ScreenerScoreDto>` (liquidity, spread, OI depth, vol/ATR, options chain health, composite score, rank delta) | `RL_READ_FAST` |
| `POST` | `/api/v1/screener/run` | `CSRF` | `{ profile?: "STANDARD"\|"EXPIRY"\|"DRY_RUN", force_recompute?: bool }` -> `202 Accepted { run_id, job_id, snapshot_version }` (enqueues C11 Lane 2/3 evaluation; emits `ActiveUniverseSnapshot` covering `12` Tier-A + `30` Tier-B underlyings without dropping pinned risk) | `RL_MUTATE_STD` |
| `POST` | `/api/v1/screener/pin` | `CSRF` | `{ instrument_key, tier: 1\|2, reason, expires_at? }` -> `200 OK UniverseMemberDto` (adds operator pin protecting instrument from C22 demotion; checks `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05)` for active live pins; logged in `app-audit`) | `RL_MUTATE_STD` |
| `POST` | `/api/v1/screener/exclude` | `CSRF` | `{ instrument_key, reason, expires_at? }` -> `200 OK UniverseMemberDto` (returns `409 ERR_PINNED_ACTIVE_RISK` if live position, active C18 cert, C17 `PAPER_SHADOW`, or single-symbol lock holds pin; queues `PENDING_DEMOTION` instead) | `RL_MUTATE_STD` |
| `GET` | `/api/v1/screener/tier-budgets` | `SESSION` | `TierBudgetsDto` (Tier-A `12` [`4` Dhan F&O + `5` Zerodha EQ + `3` Fyers MCX] & Tier-B `30` counts vs caps, **`storage_summary`**: **`total_gb_yr: 20`** [`silver_gb_yr`: `~17.2`, `gold_gb_yr`: `~2.8`, `Float16` non-monetary Gold, `tier_b_aged_partitions` `>180d`, `registry_memo_cap_gib`: `2–16`], `5+` yrs on `256 GB` SSD, broker WS utilization across the `3` live adapters) | `RL_READ_FAST` |
| `GET` | `/api/v1/host/profile` | `SESSION` | `HostRuntimeProfileDto` (`host_id`, `os_arch`, `cpu_cores`, `ram_gb`, `usable_free_disk_gb`, `computed_disk_cap_gb` [`<= 125 GB` on `256 GB` free, `<= 234 GB` on `512 GB` free, or `floor(usable_free_disk_gb * 0.65)` on unknown cloud VM], `ac_power`, `thermal_duty_pct`, `metal_cap_pct`, `registry_memo_gib`, `session_lock_status`) | `RL_READ_FAST` |
| `POST` | `/api/v1/host/detect` | `CSRF` | `{ persist?: bool, re_autotune?: bool }` -> `200 OK HostRuntimeProfileDto` (probes CPU/RAM/GPU/SSD on any Mac or unknown Linux cloud VM, recomputes Docker/Metal/C14/disk budgets, updates `host_runtime_profiles`, zero manual hardware file editing) | `RL_MUTATE_STD` |
| `GET` | `/api/v1/host/storage-profiles` | `SESSION` | `Vec<StorageProfileDto>` (`profile`, `compose_file`, `docker_ram_cap_gb`, `bronze_days`, `registry_memo_gib`, `pg_cold_offload_days`, `disk_cap_gb`, `projected_local_years`, `remotes`: `["usb_vault_crypt","gdrive_ultra_crypt?"]`) | `RL_READ_FAST` |
| `POST` | `/api/v1/host/portable/export` | `TOTP` | `{ destination: "usb_vault_crypt"\|"gdrive_ultra_crypt", drain_live?: bool, include_openbao_snapshot: true, reason }` -> `202 Accepted { export_id, bundle_path, estimated_gb, blake3_manifest_sha256 }` (drains current host cleanly, releases `host_session_locks`, exports encrypted `TFWL` WAL + `pg_dump` + OpenBao Raft snapshot + `CompactL5Codec` deltas for offline switch; fails `409 ERR_HOST_SESSION_LOCKED` if un-drained live orders exist) | `RL_MUTATE_TOTP` |
| `POST` | `/api/v1/host/portable/import` | `TOTP` | `{ source: "usb_vault_crypt"\|"gdrive_ultra_crypt", bundle_path, verify_blake3: true, auto_detect_host: true, reason }` -> `202 Accepted { import_id, detected_profile, session_lock_acquired: true }` (verifies BLAKE3 manifest, restores PG/WAL/OpenBao/lakehouse onto any Mac or unknown Linux cloud VM, runs host auto-detect, acquires fresh `host_session_locks` row after broker active-session check; zero peer networking) | `RL_MUTATE_TOTP` |
| `POST` | `/api/v1/host/archive/migrate-off-gdrive` | `TOTP` | `{ target_remote: "usb_vault_crypt", verify_blake3: true, delete_source_after_verify: false }` -> `202 Accepted { job_id, source_remote: "gdrive_ultra_crypt", target_remote, estimated_gb }` (zero-loss encrypted transfer & checksum proof before removing optional Google AI Ultra `20 TB` remote) | `RL_MUTATE_TOTP` |
| `POST` | `/api/v1/storage/portable/export` | `TOTP` | `{ destination: "usb_vault_crypt"\|"gdrive_ultra_crypt", drain_live?: bool, include_openbao_snapshot: true, reason }` -> `202 Accepted` (**View 12** canonical storage alias forwarding to `/api/v1/host/portable/export`) | `RL_MUTATE_TOTP` |
| `POST` | `/api/v1/storage/remotes/{remote_id}/migrate-off` | `TOTP` | `{ target_remote: "usb_vault_crypt", verify_blake3: true, delete_source_after_verify: false }` -> `202 Accepted` (**View 12** generic remote offboarding endpoint; zero-loss checksum proof) | `RL_MUTATE_TOTP` |
| `GET` | `/api/v1/storage/restore-drills` | `SESSION` | `?limit=20` -> `Paginated<RestoreDrillRecordDto>` (timestamped restore drill results, BLAKE3 parity status, restored rows/GB, duration ms; **View 12**) | `RL_READ_FAST` |

### 3.19 Data Analytics, Readiness Gates & Gap Management (`C23` / `crates/tf-analytics`, `m0022`)
*Backed by pure-Rust `crates/tf-analytics` (`#![forbid(unsafe_code)]`), migration `m0022_tf_data_analytics_and_journal_rollups.rs`, `C13` Lakehouse, `C01` Broker Gateway, `C10` Rules, and `C11` backfill jobs. Total storage footprint: `~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD, `ADR-C13-07`) + `< 120 MB/yr` permanent PostgreSQL analytics metadata.*

| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/analytics/coverage/summary` | `SESSION` | `?from=&to=&tier=` -> `CoverageSummaryDto` (multi-year daily/monthly coverage counts, provenance mix bps: `LIVE_REAL` / `HIST_REAL` / `ESTIMATED` / `MISSING`, per-symbol rollup; **View 13**) | `RL_READ_FAST` |
| `GET` | `/api/v1/analytics/coverage/symbol/{instrument_key}` | `SESSION` | `?from=&to=` -> `SymbolCoverageCalendarDto` (per-date calendar heatmap cells, real/estimated/missing ticks, session hours vs C10 calendar, open gaps count; **View 13** drill-down) | `RL_READ_FAST` |
| `GET` | `/api/v1/analytics/gaps` | `SESSION` | `?status=open\|backfilling\|resolved&severity=` -> `Paginated<DataGapDto>` (open/backfilling/resolved gaps with exact IST span, severity, broker/segment, active C11 `job_id`, plain reason; **View 13**) | `RL_READ_FAST` |
| `POST` | `/api/v1/analytics/gaps/{gap_id}/backfill` | `CSRF` | Requires `X-Idempotency-Key` -> `202 Accepted { gap_id, job_id, status: "BACKFILLING" }` (queues resumable `C11` Lane 2 backfill job; emits `tf.analytics.gap.detected` update; **Views 02 & 13**) | `RL_MUTATE_STD` |
| `GET` | `/api/v1/analytics/option-chain-health` | `SESSION` | `?underlying=&date=` -> `OptionChainHealthDto` (`ATM ± 10` strike completeness grid for CE & PE, L5 depth presence, IV sanity flags, missing strike list; **View 13**) | `RL_READ_FAST` |
| `GET` | `/api/v1/analytics/readiness` | `SESSION` | `PipelineReadinessResponseDto` (all 4 stages: `BACKTESTING`, `MODEL_TRAINING`, `PAPER_TRADING`, `LIVE_TRADING` with `READY`/`WARNING`/`BLOCKED` status, blockers, warnings, checked_at_ist; cached in Valkey `tf:readiness:{stage}`; **View 13**) | `RL_READ_FAST` |
| `POST` | `/api/v1/analytics/readiness/recompute` | `CSRF` | `{ stages?: ["BACKTESTING","MODEL_TRAINING","PAPER_TRADING","LIVE_TRADING"] }` -> `200 OK PipelineReadinessResponseDto` (recomputes gates, updates `tf:readiness:{stage}`, publishes `tf.analytics.readiness.updated`; **View 13**) | `RL_MUTATE_STD` |
| `GET` | `/api/v1/analytics/feed-quality` | `SESSION` | `?broker_id=&window=` -> `FeedQualityReportDto` (cross-broker check across `Dhan = 1` F&O, `Zerodha = 2` EQ, `Fyers = 3` MCX: tick lag p50/p95/p99, dropped seqs, stale windows, parity delta bps; **View 13**) | `RL_READ_FAST` |
| `GET` | `/api/v1/analytics/storage-health` | `SESSION` | `AnalyticsStorageHealthDto` (`~15 GB/yr` live / `~29 GB` 5-yr bootstrap / `<= 45 GB` cap on `256 GB` SSD, `< 120 MB/yr` PG metadata table breakdown, `< 25 MB` 5-yr rules, `0 GB` permanent Gold, disk headroom %; **Views 05 & 13**) | `RL_READ_FAST` |
| `POST` | `/api/v1/analytics/export-report` | `CSRF` | `{ format: "JSON"\|"CSV", from?, to?, include_gaps?: true, include_readiness?: true }` -> `200 OK / 202 Accepted` streaming readiness & coverage audit export with SHA-256 digest (**View 13**) | `RL_READ_HEAVY` |

#### Canonical `C23` Data Analytics & Readiness Rust DTOs (`services/api-gateway/src/dto/analytics.rs`, `#![forbid(unsafe_code)]`)
```rust
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReadinessStage { Backtesting, ModelTraining, PaperTrading, LiveTrading }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReadinessStatus { Ready, Warning, Blocked }

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProvenanceMixDto {
    pub live_real_bps: u32,           // Sum == 10_000 (100.00%)
    pub hist_real_bps: u32,
    pub estimated_bps: u32,
    pub missing_bps: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CoverageSummaryDto {
    pub from_date_ist: String,
    pub to_date_ist: String,
    pub tier: Option<u8>,             // 1=Tier-A (12 core), 2=Tier-B (30 secondary)
    pub tracked_symbols: u32,
    pub overall_coverage_bps: u32,
    pub provenance_mix: ProvenanceMixDto,
    pub open_gap_count: u32,
    pub critical_gap_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SymbolCoverageDayDto {
    pub date_ist: String,
    pub coverage_bps: u32,
    pub provenance_mix: ProvenanceMixDto,
    pub expected_bars: u32,
    pub actual_bars: u32,
    pub open_gaps: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SymbolCoverageCalendarDto {
    pub instrument_key: u64,
    pub display_symbol: String,
    pub broker_id: u8,                // 1=Dhan F&O, 2=Zerodha EQ, 3=Fyers MCX
    pub days: Vec<SymbolCoverageDayDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DataGapDto {
    pub gap_id: Uuid,
    pub instrument_key: u64,
    pub display_symbol: String,
    pub broker_id: u8,
    pub status: String,               // "OPEN" | "BACKFILLING" | "RESOLVED"
    pub severity: String,             // "LOW" | "MEDIUM" | "HIGH" | "CRITICAL"
    pub gap_start_ist: String,
    pub gap_end_ist: String,
    pub missing_minutes: u32,
    pub plain_reason: String,
    pub backfill_job_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BackfillGapResponseDto {
    pub gap_id: Uuid,
    pub job_id: Uuid,
    pub status: String,               // "BACKFILLING"
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StrikeCompletenessCellDto {
    pub atm_offset: i8,               // -10..=+10
    pub strike_price_1e4: i64,        // ARCH-02 integer price
    pub ce_coverage_bps: u32,
    pub pe_coverage_bps: u32,
    pub ce_l5_ok: bool,
    pub pe_l5_ok: bool,
    pub provenance: String,           // "LIVE_REAL" | "HIST_REAL" | "ESTIMATED" | "MISSING"
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OptionChainHealthDto {
    pub underlying: String,
    pub trade_date_ist: String,
    pub atm_strike_1e4: i64,
    pub completeness_bps: u32,
    pub grid: Vec<StrikeCompletenessCellDto>, // 21 rows: ATM -10 .. ATM +10
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StageReadinessGateDto {
    pub stage: ReadinessStage,
    pub status: ReadinessStatus,
    pub score_bps: u32,
    pub blocking_reasons: Vec<String>,
    pub warning_reasons: Vec<String>,
    pub checked_at_ist: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PipelineReadinessResponseDto {
    pub gates: Vec<StageReadinessGateDto>, // Exactly 4 stages
    pub cache_key_prefix: String,          // "tf:readiness:"
    pub recomputed_at_ist: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BrokerFeedQualityDto {
    pub broker_id: u8,                // 1=Dhan F&O, 2=Zerodha EQ, 3=Fyers MCX
    pub display_label: String,
    pub window: String,
    pub tick_lag_p50_ms: u32,
    pub tick_lag_p95_ms: u32,
    pub tick_lag_p99_ms: u32,
    pub dropped_seq_count: u64,
    pub stale_window_count: u32,
    pub cross_broker_price_delta_bps: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FeedQualityReportDto {
    pub window: String,
    pub brokers: Vec<BrokerFeedQualityDto>,
    pub cross_broker_check_passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AnalyticsStorageHealthDto {
    pub lakehouse_total_gb_yr: u32,        // ~15 GB/yr live / ~29 GB 5-yr / <= 45 GB cap (ADR-C13-07)
    pub silver_gb_yr_1e1: u32,             // 172 = 17.2 GB/yr
    pub gold_gb_yr_1e1: u32,               // 28 = 2.8 GB/yr
    pub pg_metadata_mb_yr: u32,            // < 100 MB/yr
    pub pg_metadata_budget_mb_yr: u32,     // 100
    pub free_disk_gb: u32,
    pub projected_local_years_1e1: u32,    // >= 50 = 5.0+ yrs on 256 GB SSD
    pub open_gap_partitions: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExportAnalyticsReportReq {
    pub format: String,               // "JSON" | "CSV"
    pub from_date_ist: Option<String>,
    pub to_date_ist: Option<String>,
    pub include_gaps: bool,
    pub include_readiness: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExportAnalyticsReportResp {
    pub report_id: Uuid,
    pub format: String,
    pub sha256_hex: String,
    pub download_url: String,
    pub generated_at_ist: String,
}
```

### 3.21 Segregated WS Lanes, Execution Hardening, Closed-Loop RL & Storage v2 Routes (`m0023`, `10` New OpenAPI 3.1 Endpoints)
*Backed by `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs`, `ADR-C01-05`, `ADR-C02-04`, `ADR-C02-05`, `ADR-C05-04`, `ADR-C13-06`, and `ADR-C17-04`.*

| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/brokers/ws-lanes` | `SESSION` | `?broker_id=1\|2\|3&lane_kind=` -> `WsLanesOverviewDto` (active 4-lane assignments across `EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`, FYERS `STANDARD\|PRIME` auto-detected tier, Dhan 20-depth top-5 toggle, RPS budgets) | `RL_READ_FAST` |
| `POST` | `/api/v1/brokers/ws-lanes/rebalance` | `TOTP` | `WsLaneRebalanceReq` -> `WsLaneRebalanceResp` (rebalances non-pinned `ARCHIVE_BULK` / `HIST_BACKFILL` shards without dropping `EXEC_HOT` or `QUORUM_PEER`; returns `409 ERR_PINNED_ACTIVE_RISK` if rebalance attempts to evict active position/hedge) | `RL_MUTATE_TOTP` |
| `GET` | `/api/v1/analytics/ws-lane-health` | `SESSION` | `?window=1h\|24h\|7d` -> `WsLaneHealthDto` (per-lane p50/p99 tick lag, shed counts, `HIST_BACKFILL` pause events, `RACE-23` monotonic watermark failover history & stale ticks dropped) | `RL_READ_FAST` |
| `GET` | `/api/v1/oms/execution-protection` | `SESSION` | `?mode=LIVE\|PAPER&broker_id=` -> `ExecutionProtectionDto` (live `Disaster SL-L` coverage %, `sl_resize_seq`, `MPP` collar bps, SEBI `OTR` ratio vs `28:1` warn / `35:1` hard brake, realized 5-fill slippage breaker, NTP skew ms vs `250`/`1,000 ms`) | `RL_READ_FAST` |
| `GET` | `/api/v1/oms/incidents` | `SESSION` | `?severity=P0\|P1\|P2&resolved=&cursor=&limit<=200` -> `Paginated<ExecutionIncidentDto>` (forensic rows from `oms_execution_incident_log` incl. `sanitized_drill_ref` generated by C20 Incident-to-Drill WAL Sanitizer) | `RL_READ_FAST` |
| `GET` | `/api/v1/rl/closed-loop/status` | `SESSION` | `RlClosedLoopStatusDto` (Loop 1 weekly Sim-to-Paper-to-Live calibrator drift, Loop 2 replay manifest weights `1.00`/`0.65`/`0.40` & `skipped_fraction_bps >= 500`, Loop 3 active incumbent policy, `20d` paper probation countdown, `crates/tf-strategy/src/features.rs` schema hash) | `RL_READ_FAST` |
| `GET` | `/api/v1/rl/ope-evaluations` | `SESSION` | `?algorithm=CQL\|IQL\|LINUCB\|THOMPSON&passed_only=&cursor=&limit<=200` -> `Paginated<RlOpeEvaluationDto>` (`dr_ope_estimate_bps`, `dr_ope_lcb95_bps`, 5-regime matrix deltas `>= -5.0%`, `ece_score <= 0.04`, `brier_score`, `paper_probation_days`) | `RL_READ_FAST` |
| `GET` | `/api/v1/rl/feedback-directives` | `SESSION` | `?target_component=STRATEGY_DISCOVERY\|ML_RUNTIME\|OMS_SIM_CAL&cursor=&limit<=100` -> `Paginated<RlFeedbackDirectiveDto>` (`JournalLearningBrief` payloads with strictly monotonic `global_n_before <= global_n_after`) | `RL_READ_FAST` |
| `POST` | `/api/v1/rl/rollback/{policy_id}` | `CSRF` *(zero-TOTP brake!)* | `RlPolicyRollbackReq` -> `RlPolicyRollbackResp` (instant atomic revert to last TOTP-signed incumbent policy without code deploy; logs `app-audit` + fires C12 `P1`; returns `404 ERR_NOT_FOUND` if unknown policy or `409 ERR_ROLLBACK_TARGET_REVOKED`) | `RL_MUTATE_STD` |
| `GET` | `/api/v1/storage/tiering-breakdown` | `SESSION` | `StorageTieringBreakdownDto` (exact `~15 GB/yr` live / `~29 GB` 5-yr bootstrap / `<= 45 GB` SSD cap breakdown: `0 GB` permanent Gold, `< 25 MB` 5-yr rules, `< 120 MB/yr` permanent PG, `DeltaTickDedup` skip %, `>90d` `ATM ± 6` outer-wing aged partitions, `>180d` `ZSTD(19)` cold bytes; `ADR-C13-07`) | `RL_READ_FAST` |

#### Canonical TypeScript DTOs for All 10 New Endpoints (`ui/src/api/m0023.d.ts`)
```typescript
export type WsLaneKind = "EXEC_HOT" | "QUORUM_PEER" | "ARCHIVE_BULK" | "HIST_BACKFILL";
export type FyersPlanTier = "DEFAULT" | "STANDARD" | "PRIME";

export interface WsLaneAssignmentDto {
  assignment_id: string;
  broker_id: 1 | 2 | 3; // 1=Dhan F&O, 2=Zerodha EQ, 3=Fyers MCX
  lane_kind: WsLaneKind;
  socket_shard_idx: number;
  plan_tier: FyersPlanTier;
  is_private_order_ws: boolean;
  is_dhan_20depth_ws: boolean;
  max_rps_budget: number;
  shed_priority: 0 | 1 | 2 | 3; // 0=never sheds, 3=sheds first
  assigned_epoch: number;
  active: boolean;
}
export interface WsLanesOverviewDto { as_of_ist: string; assignments: WsLaneAssignmentDto[]; }

export interface WsLaneRebalanceReq {
  broker_id: 1 | 2 | 3;
  archive_bulk_max_symbols: number;
  hist_backfill_rps_cap: number; // Zerodha<=2, Dhan<=3, Fyers<=4(Std)/7(Prime)
  reason: string;
}
export interface WsLaneRebalanceResp {
  rebalanced: boolean;
  new_assigned_epoch: number;
  moved_symbols: number;
  skipped_pinned_symbols: number;
}

export interface WsLaneFailoverEventDto {
  failover_id: string;
  instrument_key: string;
  from_broker_id: 1 | 2 | 3;
  to_broker_id: 1 | 2 | 3;
  monotonic_lane_epoch: number;
  watermark_exchange_ns: string;
  switchover_latency_us: number;
  stale_ticks_dropped: number;
  trigger_reason: "SOCKET_STALL_500MS" | "TCP_RST" | "OUTLIER_DEMOTION" | "FAILBACK_RECOVERED" | "MANUAL_OVERRIDE";
  ts_ist: string;
}
export interface WsLaneHealthDto {
  window: string;
  lane_lag_p99_us: Record<WsLaneKind, number>;
  archive_bulk_shed_events: number;
  hist_backfill_pauses: number;
  recent_failovers: WsLaneFailoverEventDto[];
}

export interface DisasterSlLinkDto {
  link_id: string;
  instrument_key: string;
  position_net_qty: number;
  sl_qty: number;
  trigger_px_1e4: number;
  limit_px_1e4: number;
  sl_resize_seq: number;
  state: "ATTACH_PENDING" | "ACTIVE" | "MODIFY_PENDING" | "CANCEL_PENDING_BEFORE_EXIT" | "FILLED_RACE" | "CONFIRMED_DEAD";
}
export interface OtrSlippageGuardDto {
  broker_id: 1 | 2 | 3 | 255;
  underlying: string;
  effective_otr: number;
  raw_otr: number;
  otr_warning: boolean;         // >= 28:1
  otr_brake_tripped: boolean;   // >= 35:1 hard brake
  baseline_slip_bps: number;
  rolling_5_slip_bps: number;
  consecutive_rejects: number;
  slip_circuit_tripped: boolean;
}
export interface ExecutionProtectionDto {
  mode: "LIVE" | "PAPER";
  disaster_sl_coverage_bps: number; // 10_000 = 100.00%
  ntp_clock_skew_ms: number;        // >250 warn, >1000 block
  ntp_state: "OK" | "WARN" | "HARD_BLOCK";
  links: DisasterSlLinkDto[];
  guards: OtrSlippageGuardDto[];
}

export interface ExecutionIncidentDto {
  incident_id: string;
  trading_date: string;
  severity: "P0" | "P1" | "P2";
  incident_kind: "SLIPPAGE_CIRCUIT" | "CONSECUTIVE_REJECTS" | "OTR_BRAKE" | "ORPHAN_HEDGE_UNWIND" | "DISASTER_SL_RACE" | "CLOCK_SKEW_BLOCK" | "ISP_BLACKOUT_RECOVERY" | "EMPTY_BOOK_BLOCK";
  broker_id: 1 | 2 | 3 | 255 | null;
  strategy_id: number | null;
  wal_segment_ref: string | null;
  sanitized_drill_ref: string | null;
  details: Record<string, unknown>;
  resolved_at_ist: string | null;
}

export interface RlClosedLoopStatusDto {
  feature_pipeline_path: "crates/tf-strategy/src/features.rs";
  feature_schema_hash: string;
  loop1_last_cal_ist: string;
  loop1_max_weekly_drift_pct: number;
  loop2_manifest_id: string;
  loop2_weights: { live: 1.0; paper: 0.65; counterfactual: 0.4 };
  loop2_skipped_fraction_bps: number; // >= 500
  loop3_incumbent_policy_id: string;
  loop3_candidate_probation_days: number; // 0..20
}
export interface RlOpeEvaluationDto {
  eval_id: string;
  manifest_id: string;
  algorithm: "CQL" | "IQL" | "LINUCB" | "THOMPSON";
  candidate_model_hash: string;
  incumbent_model_hash: string;
  dr_ope_estimate_bps: number;
  dr_ope_lcb95_bps: number;
  incumbent_ope_bps: number;
  regime_deltas_pct: Record<"TRENDING_UP" | "TRENDING_DOWN" | "RANGE" | "HIGH_VOL_SHOCK" | "EXPIRY", number>;
  min_regime_delta_pct: number; // >= -5.0
  ece_score: number;            // <= 0.04
  brier_score: number;
  passed_all_gates: boolean;
  paper_probation_days: number;
}
export interface RlFeedbackDirectiveDto {
  directive_id: string;
  trading_week_end: string;
  target_component: "STRATEGY_DISCOVERY" | "ML_RUNTIME" | "OMS_SIM_CAL";
  global_n_before: number;
  global_n_after: number; // Strictly >= global_n_before
  brief: Record<string, unknown>;
  applied_at_ist: string | null;
}
export interface RlPolicyRollbackReq { reason: string; target_policy_id?: string; }
export interface RlPolicyRollbackResp {
  rolled_back: boolean;
  previous_policy_id: string;
  restored_policy_id: string;
  effective_at_ist: string;
}

export interface StorageTieringBreakdownDto {
  policy_id: "ADR-C13-06";
  total_gb_yr_1e2: number;          // ~1500 (= 15.00 GB/yr live, ~29 GB 5-yr, <= 45 GB cap, ADR-C13-07)
  silver_gb_yr_1e2: number;         // ~1180 (= 11.80 GB/yr)
  gold_gb_yr_1e2: number;           // ~200  (= 2.00 GB/yr)
  permanent_pg_mb_yr: number;       // < 120
  delta_tick_dedup_skip_bps: number;// ~2600..3200 bps
  aged_90d_outer_wing_partitions: number;
  cold_180d_zstd19_partitions: number;
  runway_256gb_years_1e1: number;   // >= 80 (= 8.0+ yrs)
  runway_512gb_years_1e1: number;   // >= 160 (= 16.0+ yrs)
}
```

### 3.22 Historical Rules, Pre-Market Risk, Top-20 Conviction & Paper Permutation Routes (`m0024`, `RFC-UI-03`, `102` Screens)
*Backed by `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs` (`8` new tables), [C10 Historical Rules 2021–2026 Sub-Spec](../subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md), [C03/C16 Pre-Market Risk & Top-20 Allocator Sub-Spec](../subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md), and `ADR-UI-06`.*

| Method | Exact Path | Auth / TOTP Tier | Key Request / Query & Response DTO | Rate Class |
|---|---|---|---|---|
| `GET` | `/api/v1/rules/history` | `SESSION` | `?exchange=&domain=&from=2021-01-01&to=&cursor=&limit<=200` -> `Paginated<HistoricalRuleChangeEventDto>` (bi-temporal `2021–2026` rule revisions, Budget 2026 STT `0.05%/0.15%`, circular ref, `raw_pdf_blake3_hex`) | `RL_READ_FAST` |
| `GET` | `/api/v1/rules/updater-runs` | `SESSION` | `?watcher_source=NSE_CIRCULAR_RSS\|BSE_NOTICE_BOARD\|MCX_CIRCULAR_FEED\|SEBI_MARGIN_WATCHER&limit<=100` -> `Paginated<RuleUpdaterRunDto>` (`07:30 IST` + hourly runs, new drafts created, status) | `RL_READ_FAST` |
| `GET` | `/api/v1/rules/contiguous-windows` | `SESSION` | `?date=&exchange=&segment=EQ_MIS\|FNO_MIS\|COM_MIS` -> `Vec<ContiguousTradingWindowDto>` (open, last new entry, **CAS lockout start**, auto-flat trigger `15:05`/`15:00`/`22:55 IST`, US-DST flag) | `RL_READ_FAST` |
| `GET` | `/api/v1/risk/premarket-plan` | `SESSION` | `?date=&broker_id=1\|2\|3` -> `Vec<PremarketBrokerRiskPlanDto>` (`08:45 IST` per-broker live funds fetch, `funds_fetch_status`, `daily_loss_budget_paise`, `opening_entries_allowed`, fail-closed `block_reason`) | `RL_READ_FAST` |
| `GET` | `/api/v1/risk/short-margins` | `SESSION` | `?date=&broker_id=&verdict=&cursor=&limit<=200` -> `Paginated<ShortMarginAuditLogDto>` (MIS short margin checks, SPAN + exposure, 50:50 ratio verdict, `headroom_after_paise`) | `RL_READ_FAST` |
| `GET` | `/api/v1/risk/rate-limits` | `SESSION` | `?broker_id=1\|2\|3&window=1h\|24h` -> `RateLimitsResponseDto` (unified simulation profiles, token bucket remaining, `http_429_count_1m`, `fyers_strike_count` `0..3`, `backpressure_state`) | `RL_READ_FAST` |
| `GET` | `/api/v1/conviction/top20` | `SESSION` | `?date=&broker_id=1\|2\|3&cycle_seq=` -> `Top20ConvictionQueueDto` (strictly decreasing-conviction `rank_position 1..20`, `conviction_score_bps`, required vs allocated margin, skip reason) | `RL_READ_FAST` |
| `GET` | `/api/v1/journal/periods/{period}` | `SESSION` | `period=daily\|weekly\|monthly\|yearly&calendar=fy\|cal&from=&to=` -> `JournalRollupsResponseDto` (backs Paper screens `07.5–07.8`) | `RL_READ_FAST` |
| `GET` | `/api/v1/journal/group-by/{axis}` | `SESSION` | `axis=broker\|strategy\|symbol\|segment\|regime\|dow\|hour\|side\|playbook\|mistake&from=&to=` -> `JournalRollupsResponseDto` (backs Paper screens `07.9–07.10`) | `RL_READ_FAST` |
| `GET` | `/api/v1/journal/trades/{id}/counterfactuals` | `SESSION` | `TradeTimingCounterfactualDto` (shifted entry/exit curves, stop-out flags, itemized fees & slippage waterfall; backs Paper screen `07.11`) | `RL_READ_HEAVY` |
| `GET` | `/api/v1/journal/model-vs-strategy` | `SESSION` | `?window=&regime=` -> `ModelVsStrategyMatrixDto` (side-by-side Model A/B vs pure rule strategy stats; backs Paper screen `07.12`) | `RL_READ_FAST` |
| `GET` | `/api/v1/journal/rl-learnings` | `SESSION` | `?entity_type=model\|strategy&entity_id=` -> `RlEvolutionTimelineDto` (`v1..v4` accuracy/PF/win-rate/slippage evolution; backs Paper screen `07.13`) | `RL_READ_FAST` |
| `GET` | `/api/v1/screener/excluded` | `SESSION` | `?reason=CAS\|MARGIN\|LIQUIDITY\|BAN\|OPERATOR&cursor=&limit<=200` -> `Paginated<ExcludedSymbolDto>` (backs Paper screen `11.5`) | `RL_READ_FAST` |
| `GET` | `/api/v1/screener/fno-history` | `SESSION` | `?underlying=&from=2021-01-01&to=` -> `Vec<FnoEligibilityHistoryDto>` (2021–2026 F&O entry/exit, lot size & freeze qty timeline; backs Paper screen `11.6`) | `RL_READ_FAST` |
| `GET` | `/api/v1/analytics/coverage-5yr` | `SESSION` | `?from=2021-01-01&to=` -> `Coverage5YrBootstrapDto` (`~15 GB/yr` live + `~14 GB` cold 4-yr = `~29 GB` vs `<= 45 GB` ceiling, on-the-fly Black-76 L5 synthesis status; backs Paper screen `13.5`) | `RL_READ_FAST` |
| `GET` | `/api/v1/analytics/ws-lanes` | `SESSION` | `?window=1h\|24h\|7d` -> `WsLaneHealthDto` (alias/canonical route for Paper screen `13.6` segregated 4-lane WS health & failover timeline) | `RL_READ_FAST` |

#### Zero-Manual-Trade OpenAPI Contract Test (`ARCH-14`, `ADR-UI-06`, `PRE-UI-08`)
TrueFill enforces a **blocking CI contract test** over the emitted `openapi.json` (`services/api-gateway --dump-openapi`):
- **Explicitly FORBIDDEN Routes (Build Fails Immediately if Present):**
  - `POST /api/v1/orders/manual`
  - `POST /api/v1/orders/custom`
  - `POST /api/v1/orders/place`
  - `POST /api/v1/orders` (or any ad-hoc manual order-creation endpoint accepting user-supplied strike, side, quantity, or limit price for new `Opening` / `ScaleIn` entries).
- **Permitted Mutating Surfaces ONLY:**
  1. **Governance controls:** Promote, approve, reject, pause, wind down, or retire auto-generated strategy dossiers, simulator calibrations, and regulatory rule drafts (`/api/v1/governance/*`, `/api/v1/oms/{mode}/approvals/{order_id}/decide`, `/api/v1/rules/overrides`).
  2. **Close-only flatten & emergency stop controls:** Cancel working order, close-only single-position flatten, and `/oob-kill/trip` (`EMERGENCY STOP`).
- **Automated Verification Snippet (`crates/arch-tests` / `make contracts`):**
```rust
#[test]
fn openapi_forbids_manual_custom_order_creation_routes() {
    let spec: serde_json::Value = dump_truefill_openapi_json();
    let paths = spec["paths"].as_object().expect("OpenAPI paths object");
    for forbidden in [
        "/api/v1/orders/manual",
        "/api/v1/orders/custom",
        "/api/v1/orders/place",
    ] {
        assert!(!paths.contains_key(forbidden), "ARCH-14 violation: forbidden manual order route {forbidden}");
    }
    if let Some(orders) = paths.get("/api/v1/orders") {
        assert!(orders.get("post").is_none(), "ARCH-14 violation: POST /api/v1/orders forbidden");
    }
}
```

### 3.23 Complete UI-View ↔ Backend Route Coverage Matrix (`102` Paper Screens / `16` Pages / `100%` Backed)
Every single one of the `102` Paper screens across all `16` pages (`64` baseline + `38` deep permutation screens `01.5..15.8`, `13` UI views + safety/modal/shared surfaces, `93` semantic tokens, `20` shared components) maps to live REST/WS/OOB endpoints with zero unbacked controls or mock placeholders:

| UI View / Paper Page Group | Screen Count | Primary Backing Route Families (`100%` Covered) |
|---|---|---|
| **01 Home / Live Money Overview** | `7` (`01.1–01.7`) | `/api/v1/system/{status,header-snapshot}`, `/api/v1/portfolio/{pnl,positions}`, `/api/v1/brokers/{health,balance-history,ws-lanes}`, `/api/v1/oms/execution-protection`, `/api/v1/conviction/top20`, `/api/v1/risk/premarket-plan`, `/api/v1/rules/contiguous-windows` |
| **02 L5 Option Chain (Read-Only Inspector)** | `6` (`02.1–02.6`) | `/api/v1/instruments/chain{,/payoff-preview}`, `/api/v1/rms/what-if/margin`, `/api/v1/risk/short-margins`, `/api/v1/rules/history` |
| **03 Action Center / Approvals (Governance Only)** | `6` (`03.1–03.6`) | `/api/v1/oms/{mode}/{approvals,orders}`, `/api/v1/action-center/{req_id}/{approve,reject}`, `/api/v1/oms/incidents`, `/api/v1/rules/updater-runs` |
| **04 RMS, Margins, Policy & Rules** | `6` (`04.1–04.6`) | `/api/v1/rms/accounts/{id}/{margin,stress}`, `/api/v1/policies/{active,dry-run,activate,runtime-state}`, `/api/v1/rules/{as-of,session,upcoming,history,updater-runs,contiguous-windows,overrides}`, `/api/v1/risk/{premarket-plan,short-margins}` |
| **05 Jobs, Pipelines & Storage** | `6` (`05.1–05.6`) | `/api/v1/jobs{,/{id}/logs,/dags/{id},/dlq/{id}/replay}`, `/api/v1/risk/rate-limits`, `/api/v1/rules/updater-runs`, `/api/v1/storage/tiering-breakdown`, `/api/v1/analytics/{storage-health,coverage-5yr}` |
| **06 Strategy Lab & C14 Registry** | `6` (`06.1–06.6`) | `/api/v1/discovery/campaigns`, `/api/v1/strategies/{id}/{ir,gauntlet}`, `/api/v1/registry/{coverage,counters,trials/{id},invalidate,memo/stats}`, `/api/v1/rules/history` |
| **07 Complete Trade Journal & RL** | `13` (`07.1–07.13`) | `/api/v1/ledger/decisions{,/{id}/replay,/{id}/similar}`, `/api/v1/journal/{rollups,calendar,rl-evolution,comparisons/*,periods/{period},group-by/{axis},trades/{id}/counterfactuals,model-vs-strategy,rl-learnings}`, `/api/v1/rl/*` |
| **08 ML, Regime & AutoFactory** | `6` (`08.1–08.6`) | `/api/v1/ml/{models,drift}/*`, `/api/v1/regime/{current,affinity-matrix,allocations}`, `/api/v1/autofactory/*`, `/api/v1/conviction/top20`, `/api/v1/rl/*` |
| **09 Lifecycle Matrix & Governance** | `6` (`09.1–09.6`) | `/api/v1/governance/{matrix,dossiers,deployments/transition,migrations}`, `/api/v1/rules/contiguous-windows`, `/api/v1/risk/premarket-plan`, `/api/v1/chaos/scorecards` |
| **10 Indian ITR Tax Desk (C21)** | `6` (`10.1–10.6`) | `/api/v1/tax/fy/{fy}/{summary,import-csv,reconcile-diff,tlh-radar,expenses,lock,export-pack}`, `/api/v1/rules/history` |
| **11 Autonomous Screener (C22)** | `6` (`11.1–11.6`) | `/api/v1/screener/{universe,scores,run,pin,exclude,tier-budgets,excluded,fno-history}`, `/api/v1/brokers/ws-lanes{,/rebalance}` |
| **12 Host Runtime & Portable Vault** | `6` (`12.1–12.6`) + live Paper `14.10` | `/api/v1/host/*`, `/api/v1/system/ai-engine{,/probe}`, `/api/v1/storage/*`, `/api/v1/analytics/coverage-5yr`, `/api/v1/chaos/scorecards` |
| **13 Data Analytics & Readiness (C23)** | `6` (`13.1–13.6`) | `/api/v1/analytics/{coverage/*,coverage-5yr,gaps,option-chain-health,readiness,feed-quality,storage-health,export-report,ws-lanes,ws-lane-health}` |
| **14 Safety Modals & Error States** | `4` (`14.1–14.4`) | `/oob-kill/trip`, `/api/v1/kill/rearm/{preflight,confirm}`, `/api/v1/risk/{premarket-plan,rate-limits}`, `/api/v1/oms/incidents`, `/api/v1/rl/rollback/{policy_id}` |
| **15 Mobile App & Tablet Layouts** | `8` (`15.1–15.8`) | `/ws/v1/stream`, `/api/v1/conviction/top20`, `/api/v1/risk/premarket-plan`, `/api/v1/journal/periods/{period}`, `/api/v1/oms/{mode}/approvals` (governance only) |
| **00 Design System & Components** | `4` (`00.1–00.4`) | Shared tokens, empty/loading/error patterns, `Zero Manual Custom Trade` badge spec |
| **Total Coverage** | **`102 / 102` (`100%`)** | **Zero unbacked screens, zero manual custom trade routes (`ARCH-14`), zero float-money DTO fields.** |

### 3.23 NATS Subjects & Valkey Keys Added for `C08` Complete Journal, `C23` Data Analytics & `m0023` Lanes/RL
| Plane | Exact Subject / Key | Producer -> Consumer | Payload & TTL / Retention Contract |
|---|---|---|---|
| **NATS JetStream** | `tf.analytics.readiness.updated` | `tf-analytics` (`C23`) -> `api-gateway` -> `WS /ws/v1/stream` | `PipelineReadinessResponseDto` event whenever any of the 4 stage gates changes (`READY`/`WARNING`/`BLOCKED`). |
| **NATS JetStream** | `tf.analytics.gap.detected` | `tf-analytics` (`C23`) / `C13` -> `C12`, `C11`, `api-gateway` | `DataGapDto` event on newly detected gap, backfill start, or resolution. |
| **NATS JetStream** | `tf.journal.rollups.updated` | `event-worker` (`C08`) -> `api-gateway` -> `WS /ws/v1/stream` | Invalidates/refreshes View 07 rollup & calendar views after trade close or `PATCH /api/v1/journal/trades/{decision_id}/tags`. |
| **NATS JetStream** | `tf.brokers.ws_lane.failover` | `market-ingestor` (`C01`) -> `C09`, `C12`, `api-gateway` | `WsLaneFailoverEventDto` on every `EXEC_HOT` ↔ `QUORUM_PEER` promotion (`RACE-23`). |
| **NATS JetStream** | `tf.oms.incident.recorded` | `trading-engine` (`C02`) -> `C12`, `C20` Sanitizer, `api-gateway` | `ExecutionIncidentDto` on slippage trip, `OTR >= 35:1`, orphan hedge unwind, or `Disaster SL-L` race. |
| **NATS JetStream** | `tf.rl.policy.changed` | `ml-service` (`C05`) / `api-gateway` -> `C09`, `C18`, `C12` | Instant policy promotion/rollback broadcast (`POST /api/v1/rl/rollback/{policy_id}`). |
| **Valkey Key** | `tf:readiness:{stage}` | `tf-analytics` (`C23`) -> `api-gateway` (`GET /api/v1/analytics/readiness`) | JSON `StageReadinessGateDto` for `stage` in `{BACKTESTING, MODEL_TRAINING, PAPER_TRADING, LIVE_TRADING}`, `TTL = 300 s`, atomically refreshed on `POST /api/v1/analytics/readiness/recompute`. |

---

## 4. Real-Time WebSocket, Out-of-Band Kill & Inbound Webhook Protocols

### 4.1 Conflated WebSocket & Zero-Delay OOB Kill Sequence
```mermaid
sequenceDiagram
  autonumber
  participant UI as React 19 PWA (Sticky Header)
  participant GW as api-gateway (Axum 0.8)
  participant NT as NATS 2.15 Core
  participant WD as tf-watchdog (127.0.0.1:9199)
  participant ENG as trading-engine (C09 SHM)

  UI->>GW: GET /ws/v1/stream (HttpOnly Session Cookie)
  UI->>GW: {"type":"Subscribe","topics":["l5:NIFTY","oms:live"],"conflation_ms":150}
  GW->>UI: {"type":"Snapshot","topic":"l5:NIFTY","seq":1,"payload":{...}}
  loop Every 150 ms Conflation Bucket (200k ticks/s -> 6.6 fps/symbol)
    NT-->>GW: Raw TickL5 burst
    GW->>UI: {"type":"Delta","topic":"l5:NIFTY","seq":2,"dropped_in_bucket":412,"payload":{...}}
  end
  Note over UI,WD: Emergency Panic Kill (Bypasses Rate Limit & Conflation!)
  UI->>GW: POST /oob-kill/trip {"scope":"GLOBAL","mode":"FLATTEN_ALL","reason":"..."}
  GW->>WD: POST http://127.0.0.1:9199/oob-kill/trip (Bearer emergency_token)
  WD->>ENG: Flip AtomicU64 bit in /tf_kill_watchdog_v1 (384 B SHM CL0, < 10 ns C09 halt)
  WD->>NT: Publish tf.kill.latch (Core NATS 0 ms Conflation Bypass)
  NT-->>GW: tf.kill.latch
  GW->>UI: Instant WsServerFrame {"type":"Delta","topic":"safety:kill","dropped_in_bucket":0}
```

### 4.2 Operator Cockpit WS (`/ws/v1/stream`) vs External Market Data WS (`/ws/v1/market-data`)
1. **Operator Cockpit Stream (`GET /ws/v1/stream`):**
   - **Typed Wire Contract (generated into `ui/src/api/schema.d.ts` via `make contracts`):**
```typescript
export type WsClientFrame =
  | { type: "Subscribe"; topics: string[]; conflation_ms?: number } // clamped [50..1000], default 150
  | { type: "Unsubscribe"; topics: string[] }
  | { type: "Ping"; client_ts_ms: number };

export type WsServerFrame =
  | { type: "Snapshot"; topic: string; seq: number; server_ts_ms: number; payload: unknown }
  | { type: "Delta"; topic: string; seq: number; dropped_in_bucket: number; server_ts_ms: number; payload: unknown }
  | { type: "Heartbeat"; server_ts_ms: number; active_topics: number } // emitted every 1_000 ms
  | { type: "StaleWarning"; topic: string; last_real_tick_age_ms: number; reason: string } // UI banner >= 3_000 ms
  | { type: "Error"; code: "WS_ERR_TOPIC_LIMIT" | "WS_ERR_UNAUTHORIZED" | "WS_ERR_BAD_TOPIC"; message: string };
```
   - **Zero-Conflation Priority Bypass:** `tf.kill.latch`, `tf.alerts.ack`, and `tf.alerts.emit.p0` flush immediately (`0 ms` delay, `dropped_in_bucket: 0`) ahead of conflated `150 ms` market-data buckets. Client tabs stay capped at `500` active topics (`>= 60 fps` verified under burst load).
2. **External Reference-Counted WS Proxy (`WSS /ws/v1/market-data`, [C01](../components/C01_broker_gateway_market_data.md)):**
   - **Control Frames (JSON text):** `{"op":"auth","token":"<app-auth-jwt>"}`, `{"op":"subscribe","instruments":["NSE:NIFTY:FNO:20261231:245000000:CE"],"mode":"l5|l5_json|ltp","conflate_ms":100}`, `{"op":"unsubscribe","instruments":[...]}`.
   - **Data Frames:** `mode = "l5"` emits raw 256-byte binary `TickL5` frames (`#[repr(C, align(128))]`, zero JSON overhead for Python/Rust notebooks); `mode = "l5_json"` or `"ltp"` emits UTF-8 JSON with integer `Price(i64)` (`_1e4`) prices.
   - **Bounds & Ref-Counting:** Max `500` symbols/client (`TF_BROKER_WS_PROXY_MAX_SYMS_PER_CLIENT`); bounded `1_024`-frame drop-oldest queue; upstream broker subscribe triggers on `0 -> 1` via `tf.broker.sub.add` and unsubscribes after `30 s` grace (`TF_BROKER_WS_PROXY_UNSUB_GRACE_SEC`) at `ref_count == 0`.

### 4.3 Out-of-Band Kill Protocol (`127.0.0.1:9199/oob-kill/*` & `/oob-kill/trip`)
- **Direct Watchdog Endpoint (`bins/tf-watchdog` standalone OS binary bound strictly to loopback `127.0.0.1:9199`):**
  - `POST http://127.0.0.1:9199/oob-kill/trip` — Auth: `Authorization: Bearer <secret/truefill/kill_switch/emergency_token>` (**NO TOTP**). Latency target `< 15 ms` p99. Atomically flips the `AtomicU64` latch in Cache Line 0 (`128 B` kill bitmap) of the `384 B` (`3 × 128 B` cache lines, `#[repr(C, align(128))]`) `WatchdogShmRegion` at `/tf_kill_watchdog_v1` (see [C18/C19 Sub-Spec](../subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)), persists `kill_switch_state` + Valkey `tf:kill:*`, and kicks off C19's 7-phase short-first hedge-safe unwind:
```json
// Request: POST /oob-kill/trip (or POST http://127.0.0.1:9199/oob-kill/trip)
{ "scope": "GLOBAL", "target": "all", "mode": "FLATTEN_ALL", "reason": "Manual panic stop on broker feed divergence" }

// Response: 200 OK
{ "tripped": true, "scope_key": "global:all", "mode": 3, "latch_epoch": 48, "shm_flipped_ns": 1798350612004120000, "cancel_dispatched": 4 }
```
  - `GET http://127.0.0.1:9199/oob-kill/status` — Auth: Bearer `emergency_token`. Returns raw SHM `AtomicU64` bitmap, `heartbeat_seq`, `last_heartbeat_age_ms`, `open_working_orders`, and `watchdog_action_state`.
- **Mandatory 2-Step Re-Arm Protocol (Preventing Accidental Unlock):**
  - *Step 1 (`POST /api/v1/kill/rearm/preflight`):* Executes live C01/C02 broker order/position reconciliation and Valkey/PG quorum verification, returning `{ "rearm_challenge_id": "...", "recon_snapshot_hash": "<64-hex>", "open_diffs": 0, "expires_at_ns": ... }` (valid `120 s`; blocked if `open_diffs > 0`).
  - *Step 2 (`POST /api/v1/kill/rearm/confirm` with `X-TOTP-Code` + `X-Idempotency-Key`):* Accepts `{ "rearm_challenge_id": "...", "reason": "Verified flat on Dhan and Zerodha after feed restore" }` (`>= 12` chars), clears SHM + Valkey + Postgres latch atomically, and returns `{ "armed": true, "latch_epoch": 49 }`.
- **Gateway Isolated Proxy (`services/api-gateway/src/routes/oob_kill.rs`):**
  - `POST /oob-kill/trip` and `OPTIONS /oob-kill/health` execute on a dedicated Tokio worker pool exempt from `app_resilience::RateLimiter` (and any `tower_governor 0.8.0` middleware) and slow DB pools, forwarding directly to `127.0.0.1:9199/oob-kill/trip` (`< 20 ms` p99) for both the UI Sticky Header (including its raw-HTML `SafetyHeaderErrorBoundary` fallback) and C12 Telegram `/kill`.

### 4.4 Inbound Webhook Protocols (`/webhooks/v1/*`)
1. **External Signal Ingress (`POST /webhooks/v1/signals/{source_id}`; C02 compatible route alias `POST /api/v1/webhooks/oms/{source_id}`):**
   - **Mandatory Security Headers:**
     - `X-TrueFill-Timestamp`: UTC Unix seconds; rejected with `401 ERR_BAD_WEBHOOK_SIGNATURE` if `|now_utc - ts| > 30`.
     - `X-TrueFill-Signature`: `sha256=<64-hex>` computed via constant-time HMAC-SHA256 over `"{timestamp}.{raw_body}"` using OpenBao secret `secret/truefill/oms/webhooks/{source_id}`.
     - `X-TrueFill-Delivery-Id`: `UUIDv4` deduplicated in `truefill-redis-safety` (`tf:oms:webhook:seen:{source_id}:{delivery_id}`, `TTL = 600 s`); duplicates return `409 ERR_DUPLICATE_DELIVERY`.
   - **Strict JSON Payload (`additionalProperties: false`):**
```json
{
  "schema_version": 1, "strategy_id": 42, "broker_account_id": 1, "mode": "LIVE",
  "action": "SMART_ORDER", "instrument_id": "NFO:NIFTY:FO:20261231:245000000:CE",
  "target_net_qty": -150, "order_type": "LIMIT", "limit_price_1e4": 1425000,
  "product": "NRML", "validity": "DAY", "signal_ts_ns": 1798350600000000000, "tag": "tv_ic_entry"
}
```
   - **Zero Risk Bypass:** Every accepted webhook (`202 Accepted { "order_id": "...", "state": "PENDING_APPROVAL|SUBMITTED" }`) enters C09 via `tf.oms.webhook.in` and still traverses **C19 Kill Latch -> C16 Constraints -> C03 RMS/SPAN -> C18 Ed25519 Promotion Certificate -> C02 Semi-Auto Action Center / Execution**.
2. **Telegram Two-Way Webhook (`POST /webhooks/v1/telegram`; C12 compatible route alias `POST /api/v1/webhooks/telegram`):**
   - Verified by constant-time equality on `X-Telegram-Bot-Api-Secret-Token` (OpenBao `secret/truefill/alert/channels/telegram`) and strict numeric operator `chat_id` allowlist:

| Telegram Command | Auth Requirement | Downstream Gateway Target | Exact Security & Latency Behavior |
|---|---|---|---|
| `/status`, `/pnl`, `/positions`, `/regime` | Numeric `chat_id` allowlist only | `GET /api/v1/system/status`, `/portfolio/pnl`, `/portfolio/positions`, `/regime/current` | Read-only concise mobile card (`<= 15` position rows + deep-link); `< 250 ms`. |
| `/approve <req_id> <totp>` | Allowlist + single-use `300 s` HMAC nonce + `6-digit` TOTP | `POST /api/v1/action-center/{req_id}/approve` | Consumes `tf:notify:nonce:{id}` atomically; rejects expired or replayed nonces. |
| `/reject <req_id> <reason>` | Allowlist + single-use `300 s` HMAC nonce | `POST /api/v1/action-center/{req_id}/reject` | Cancels pending Semi-Auto order and logs reason in `app-audit`. |
| `/kill <scope> <mode>` | Allowlist only (**Zero TOTP!**) | `POST /oob-kill/trip` -> `127.0.0.1:9199/oob-kill/trip` | Dedicated isolated handler; bypasses all rate limits and DB queues (`< 50 ms`). |

---

## 5. Complete `tf-cli` Solo Operator CLI Specification (`bins/tf-cli`)

`tf-cli` (built from `bins/tf-cli` and installed alongside the `truefill` symlink on the macOS host) gives the solo operator full terminal control even when the browser or `api-gateway` is offline. All commands default to human-readable tables and support `--json` for scripting and `--quiet` for cron checks.

| Subcommand | Exact Flags & Arguments | Transport & Auth Path | Exact Behavior & Exit Codes (`0`=OK, `2`=Input, `3`=Gate/Parity Fail, `4`=Quorum/Infra Error) |
|---|---|---|---|
| **`tf-cli kill`** | `trip --scope <global\|broker\|segment\|strategy> --mode <halt\|cancel\|flatten> [--target <id>] --reason "<msg>"` \| `status` \| `rearm --scope <scope> --totp <6-digits> --reason "<>=12 chars>"` | **Triple-Path Trip:** Direct POSIX SHM `/tf_kill_watchdog_v1` (`384 B` = `3 × 128 B` cache lines, `#[repr(C, align(128))]`, Cache Line 0 = `128 B` kill bitmap `WatchdogShmRegion`) write + `POST http://127.0.0.1:9199/oob-kill/trip` (`bins/tf-watchdog`) + Valkey/PG persist (zero gateway dependency!). `rearm` runs 2-step `/api/v1/kill/rearm/{preflight,confirm}`. | Flips C19 latch in `< 5 ms` even while `api-gateway` and NATS are dead; prints `latch_epoch`, open working order count, and 7-phase flatten progress. Exit `0` when latch confirmed; `4` if SHM/watchdog unreachable. |
| **`tf-cli status`** | `[--mode live\|paper] [--watch <secs>] [--json]` | `GET /api/v1/system/status` + fallback direct `GET 127.0.0.1:9199/oob-kill/status` if gateway down | Displays C19 Kill Latch state, 3-broker (`Dhan F&O`, `Zerodha EQ`, `Fyers MCX`) auth, feed health, `LiveBrokerAccountState` age, single-symbol locks, active C06 regime, open positions, C03 SPAN/50:50 ratio, C11 Lane 1–3 workers, and C13 NVMe free %. |
| **`tf-cli replay`** | `--wal <path\|segment_id> [--mode verify\|counterfactual] [--override-model <blake3>] [--expected-hash <blake3>]` | Embedded `crates/tf-kernel` pure local binary execution (zero live broker credentials!) | Replays `TFWL` binary WAL segment deterministically through `C09::step()`, asserts `0 paise` PnL delta and bit-exact BLAKE3 `state_hash`. Exit `0` parity match; `3` on divergence. |
| **`tf-cli replay bisect`** | `--wal <path> --baseline-bin <path> --candidate-bin <path> [--checkpoint-step 10000]` | Local pure deterministic `tf-kernel` binary runner (`RFC-C09-02`) | Binary-searches rolling and every-`10_000`-event BLAKE3 `state_hash` checkpoints to pinpoint the exact `seq_id` and `KernelEvent` where a code refactor diverged. Prints minimal diff bundle path. |
| **`tf-cli chaos`** | `run [--drill 1..20\|all] [--seed <u64>] [--output-dir <path>]` | Dispatches standalone `bins/tf-chaos-runner` (`crates/tf-chaos`) bound strictly to loopback (`IpAddr::is_loopback()` panic guard; banned from all `9` prod binaries by `arch-tests`!) | Executes all 20 Indian-market nightmare drills (`D01..D20`, incl. `D15` Disaster SL-L race, `D16` OTR 35:1 & slippage breaker, `D17` ISP blackout 4-step barrier, `D18` RL DR-OPE gate & rollback, `D19..D20` `08:45 IST` pre-market risk/Top-20, expiry `+2%` ELM, CAS lockout & `15:05/15:00/22:55 IST` auto-flat; [C20](../components/C20_chaos_verification_harness.md)) in `< 4 min`, writes `chaos_scorecards` row + deterministic WAL failure bundle on any failure. `tf-chaos-runner` exit codes `0..5` verbatim: `0`=20/20 PASS, `1`=drill assertion failed, `2`=determinism/parity/causality mismatch, `3`=sandbox infra failure, `4`=loopback guard violation, `5`=timeout exceeded. |
| **`tf-cli screener`** | `run [--profile standard\|expiry\|dry-run]` \| `universe [--tier 1\|2\|3] [--pinned-only] [--json]` \| `pin --symbol <key> --tier <1\|2> --reason "<msg>" [--expires <iso>]` \| `exclude --symbol <key> --reason "<msg>" [--expires <iso>]` | `POST /api/v1/screener/run`, `GET /api/v1/screener/universe`, `POST /api/v1/screener/pin`, `POST /api/v1/screener/exclude` (CSRF + `X-Idempotency-Key`) | Runs C22 multi-factor universe scoring (Top-20 per broker, `<= 52` active live symbols), prints active tier budgets (**`~15 GB/yr` live / `~29 GB` 5-yr bootstrap / `<= 45 GB` cap**, `>90d` `ATM ± 6` outer-wing aging, `>180d` `ZSTD(19)`, `2–16 GiB` C14 memo, `ADR-C13-07`), enforces Top-20 decreasing-conviction allocation (`ADR-C16-05`; supersedes `ADR-C16-04`), manages operator pins, and refuses immediate exclusion of active risk (`409 ERR_PINNED_ACTIVE_RISK` -> `PENDING_DEMOTION`). Exit `0` OK; `3` active-risk block queued. |
| **`tf-cli host`** | `detect [--persist] [--re-autotune] [--json]` \| `profile [--json]` | `POST /api/v1/host/detect`, `GET /api/v1/host/profile` | Auto-detects CPU/RAM/GPU/SSD on any Mac or unknown Linux cloud VM, computes `disk_cap_gb` (`<= 125 GB` on `256 GB` free, `<= 234 GB` on `512 GB` free, `floor(usable_free_disk_gb * 0.65)` on unknown cloud VM), thermal duty, Metal cap, and C14 memo size. Exit `0` OK; `4` probe error. |
| **`tf-cli portable`** | `export --to <usb_vault_crypt\|gdrive_ultra_crypt> --totp <6-digits> --reason "<msg>"` \| `import --from <usb_vault_crypt\|gdrive_ultra_crypt> --bundle <path> --totp <6-digits> --reason "<msg>"` | `POST /api/v1/host/portable/export`, `POST /api/v1/host/portable/import` (+ local `rclone crypt` to `/Volumes/TrueFillVault` or optional `gdrive_ultra_crypt`) | Offline single-host machine switch (zero peer networking): drains current host cleanly, releases `host_session_locks`, writes encrypted BLAKE3-verified bundle, then imports & auto-detects on any target Mac or unknown Linux cloud VM. Exit `0` OK; `3` checksum mismatch; `4` session lock / remote error. |
| **`tf-cli archive`** | `status [--json]` \| `sync [--remote <name>] [--dry-run]` \| `verify [--remote <name>] [--sample-pct 100]` \| `migrate-off-gdrive --to usb_vault_crypt [--verify-blake3] [--remove-remote]` | `GET /api/v1/host/storage-profiles`, `POST /api/v1/host/archive/migrate-off-gdrive` + local `rclone crypt` (`usb_vault_crypt` `/Volumes/TrueFillVault`, optional `gdrive_ultra_crypt`) | Audits offsite lag, syncs encrypted `CompactL5Codec` lakehouse + `pg_dump` snapshots, checks BLAKE3 manifests, and migrates completely off optional Google AI Ultra `20 TB` with zero data loss or live downtime. Exit `0` verified; `3` checksum mismatch; `4` remote unreachable. |
| **`tf-cli tax export`** | `--fy <2025-26> --pan <pan_entity_id> [--out <path.zip>] [--verify-lock]` | `GET /api/v1/tax/fy/{fy}/export-pack` + local SHA-256 manifest verifier | Downloads the signed 8-file CA ITR-2/ITR-3 ZIP bundle (`LIVE`-only, `!is_virtual_netting`), verifies every file's SHA-256 against `tax_fy_snapshots.export_manifest_sha256`, and fails exit `3` if FY is unlocked when `--verify-lock` is set. |
| **`tf-cli certs verify`** | `[--strategy <uuid>] [--broker <uuid>] [--check-openbao]` | Reads `promotion_certificates` + `cert_revocations` + OpenBao public key `transit/keys/truefill-cert-signer` | Verifies every active 283-byte canonical big-endian `TRUEFILL-CERT-V1` Ed25519 signature (`ed25519-dalek 3.0.0` mandatory `verify_strict`), 4 artifact hashes (`strategy_ir`, `ml_model`, `position_mgmt`, `kernel_version`), expiry countdown, and revocation epoch. Exit `3` on any invalid/expired/tampered cert. |
| **`tf-cli analytics`** | `readiness [--stage all\|backtesting\|model_training\|paper_trading\|live_trading] [--recompute] [--json]` \| `coverage [--symbol <key>] [--from <date>] [--to <date>]` \| `gaps [--status open\|backfilling\|resolved] [--backfill <gap_id>]` \| `export --format json\|csv [--out <path>]` | `GET /api/v1/analytics/readiness`, `POST /api/v1/analytics/readiness/recompute`, `GET /api/v1/analytics/coverage/{summary,symbol/*}`, `GET /api/v1/analytics/gaps`, `POST /api/v1/analytics/gaps/{gap_id}/backfill`, `POST /api/v1/analytics/export-report` | Prints 4-stage readiness gates (`READY`/`WARNING`/`BLOCKED`), multi-year coverage mix, `~15 GB/yr` live / `~29 GB` 5-yr (`<= 45 GB` cap) + `< 120 MB/yr` PG metadata health, queues C11 gap backfills, and writes SHA-256-verified readiness reports. Exit `0` READY/OK; `3` WARNING/BLOCKED gate; `4` infra error. |
| **`tf-cli doctor`** | `[--fix-streams] [--check-egress-ip] [--json]` | Probes PG17 (`m0007_tf_extensions_and_bitemporal_rules.rs`..`m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs` + `112` unique tables + `4` SQL roles), `host_session_locks` ownership + broker active-session check, auto-detected `host_runtime_profiles`, `LiveBrokerAccountState` freshness (`<= 5 s` pre-order / `> 30 s` fail-closed), `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05)`, Valkey safety/cache (incl. `tf:readiness:*`), NATS streams + ACLs, OpenBao seal status, Envoy `:3128` static egress IP (`admin :9901/ready`), Tempo `:3200/ready`, NTP clock skew (`<= 250 ms` warn / `> 1,000 ms` hard block), NVMe free % (`>= 20%`), C10 calendar `30 d` coverage, C15 Metal parity, 4-lane WS isolation + `Disaster SL-L` coverage, and `tf-watchdog` `384 B` SHM | Comprehensive pre-flight operator diagnostic producing pass/warn/fail matrix before live market open or after host reboot. Exit `0` all green; `4` on any blocking `P0` precondition. |

### 5.1 Canonical `tf-cli` Operator Command Examples
```bash
# 1. Instant out-of-band global hedge-safe flatten (works even if api-gateway & NATS are dead)
tf-cli kill trip --scope global --mode flatten --reason "Unexpected broker margin mismatch"

# 2. Pinpoint exact event where a refactor diverged on a historical live WAL segment
tf-cli replay bisect --wal /var/lib/truefill/wal/live_shard0_20261224.tfwl \
  --baseline-bin ./target/release/tf-kernel-v1.2.0 --candidate-bin ./target/release/tf-kernel-v1.2.1

# 3. Execute all 20 mandatory Indian-market Chaos Drills (D01..D20) before releasing a new build
tf-cli chaos run --drill all --seed 20261228 --output-dir ./artifacts/chaos-run

# 4. Verify all 283-byte OpenBao Ed25519 Promotion Certificates & export locked FY ITR pack
tf-cli certs verify --check-openbao && \
tf-cli tax export --fy 2025-26 --pan 7f3c8e2a-91b4-4a62-9e12-11ab89cd4401 --verify-lock --out ./itr_fy2526_ca_pack.zip

# 5. Full pre-market infrastructure, host runtime profile, session lock, live broker capital, static egress IP, NTP, SHM, and Metal parity health check
tf-cli doctor --check-egress-ip --json

# 6. C22 universe screener, C23 data analytics, host auto-detect, offline portable switch & zero-lock-in archive offboarding
tf-cli screener run --profile standard && tf-cli screener universe --tier 1 --json
tf-cli analytics readiness --recompute --json && tf-cli analytics gaps --status open
tf-cli host detect --persist --re-autotune
tf-cli portable export --to usb_vault_crypt --totp 123456 --reason "Offline move to new Mac/cloud VM"
tf-cli archive migrate-off-gdrive --to usb_vault_crypt --verify-blake3
```

---

## 6. API Versioning, Compatibility & Deprecation Policy
1. **Additive-Only `v1` Evolution:** Adding optional JSON response fields, optional query filters, or new enum variants documented with client-safe fallback is non-breaking within `/api/v1/*`. Removing or renaming fields, changing integer scales (`Price(i64)` `_1e4` / `Paise(i64)` `_paise`), or altering error codes requires bumping the route prefix to `/api/v2/*`.
2. **Deprecation & Sunset Headers:** Superseded routes return standard RFC 8594 headers (`Deprecation: true`, `Sunset: <HTTP-date>`, `Link: </api/v2/...>; rel="successor-version"`) for a minimum 30-day overlap before removal.
3. **Zero-Drift CI Enforcement:** Every PR runs `make contracts` and fails CI if `openapi.json` or `ui/src/api/schema.d.ts` has uncommitted drift or if any Rust DTO tagged `#[derive(ToSchema)]` serializes currency/price fields as `f32`/`f64`.

---

## 7. Cross-Cutting Verification Checklist
- [ ] `make contracts` generates `ui/src/api/schema.d.ts` from `utoipa 6.0` OpenAPI 3.1 with zero drift in CI and `0` floating-point money fields.
- [ ] Every risk-increasing mutation enforces `X-TOTP-Code` + `X-Idempotency-Key` (`24 h` Valkey safety dedup) + CSRF + `app-audit` logging, while `/oob-kill/trip` stays zero-TOTP, zero-rate-limit, and `< 20 ms` p99.
- [ ] Conflated `/ws/v1/stream` holds `>= 60 fps` under `500`-symbol bursts, triggers amber `STALE DATA` at `3_000 ms`, and delivers `tf.kill.latch` / `tf.alerts.ack` / `P0` with `0 ms` conflation bypass.
- [ ] Inbound `/webhooks/v1/signals/{source_id}` rejects stale timestamps (`|delta_t| > 30 s`), invalid HMAC signatures, unknown fields, and duplicate delivery IDs (`600 s`), and never bypasses C16/C03/C18 gates.
- [ ] `tf-cli kill`, `tf-cli replay bisect`, `tf-cli chaos` (`D01..D20`), `tf-cli tax export`, `tf-cli certs verify`, `tf-cli doctor`, `tf-cli screener`, `tf-cli analytics`, `tf-cli host detect`, `tf-cli portable export/import`, and `tf-cli archive migrate-off-gdrive` execute cleanly in CI and local single-host integration tests.
- [ ] All `102` Paper screens (`16` pages / `13` UI views, incl. `38` deep permutations `01.5..15.8`) map `100%` to concrete REST, WS, NATS, Valkey (`tf:readiness:{stage}`), and PostgreSQL (`m0007..m0024`, `120` tables) contracts with `0` dead buttons, `0` manual custom trade routes (`ARCH-14`), and `0` float-money DTO fields.

---

## 8. Cross-Cutting Traversal
- **All Sibling Pillars:** [Solo Profitability PRD](PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology Registry](NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration Guide](SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem & Feasibility](RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Database & Schema Design](DATABASE_AND_SCHEMA_DESIGN.md) | [Async Eventing, Jobs & External Updaters](ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [Coding Practices & Repo Structure](CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Performance & Data Integrity Engineering](PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency, Race Conditions & Continuity](CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | [Solo Ops Runbook & Disaster Recovery](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Live-Verified Library Research (`libraries/`):** [Index](libraries/README.md) | [LIB_01 Lakehouse, Compute & Apple Silicon](libraries/LIB_01_lakehouse_compute_and_apple_silicon.md) | [LIB_02 ML, Statistics & Quant Math](libraries/LIB_02_ml_statistics_and_quant_math.md) | [LIB_03 Brokers, Wire, Security & Formats](libraries/LIB_03_brokers_wire_security_and_formats.md) | [LIB_04 Scaffold Runtime, UI & Ops](libraries/LIB_04_scaffold_runtime_ui_and_ops.md)
- **Master Docs:** [Home](../../README.md) | [Architecture](../../ARCHITECTURE.md) | [Lifecycle](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | [Glossary](../../GLOSSARY.md) | [ADRs & RFCs](../../adr/ADR_RFC_INDEX.md) | [Implementation Plan](../../implementation_plan/README.md) | [Bead Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Primary API & Protocol Owners:** [UI Cockpit](../components/UI_operator_command_center.md) | [C01](../components/C01_broker_gateway_market_data.md) | [C02](../components/C02_oms_l5_simulator.md) | [C09](../components/C09_unified_deterministic_kernel.md) | [C12](../components/C12_notification_alerting_engine.md) | [C16](../components/C16_user_constraints_policy_engine.md) | [C18](../components/C18_lifecycle_broker_approval_gates.md) | [C19](../components/C19_failsafe_kill_switch.md) | [C20](../components/C20_chaos_verification_harness.md) | [C21](../components/C21_indian_itr_tax_accounting.md)
- **Deep Technical Sub-Specs:** [C01 Broker Wire & Black-76](../subspecs/C01_broker_wire_protocols_and_black76_math.md) | [C02 OMS FSM, L5 Sim & STP](../subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) | [C03 SPAN & Indian Charges](../subspecs/C03_span_16_scenario_and_indian_charges_tables.md) | [C04 Causal Features, IR & Gauntlet](../subspecs/C04_causal_features_ir_and_gauntlet_math.md) | [C05/C06/C07 ML, Regime & Position Math](../subspecs/C05_C06_C07_ml_regime_position_math.md) | [C08/C14/C17 Ledger, Registry & AutoFactory](../subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) | [C09 Kernel WAL & Replay](../subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) | [C10/C11/C12/C13 Rules, Jobs, Alerts & Lakehouse](../subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [C15/C20 Apple Silicon & Chaos Drills](../subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) | [C18/C19 Governance Crypto & Flatten](../subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) | [C21 Indian ITR FIFO, 112A & CA Pack](../subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)


## Home Screen Endpoints

`GET /api/v1/system/header-snapshot`, `GET /api/v1/system/status`, `POST /api/v1/system/mode`, `GET /api/v1/portfolio/pnl`, `GET /api/v1/portfolio/positions`, `POST /api/v1/portfolio/positions/{position_id}/close`, `POST /api/v1/portfolio/positions/{position_id}/tighten-stop`, `POST /api/v1/home/risk-limits/tighten`, `GET /api/v1/oms/{mode}/orders`, `POST /api/v1/oms/{mode}/orders/{order_id}/cancel`, `GET /api/v1/brokers/balance-history`, `GET /api/v1/kernel/{mode}/shards/{id}/status`, `GET|POST /api/v1/ui/saved-views` and `POST /api/v1/brokers/{id}/manual-login` are documented in `contracts/openapi/api-gateway.json`. All money fields are integer paise (`*_paise`) or `Price(1e-4)` (`*_1e4`). Close, mode-switch-to-live and broker login require the 6-digit phone code; tighten-only endpoints reject loosening.


## Option Chain & Lakehouse Quality Endpoints (Implemented)

All Option Chain endpoints return exact integer fixed-point money (`Price(i64)` in `1e-4` INR, `Paise(i64)` in `1e-2` INR), are strictly read-only (zero manual order-entry routes), and enforce C27 zero-trust authentication:

- `GET /api/v1/instruments/chain` (alias: `GET /api/v1/brokers/option-chain`) — Black-76 Greeks, Gatheral SVI smile + Durrleman arbitrage-free check, Dealer GEX walls/flip, C10 bi-temporal rules (`lot_size`, Budget 2026 STT `0.15%` OPT / `0.05%` FUT, MCX `0.05%` CTT & ₹41.80/L), expiry-day `+2%` short-option ELM with zero calendar-spread benefit, theta decay curve, sample payoff preview, upcoming holidays, rule history (`2021–2026`), and data completeness metadata. Rejects invalid exchange/underlying/expiry/`strikes_around_atm` and excluded agri contracts (`COTTON`/`KAPAS`).
- `GET /api/v1/instruments/chain/catalog` — 11 active NSE/BSE/MCX Mini contracts plus blocked agricultural contract list.
- `POST /api/v1/instruments/chain/payoff-preview` — read-only multi-leg (`1..=8` legs, `lots 1..=200`) payoff simulation with exact `i128 -> Paise` C10 bi-temporal statutory charges and `tf-rms` short-margin verification. Protected by C27 CSRF double-submit header for cookies and read-only (`403 ERR_API_KEY_READ_ONLY`) for scoped `tf_ak_*` keys.
- `GET /api/v1/lakehouse/quality` — overall coverage, provenance breakdown, honest storage envelope (`~15 GB/yr` live, `~29 GB` 5-yr bootstrap, `<= 45 GB` cap on `256 GB` SSD), open gaps count, and backfill progress.
- `GET /api/v1/lakehouse/snapshots/{hash}/verify` — validates 64-hex BLAKE3 snapshot digest and returns plain-English tamper-check verdict (`"Tamper check passed"` / `"Snapshot hash mismatch"`).

## This Machine & Backup (`14.1`–`14.10`) Contracts

- `GET /api/v1/host/profile` & `POST /api/v1/host/detect` — live host hardware probe, resource gauges, auto-scale tier comparison, 5 edge warnings, and singleton `host_session_locks` status.
- `GET /api/v1/host/storage-profiles` — storage tier cards, USB encrypted vault state, optional cloud remotes, and nightly/Sunday drill schedules.
- `POST /api/v1/host/portable/export` (alias `/api/v1/storage/portable/export`), `POST /api/v1/host/portable/import`, `POST /api/v1/host/session-lock/takeover`, `POST /api/v1/storage/remotes/{remote_id}/migrate-off` (alias `/api/v1/host/archive/migrate-off-gdrive`) — single-use `X-TOTP-Code` step-up required; passphrases wrapped in `SecretString` and never echoed or audited.
- `POST /api/v1/storage/vault/verify`, `GET /api/v1/storage/restore-drills`, `POST /api/v1/storage/restore-drills/run` — BLAKE3 verification and Sunday restore drill history (supports `simulate_tamper: true` P0 drill verification).
- `GET /api/v1/system/compute/status`, `POST /api/v1/system/compute/self-test`, `GET /api/v1/chaos/scorecards` (read-only 20-drill grid; `POST` returns `405`).
- `GET /api/v1/system/ai-engine`, `POST /api/v1/system/ai-engine/probe` (SSRF-allowlisted, 256 KiB cap), `PUT /api/v1/system/ai-engine` (optional `SecretString` bearer key, never echoed).
