# TrueFill API Reference (OpenAPI 3.1)

All TrueFill HTTP microservices emit live OpenAPI 3.1 JSON generated directly from Rust types via `utoipa`, automatically wrapped with `app_http::observe_router` (metrics, OTel tracing, correlation IDs, body limits, security headers) and protected on `/api/*` by `app-auth`. For the complete domain endpoint, `150 ms` conflated WebSocket (`/ws/v1/stream`), zero-rate-limit out-of-band kill (`/oob-kill/trip`), signed webhook, and `tf-cli` contract specification across `C01..C23 + UI`, see [spec/pillars/API_DESIGN_AND_CONTRACTS.md](spec/pillars/API_DESIGN_AND_CONTRACTS.md).

## Request & Auth Flow

```mermaid
sequenceDiagram
  autonumber
  participant C as Operator UI / tf-cli
  participant I as truefill-ingress (Caddy)
  participant G as truefill-api-gateway
  participant A as app-auth + RateLimiter
  participant D as PG17 / Valkey / NATS / Watchdog

  C->>I: POST /api/v1/auth/login
  I->>G: Forward with x-request-id
  G->>A: Check login RateLimiter (10/min)
  A-->>G: Verify Argon2id owner credentials
  G-->>C: 200 OK + HttpOnly Session Cookie
  C->>I: GET /api/v1/items/export?format=csv
  I->>G: Forward request
  G->>A: require_auth middleware
  A-->>G: AuthPrincipal injected
  G->>D: Paginated query (<=100/page, max 10,000 rows)
  D-->>G: RFC 4180 CSV + X-Exported-Rows + Content-Disposition
  G-->>C: 200 OK (nosniff, no-store, x-request-id)
```

## Live OpenAPI 3.1 Contracts & Codegen

| Service | Live URL | Committed Snapshot | Generated TS Types |
|---|---|---|---|
| `api-gateway` | `GET /openapi.json` | `contracts/openapi/api-gateway.json` | `ui/src/generated/api-gateway.d.ts` |
| `ml-service` | `GET /openapi/ml.json` | `contracts/openapi/ml-service.json` | `ui/src/generated/ml-service.d.ts` |
| `factory-control` (dev only) | `GET /studio-api/openapi.json` | `contracts/openapi/factory-control.json` | `ui/src/generated/factory-control.d.ts` |

Regenerate snapshots and TypeScript definitions anytime routes change:

```bash
make contracts
# Runs: cargo factory openapi-export && cargo factory codegen-ts
```

CI and `cargo factory verify` enforce zero contract drift automatically.

## Active Foundation & Planned TrueFill Endpoints

- **Auth (`api-gateway`):** `POST /api/v1/auth/login` (Argon2id/SHA-256 `ct_eq`, rate-limited HTTP `429` + `Retry-After`, `; Secure` in prod), `POST /api/v1/auth/logout`, `GET /api/v1/auth/me`
- **Metadata (`api-gateway`):** `GET /api/v1/meta` (returns `project_name: "truefill"`, `service_name`, and active services)
- **Audit Log, Trash Bin & Data Export (`api-gateway`):** `GET/POST /api/v1/items`, `GET/PUT/DELETE /api/v1/items/{id}`, `GET /api/v1/items/export?format=csv|json|ndjson`, `GET /api/v1/audit?limit=N`, `GET /api/v1/trash?limit=N`, `POST /api/v1/trash/{id}/restore`
- **Signed Webhooks & Alerts (`api-gateway`):** `POST /api/v1/webhooks/verify` (constant-time replay-safe HMAC-SHA256 using dedicated `WEBHOOK_SIGNING_SECRET`), `POST /api/v1/alerts/webhook` (Alertmanager -> `app-notify`, accepts `Authorization: ApiKey`)
- **Jobs & Blobs (`api-gateway` + `event-worker`):** `GET/POST /api/v1/jobs`, `POST /api/v1/jobs/{id}/cancel`, `GET /api/v1/jobs/{id}/runs`, `GET/POST /api/v1/blobs`, `GET/DELETE /api/v1/blobs/{key}`
- **ML Inference (`ml-service`):** `GET /api/v1/models`, `POST /api/v1/embed`, `POST /api/v1/similarity`
- **TrueFill Trading, Risk, Governance, Analytics & Tax APIs (Phases 1–4):** `/oob-kill/trip` (zero-rate-limit kill proxy -> `127.0.0.1:9199`), `/ws/v1/stream` (`150 ms` server-conflated WS), `/api/v1/brokers/*`, `/api/v1/rules/*`, `/api/v1/rms/*`, `/api/v1/policy/*`, `/api/v1/strategies/*`, `/api/v1/certs/*`, `/api/v1/journal/*`, `/api/v1/screener/*`, `/api/v1/analytics/*` (incl. `POST /scan`, `POST /gaps/backfill-all`, `POST /integrity/restore`, `GET /rules-readiness-matrix`, and `GET /ws/v1/analytics/readiness`), `/api/v1/host/*`, and `/api/v1/tax/*`. Manual custom trade entry routes (`POST /api/v1/orders/manual|custom|place`) are permanently forbidden (`ADR-UI-06`, `ARCH-14`).
- **Probes:** Public `GET /healthz`, `GET /readyz`, `GET /openapi*.json`; authenticated (`forward_auth`) `GET /metrics`, `/prometheus/*`, `/alerts/*`.

## Standard Error Envelope

All non-2xx responses return redacted `ErrorBody` (or RFC 7807 Problem Details on TrueFill domain endpoints):

```json
{
  "code": "VALIDATION_ERROR",
  "message": "name cannot be empty",
  "correlation_id": "0194..."
}
```

Internal errors are redacted so sensitive broker tokens, SQL details, or stack traces never leak to clients.
