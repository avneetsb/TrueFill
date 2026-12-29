# C12 — Multi-Channel Notification & Alerting Engine

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C12` |
| **Build Phase** | Phase 1 (Core P0–P3, Secret Scrubber, Telegram/PWA/ntfy/Email Failover), expanded in Phase 2 (2-Way `/approve`, `/reject`, `/kill`) |
| **Primary Crates** | Extends `rust-app-scaffold/crates/app-notify` (`crates/app-notify`) |
| **Helper Modules** | `app_notify::redacted` (`src/scrubber.rs`), `app_notify::p0_direct` (`src/dispatcher.rs`), `app_notify::failover` (`src/coalescer.rs`, `src/channels/*`), `app_notify::telegram_2way` (`src/two_way.rs`), `app_notify::catalog`, `app_notify::digests` |
| **Service Binaries** | `tf-event-worker` (`services/event-worker`: P0 direct-fire, coalescer, failover, escalation, digests) + `tf-api-gateway` (`services/api-gateway`: `/webhooks/v1/telegram`, PWA Push, `/internal/alerts/alertmanager`, `/oob-kill/trip`) |
| **Docker Containers** | `truefill-event-worker`, `truefill-api-gateway`, `truefill-alertmanager`, `truefill-ingress` (`caddy:2.11.9-alpine`), `truefill-egress` (`envoyproxy/envoy:v1.40.0`) |
| **SeaORM Migration ID(s)** | `m0010` (`crates/app-migrations/src/m0010_tf_c11_jobs_and_c12_alerts.rs` — 5 C12 tables: `notifications`, `notification_deliveries`, `notification_routes`, `notification_nonces`, `notification_digest_buffer`) |
| **Lint Policy** | `#![forbid(unsafe_code)]`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `await_holding_lock = "deny"` (`[lints] workspace = true` on `rust-app-scaffold v1.2.3`) + `ARCH-10` (`RedactedText` enforcement) |
| **Profitability Pillar** | Primary: **(D) Solo-Ops Automation**; Secondary: **(C) Capital Survival & Tail Protection** ([PRD_SOLO_PROFITABILITY_MISSION.md](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Scaffold Reuse** | `app-notify`, `truefill-alertmanager`, `app-audit`, `app-auth` (RFC 6238 TOTP), `app-webhooks` (HMAC), `NATS JetStream` (`TF_JOBS_ALERTS`), `Valkey 8.1` (`truefill-redis-safety` + `truefill-redis-cache`), `OpenBao` |
| **Deep Recursive Sub-Spec** | [C10 / C11 / C12 / C13 Sub-Spec — Rules, Jobs, Alerts & Lakehouse Spec](subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md); OOB emergency kill transport detailed in [SUB-C18/C19 — Governance Crypto & Flatten Protocol](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) |
| **Implementation Plan & Beads** | [P1 — C10 Rules & C11 / C12 Spine](../implementation_plan/phase1/P1_f2_f3_c11_jobs_and_c12_alerts.md) (`tf-p1-f3`) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Upstream Deps** | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md), [C11 Resumable Jobs](C11_resumable_job_workflow_engine.md) |
| **Downstream Users** | Solo Operator (Telegram Bot, PWA Web Push & In-App Center, ntfy / Pushover, Email SMTP, Discord / Slack, Outbound Webhooks) |

---

## 1. PRD — Plain-English Purpose & User Outcomes

### 1.1 Plain-English Problem Statement & Core Promise
A solo trader cannot stare at monitors for 6.5 NSE/BSE hours plus 14.5 MCX hours every single day. At the same time, naive alerting systems suffer from two opposite failures:
1. **Alert Fatigue:** Emitting 10 separate phone pings for a 10-slice freeze-quantity `SplitOrder` or 80 pings during a flapping WebSocket causes the operator to mute notifications — missing the one critical alert that actually protects capital.
2. **Silent Emergency Failure:** If Telegram has a regional outage or PostgreSQL is momentarily locked during a live market crash, a single-channel database-queued notifier fails right when [C19 Kill Switch](C19_failsafe_kill_switch.md) or [C03 RMS](C03_indian_rms_span_charges.md) needs to wake the operator immediately.

**C12 is TrueFill's fail-safe nervous system.** Extending `rust-app-scaffold`'s `app-notify` crate, C12 routes every event from `C01`–`C21` and infrastructure Alertmanager across four strict severity tiers (`P0`–`P3`), scrubs every secret before storage or network dispatch, coalesces noisy bursts into clean summary cards, respects Indian exchange quiet hours (while allowing `P0` emergencies to punch through 24x7 with automatic multi-channel failover and repeated escalation), delivers structured daily/weekly summary cards, and enables strictly authenticated two-way controls from Telegram and mobile PWA.

### 1.2 Target User Stories & Operational Scenarios
- **Unmissable `P0` Escalation:** As a live trader, I want a Kill Switch trip, margin/50:50 collateral breach, broker position mismatch, or expiry ITM physical-settlement trap to bypass quiet hours, fire straight to Telegram + backup (`ntfy` / Email / PWA) in under 2 seconds, and keep repeating every `120 seconds` until I tap `ACK`.
- **Clean Coalesced Trade Summaries:** As an active options trader, I want an 8-leg split or basket order fill to arrive as **one single readable summary card** showing net average fill price, slippage in paise, and fees — never 8 back-to-back pings.
- **Safe Mobile Two-Way Control:** As an operator stepping away from my desk, I want to send `/status`, `/pnl`, `/positions`, `/regime`, approve a Semi-Auto Action Center order with `/approve <id> <totp>`, or trip `/kill GLOBAL CANCEL_ALL` straight from my allowlisted Telegram chat without weakening any security gate.
- **Structured Daily Cadence:** As a systematic operator, I want an automated `09:00 IST` Pre-Market Readiness Card, a `15:45 IST` End-of-Day PnL & Risk Card, and a Sunday `18:00 IST` Weekly Research & Tax Digest.

### 1.3 Measurable Operational Outcomes
| Outcome | Target |
|---|---|
| `P0` emit-to-primary-channel delivery | `< 2.0 seconds` p99 (direct-fire path bypasses Postgres queue) |
| `P0` primary-to-secondary failover time | `< 5.0 seconds` (triggers after `3.0 s` primary timeout or HTTP 5xx) |
| Notification noise reduction on 10-slice `SplitOrder` | `90%` reduction (`1` coalesced card instead of `10` alerts) |
| Leaked secrets (API keys, TOTP seeds, Bearer JWTs, MPINs) | `0` (`100%` scrubbed prior to DB write and channel dispatch) |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Per [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), TrueFill operates under a hard solo-operator time ceiling of **`<= 15 minutes/day`** during active weekday trading and **`<= 60 minutes/week`** for weekend governance while keeping Risk-of-Ruin (`P(DD >= 25%)`) strictly **`< 0.1%`**. C12 directly protects both budgets:
- **Zero-Fatigue Focus Protection (`<= 15 min/day`):** Coalescing `10`-slice `SplitOrder` bursts into `1` card (`90%` noise cut) and silencing `P2`/`P3` traffic outside C10 active exchange sessions ensures the operator is interrupted during `09:15–15:30 IST` and `17:00–23:30/23:55 IST` MCX hours **solely** by high-signal `P0`/`P1` events. Automated `09:00 IST` Pre-Market Green-Light and `15:45 IST` EOD Attribution cards replace manual dashboard polling.
- **Direct Tail-Loss Containment (`< 0.1%` Risk-of-Ruin):** Delivering `P0` alerts (Kill Switch trip, `STALE_BROKER_CAPITAL` > 30 s, 50:50 collateral shortfall, ITM `0.125%` STT expiry trap, `Dhan`/`Zerodha`/`Fyers` morning CAPTCHA manual OAuth link, PostgreSQL outage) in **`< 2.0 s`** primary and **`< 5.0 s`** multi-channel failover prevents silent multi-lakh Indian F&O disasters while away from the workstation.
- **Frictionless Mobile Safety Brake:** Two-way Telegram `/kill <scope> <mode>` reaches `127.0.0.1:9199/oob-kill/trip` (`C19`) with zero TOTP friction in `< 500 ms` from a phone on cellular data, whereas risk-increasing `/approve <req_id> <totp>` preserves full single-use `300 s` HMAC nonce and RFC 6238 TOTP governance.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C12-*`)
- **`FR-C12-01` — Complete Severity-Tiered Routing (`P0`–`P3`):** Classify every TrueFill domain event (`C01`–`C22`) and Alertmanager infra alert into `P0` (Critical Emergency), `P1` (Actionable Operational), `P2` (Trade & Regime Telemetry), or `P3` (Research & Scheduled Digests) using the canonical event catalog in Section 6.2.
- **`FR-C12-02` — P0 Direct-Fire Path, Multi-Channel Failover & Escalation Loop:** Support `Telegram`, `PWA Web Push + In-App Center`, `ntfy / Pushover`, `Email (SMTP)`, `Discord`, `Slack`, and `Outbound Webhook`. Dispatch `P0` alerts immediately from an in-memory async channel *in parallel* with durable Postgres/C11 Lane 1 logging. If the primary channel fails or exceeds `c12.channel.primary_timeout_ms` (`3000 ms`), fail over immediately in parallel to secondary channels. Repeat unacknowledged `P0` alerts every `c12.p0.escalation_repeat_secs` (`120 s`) up to `c12.p0.escalation_max_repeats` (`10` repeats = 20 minutes) until operator `ACK`.
- **`FR-C12-03` — Anti-Spam Coalescing & Burst Rate-Limiting:** Group events sharing a `group_key` (for example, `split_order:{basket_id}` or `ws_reconnect:{broker_id}`) within a severity-specific coalesce window: `0 s` for `P0` (never delayed), `3 s` for `P1`, `8 s` (configurable `[5..10] s`) for `P2`, and batched digests for `P3`.
- **`FR-C12-04` — Exchange-Aware Quiet Hours (Coupled to C10):** Suppress `P2` and `P3` alerts outside active exchange hours queried from [C10](C10_bitemporal_market_rules_ledger.md) (keeping alerts active during MCX evening sessions until `MCX_CLOSE+15m` when MCX strategies are active, and silencing all non-P0 traffic on full holidays). **`P0` ALWAYS bypasses quiet hours; `P1` bypasses quiet hours only for events flagged `bypass_quiet_hours = true`.**
- **`FR-C12-05` — Pre-Persistence Secret Scrubber:** Pass every notification title, body, metadata JSON, and error stack through `SecretScrubber` *before* writing to Postgres or sending to any external provider, redacting tokens, seeds, MPINs, passwords, keys, and raw PAN strings.
- **`FR-C12-06` — Automated Daily & Weekly Digest Cards:** Generate exact structured cards on C11 market-calendar triggers: `09:00 IST` Pre-Market Readiness Card, `15:45 IST` EOD Summary Card, and `Sunday 18:00 IST` Weekly Research, Counterfactual & Tax Digest.
- **`FR-C12-07` — Authenticated Two-Way Commands (Telegram + PWA):** Support `/status`, `/pnl`, `/positions`, `/regime`, `/approve <id> <totp>`, `/reject <id> <reason>`, and `/kill <scope> <mode>`. Enforce strict numeric `chat_id` + `user_id` allowlist, Telegram webhook secret header validation, single-use HMAC nonces (`300 s` TTL for `/approve`/`/reject`; instant frictionless execution for `/kill` per [C19](C19_failsafe_kill_switch.md)), and direct forwarding to `services/api-gateway` (with `/kill` routed over `api-gateway`'s isolated non-rate-limited `POST /oob-kill/trip` proxy straight to `127.0.0.1:9199/oob-kill/trip` on C19) so zero governance or [TOTP](../GLOSSARY.md) gates are bypassed.
- **`FR-C12-08` — Alertmanager Infrastructure Bridge:** Expose `POST /internal/alerts/alertmanager` to ingest Prometheus Alertmanager v4 webhook JSON, map labels to `P0`/`P1`/`P3`, deduplicate by `fingerprint`, and route through the identical C12 delivery & failover pipeline.
- **`FR-C12-09` — Immutable Delivery Audit Trail:** Persist every emitted, coalesced, suppressed, failed, escalated, and acknowledged notification inside PostgreSQL 17 and `app-audit`, linked to `decision_id`, `order_id`, `cert_id`, `job_id`, or `kill_event_id`.

### 2.2 Non-Functional Requirements (`NFR-C12-*`)
| Requirement ID | Metric | Exact Target | Verification Method |
|---|---|---|---|
| `NFR-C12-01` | `P0` emit-to-primary HTTP send latency | `< 2000 ms` p99 | End-to-end synthetic `P0` probe histogram |
| `NFR-C12-02` | `P0` failover dispatch to backup channel | `< 5000 ms` total from initial emit (`3000 ms` primary timeout + `< 2000 ms` backup send) | Chaos mock timeout test |
| `NFR-C12-03` | Secret leakage across logs, DB rows, and channel payloads | `0` occurrences across 100% of fuzz/canary corpus | Automated secret-canary test suite |
| `NFR-C12-04` | Coalescing efficiency on 10-slice `SplitOrder` | Exactly `1` outbound message per `group_key` window | Coalescer integration test |
| `NFR-C12-05` | P0 delivery availability during Postgres outage | `100%` immediate direct-fire delivery even when DB returns `503`/timeout | Chaos DB-pause drill |
| `NFR-C12-06` | Telegram webhook auth rejection latency | `< 10 ms` p99 on unauthorized `chat_id` or bad header | Security unit + HTTP load test |

### 2.3 Complete Configuration Parameter Contract
Every configurable parameter is validated at startup; out-of-range values fail boot cleanly.

| Parameter Key | Type | Default | Unit | Valid Range `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `c12.coalesce.p0_window_secs` | `u32` | `0` | seconds | `[0..0]` | Locked at `0`; any non-zero value is rejected at startup so `P0` alerts are never delayed. |
| `c12.coalesce.p1_window_secs` | `u32` | `3` | seconds | `[1..10]` | Inclusive; events with matching `group_key` arriving within `N` seconds flush together on timer expiry. |
| `c12.coalesce.p2_window_secs` | `u32` | `8` | seconds | `[5..10]` | Inclusive; batches split fills and rapid regime/roll telemetry into one card. |
| `c12.coalesce.max_events_per_group` | `u32` | `50` | events | `[5..200]` | Inclusive; reaching `== max_events_per_group` triggers an immediate early flush with `truncated_count` noted. |
| `c12.channel.primary_timeout_ms` | `u32` | `3000` | milliseconds | `[1000..10000]` | Inclusive; exceeding timeout cancels primary HTTP call and fires secondary failover immediately. |
| `c12.channel.backup_timeout_ms` | `u32` | `5000` | milliseconds | `[1000..15000]` | Inclusive; per-backup HTTP/SMTP request timeout before handing off to C11 Lane 1 retry. |
| `c12.p0.escalation_repeat_secs` | `u32` | `120` | seconds | `[30..300]` | Inclusive; unacknowledged `P0` re-fires across all configured P0 channels every `N` seconds (C19 residual-flatten `P0` events may override to the `30 s` floor). |
| `c12.p0.escalation_max_repeats` | `u16` | `10` | repeats | `[1..30]` | Inclusive; after `10` repeats (`20 min` default), escalation halts with `ESCALATION_EXHAUSTED` audit and permanent UI banner. |
| `c12.telegram.nonce_ttl_secs` | `u32` | `300` | seconds | `[60..900]` | Inclusive; `/approve` and `/reject` action nonces expire strictly when `now_utc > expires_at`. |
| `c12.telegram.rate_limit_msgs_per_min` | `u32` | `20` | msgs/min | `[5..30]` | Inclusive; stays safely below Telegram's `30 msg/s` global / `20 msg/min` group limits. `P0` bypasses token bucket. |
| `c12.telegram.max_message_chars` | `u32` | `3900` | UTF-8 chars | `[1000..4096]` | Inclusive; reserves `196` chars below Telegram's `4096` hard limit for `[TRUNCATED]` suffix and UI deep-link. |
| `c12.digest.p3_flush_hour_ist` | `u8` | `18` | hour (IST) | `[0..23]` | Inclusive; daily/weekly P3 digest flush anchor hour (`09:00` pre-market & `15:45` EOD use C10 market anchors). |
| `c12.scrubber.strict_panic_on_bypass` | `bool` | `true` | flag | `[false..true]` | When `true`, any serialization path lacking the `RedactedPayload` newtype fails to compile or aborts send. |
| `c12.offline.buffer_max_rows` | `u32` | `10000` | rows | `[500..100000]` | Inclusive; when internet is down, oldest `P3` rows drop first once buffer hits cap; `P0`/`P1` are never dropped. |

---

## 3. Out of Scope

### 3.1 Explicit Non-Goals & Component Ownership Boundaries
- **Risk, Drift, or Kill-Switch Decision Making:** Owned by [C03](C03_indian_rms_span_charges.md), [C05](C05_strategy_ml_runtime_management.md), [C16](C16_user_constraints_policy_engine.md), [C18](C18_lifecycle_broker_approval_gates.md), and [C19](C19_failsafe_kill_switch.md). C12 transports, escalates, and audits alerts; it never independently calculates margins or trips kill switches.
- **Full Interactive Charts, L5 Orderbooks, or Tax Workbooks:** Owned by [UI Operator Command Center](UI_operator_command_center.md). C12 messages always include a compact deep-link back to the relevant UI route.
- **Bypassing Security Gates via Chat Shortcuts:** Forbidden. Two-way Telegram `/approve` calls the identical `api-gateway` C18/C02 endpoint and enforces full TOTP and [Promotion Certificate](../GLOSSARY.md) verification.

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| Precondition ID | Explicit Precondition | Exact Verification Check | Enforcement Cadence | Deterministic Failure Action |
|---|---|---|---|---|
| `PRE-C12-01` | At least **two independent channels** are configured for `P0` failover (e.g., `Telegram` + `ntfy` or `Email`) | Inspect `notification_routes` for `severity = 'P0'` confirming `count(distinct channel) >= 2` | Boot + every route edit | Emit `P1` warning on single-channel boot; block live trading readiness card from turning green |
| `PRE-C12-02` | All channel secrets (Telegram bot token, webhook secret, SMTP password, VAPID keys, webhook HMAC keys) reside in OpenBao | Fetch per-channel secrets from OpenBao KV v2 logical path `secret/truefill/c12/channels/{channel_id}` (API path `secret/data/truefill/c12/channels/{channel_id}`) and verify non-empty zeroized `SecretString` handles | Boot + `1 h` lease refresh | Fail affected channel to `DEGRADED`; immediately fail over to healthy backup channels |
| `PRE-C12-03` | Two-way Telegram commands strictly bind to numeric `chat_id` and `user_id` allowlist | Validate `c12.telegram.allowed_chat_ids` parses as non-empty `Vec<i64>` (rejects `@username` strings) | Boot (blocking if 2-way enabled) | Disable Telegram 2-way webhook endpoint completely (`HTTP 503`) until numeric IDs are configured |
| `PRE-C12-04` | `SecretScrubber` regex engine passes built-in canary self-test | Run 12 built-in canary strings (Bearer JWT, OpenBao token, TOTP seed, MPIN, Telegram bot token, PAN) through scrubber | Boot (blocking) | Abort service startup (`EX_SOFTWARE`) if any canary survives unredacted |
| `PRE-C12-05` | [C10](C10_bitemporal_market_rules_ledger.md) exchange session clock is queryable for quiet-hours gating | Query `C10Calendar::active_session_state(now)` | Boot + every `60 s` | If C10 is unreachable, fail open for `P0`/`P1` (always send) and hold `P2`/`P3` in digest buffer |
| `PRE-C12-06` | Out-of-band `/kill` Telegram handler has isolated priority execution path to C19 | Verify dedicated non-rate-limited `POST /oob-kill/trip` Tokio runtime handle on `api-gateway` wired to `http://127.0.0.1:9199/oob-kill/trip` with OpenBao `secret/truefill/c19/emergency_token` (`secret/data/truefill/c19/emergency_token`) | Boot | Reject startup if OOB kill dispatch handle is unbound |

---

## 5. Omissions & Planned Deferrals

### 5.1 Confirmation of Zero v1 Spec Omissions
All v1 functional requirements (`FR-C12-01` through `FR-C12-09`), the complete `C01`–`C23` + Alertmanager severity event catalog (including `EXEC_HOT` disconnect / `Disaster SL-L` fill, SEBI `OTR >= 28:1` warn / `35:1` brake, realized slippage circuit trip, NTP clock skew `> 250 ms` / `> 1,000 ms`, and RL policy rollback), exact `SecretScrubber` patterns, exact 2-way Telegram command protocol and security gates, exact Pre-Market/EOD/Weekly digest card layouts, PostgreSQL 17 DDL, and Alertmanager payload mapping are fully specified in v1 with zero open items.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **Multi-User Team On-Call Rotations (PagerDuty / Opsgenie Schedules):** Permanently excluded because TrueFill is a solo-operator sovereign platform.
- **Zero-Cost Messaging Default & Extensible `ChannelSender` Trait (Included in v1):** v1 ships 7 zero-recurring-bill channels (`Telegram`, `PWA Push`, `ntfy`, `Email SMTP`, `Discord`, `Slack`, `Outbound Webhook`) with crisp monospace summaries and deep links to the mobile PWA; the `ChannelSender` trait accepts additional adapters with zero router/failover changes.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crates, Modules & Service Ownership
| Crate / Service | Module Path | Exact Responsibility |
|---|---|---|
| `crates/app-notify` | `src/catalog.rs` | Canonical `C01`–`C21` + Alertmanager event catalog (`EventRouteDefault`) |
| `crates/app-notify` | `src/scrubber.rs` | Compile-time enforced `RedactedText` newtype and regex/field secret scrubber |
| `crates/app-notify` | `src/coalescer.rs` | `group_key` sliding-window coalescer (`0s`/`3s`/`8s`/digest) backed by Valkey + in-memory ring |
| `crates/app-notify` | `src/dispatcher.rs` | Dual-path P0 direct-fire dispatcher, parallel failover engine, `120 s` escalation timer |
| `crates/app-notify` | `src/channels/{telegram,pwa,ntfy,email,discord,slack,webhook}.rs` | Concrete `ChannelSender` implementations with strict HTTP timeouts & error classification |
| `crates/app-notify` | `src/digests.rs` | `09:00 IST` Pre-Market, `15:45 IST` EOD, and Sunday `18:00 IST` Weekly Digest card builders |
| `crates/app-notify` | `src/two_way.rs` | Telegram command parser, numeric allowlist verifier, HMAC nonce checker, `api-gateway` forwarder |
| `services/event-worker` | `src/notify_loop.rs` | Consumes `tf.alerts.emit.*`, runs P0 direct-fire + coalescer + escalation + C11 retry persistence |
| `services/api-gateway` | `src/routes/notify.rs` | Exposes Telegram webhook, PWA push subscribe/ACK, Alertmanager ingress, and failover self-test API |

### 6.2 Exact Rust Structs, Event Catalog, Secret Scrubber, 2-Way Commands & Digest Layouts

#### Core Rust Types & `ChannelSender` Trait
```rust
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// Canonical TrueFill shared primitives (tf-core):
// InstrumentId = "{EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY_YYYYMMDD|PERP}:{STRIKE_1E4|0}:{EQ|FUT|CE|PE}"
// Price(i64) scaled by 10_000 | Paise(i64) (₹1.00 = 100) | BrokerId { Dhan=1, Zerodha=2, Fyers=3, Sim=255 }
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum Severity {
    P0Critical = 0,       // 0s coalesce, bypass quiet hours ALWAYS, repeat 120s max 10x
    P1Actionable = 1,     // 3s coalesce, event-flagged quiet bypass, backup failover
    P2TradeRegime = 2,    // 8s [5..10s] coalesce, respects C10 quiet hours
    P3ResearchDigest = 3, // Batched into daily/weekly digest cards
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChannelKind { Telegram, PwaPush, Ntfy, EmailSmtp, Discord, Slack, OutboundWebhook }

/// Newtype guaranteeing text passed through SecretScrubber before DB or HTTP send.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedactedText(String);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertEnvelope {
    pub notif_id: Uuid,
    pub event_code: String,              // e.g. "C19_KILL_TRIPPED"
    pub source_component: String,        // "C01".."C21" or "INFRA"
    pub severity: Severity,
    pub group_key: Option<String>,       // e.g. "split_order:<basket_uuid>"
    pub bypass_quiet_hours: bool,
    pub title: RedactedText,
    pub body_md: RedactedText,
    pub linked_entity_type: Option<String>, // "order"|"decision"|"cert"|"job"|"kill"|"fy"
    pub linked_entity_id: Option<String>,
    pub deep_link_path: Option<String>,  // e.g. "/action-center?id=..."
    pub emitted_at: DateTime<Utc>,
}

#[async_trait::async_trait]
pub trait ChannelSender: Send + Sync {
    fn kind(&self) -> ChannelKind;
    async fn send(
        &self,
        alert: &AlertEnvelope,
        timeout_ms: u32,
    ) -> Result<ProviderDeliveryReceipt, ChannelError>;
}
```

#### Complete Canonical `C01`–`C21` + Infra Event Severity Catalog
| Component | Canonical `event_code` Examples | Default Severity | Bypass Quiet Hours | Coalesce Window | Primary -> Secondary Failover Chain | Escalation Repeat |
|---|---|---|---|---|---|---|
| `C01` | `C01_ALL_FEEDS_DOWN_OPEN_POS`, `C01_POS_MISMATCH`, `C01_AUTH_FAIL_PRE_0905` | `P0` | `true` | `0 s` | `Telegram + PwaPush` -> `Ntfy + EmailSmtp` | Every `120 s`, max `10` |
| `C01` | `C01_SINGLE_BROKER_FAILOVER`, `C01_WS_FLAP_DEGRADED` | `P1` | `true` | `3 s` | `Telegram` -> `PwaPush -> Ntfy` | None (single retry via C11) |
| `C02` | `C02_SEMI_AUTO_APPROVAL_REQ`, `C02_BROKER_REJECT_STORM`, `C02_STP_INTERCEPT` | `P1` | `false` | `3 s` | `Telegram + PwaPush` -> `Ntfy` | None |
| `C02` | `C02_ORDER_FILLED`, `C02_SPLIT_BASKET_SUMMARY` | `P2` | `false` | `8 s` (`[5..10]s`) | `PwaPush + Telegram` -> `Discord` | None |
| `C03` | `C03_MAX_LOSS_BREACH`, `C03_MARGIN_SHORTFALL`, `C03_50_50_BREACH`, `C03_ITM_PHYS_SETTL_TRAP` | `P0` | `true` | `0 s` | `Telegram + PwaPush` -> `Ntfy + EmailSmtp` | Every `120 s`, max `10` |
| `C03` | `C03_FO_BAN_ENTRY_BLOCK`, `C03_SPAN_SHOCK_WARN` | `P1` | `false` | `3 s` | `Telegram` -> `PwaPush` | None |
| `C04` | `C04_STRATEGY_GRADUATED`, `C04_GAUNTLET_SUMMARY` | `P3` | `false` | Digest | `EmailSmtp / Weekly Digest` -> `Discord` | None |
| `C05` | `C05_ML_DRIFT_AUTO_FALLBACK`, `C05_MODEL_INFERENCE_TIMEOUT` | `P1` | `false` | `3 s` | `Telegram` -> `PwaPush` | None |
| `C05` | `C05_RETRAIN_COMPLETED` | `P3` | `false` | Digest | `Digest` -> `Discord` | None |
| `C06` | `C06_BOCPD_SHOCK_BRAKE`, `C06_REGIME_SHIFT` | `P2` | `false` | `8 s` | `Telegram + PwaPush` | None |
| `C07` | `C07_PYRAMID_ADD`, `C07_OPTION_ROLL_EXECUTED`, `C07_DELTA_REBALANCE` | `P2` | `false` | `8 s` | `Telegram + PwaPush` | None |
| `C08` | `C08_POST_EXIT_WEEKLY_LLM_POSTMORTEM` | `P3` | `false` | Digest | `EmailSmtp / Weekly Digest` | None |
| `C09` | `C09_WAL_WRITE_FAILURE`, `C09_KERNEL_INVARIANT_HALT` | `P0` | `true` | `0 s` | `Telegram + PwaPush` -> `Ntfy + EmailSmtp` | Every `120 s`, max `10` |
| `C10` | `C10_CIRCULAR_IMPACTS_LIVE_STRATEGY`, `C10_CALENDAR_COVERAGE_LOW` | `P1` | `true` | `3 s` | `Telegram` -> `EmailSmtp` | None |
| `C11` | `C11_PREMARKET_HARD_BLOCK_FAIL` | `P0` | `true` | `0 s` | `Telegram + PwaPush` -> `Ntfy + EmailSmtp` | Every `120 s`, max `10` |
| `C11` | `C11_LANE1_2_DLQ`, `C11_NVME_LOW_SPACE_GUARD` | `P1` | `true` | `3 s` | `Telegram` -> `Ntfy` | None |
| `C11` | `C11_LANE3_DLQ`, `C11_HOLIDAY_DAG_SKIPPED` | `P3` | `false` | Digest | `Digest` -> `PwaPush` | None |
| `C12` | `C12_UNAUTHORIZED_TELEGRAM_CMD`, `C12_PRIMARY_CHANNEL_OUTAGE` | `P1` | `true` | `3 s` | `Secondary Healthy Channels` | None |
| `C01` | `C01_EXEC_HOT_DISCONNECT`, `C02_DISASTER_SLL_FILLED` (`EXEC_HOT` lane drop or broker-resident `Disaster SL-L` emergency stop filled, `RACE-22`) | `P0` | `true` | `0 s` | `Telegram + PwaPush` -> `Ntfy + EmailSmtp` | Every `120 s`, max `10` |
| `C01` | `C01_NTP_CLOCK_SKEW_CRITICAL` (`> 1,000 ms` UTC drift; halts live openings) | `P0` | `true` | `0 s` | `Telegram + PwaPush` -> `Ntfy + EmailSmtp` | Every `120 s`, max `10` |
| `C01` | `C01_NTP_CLOCK_SKEW_WARN` (`> 250 ms` UTC drift warning) | `P1` | `true` | `3 s` | `Telegram + PwaPush` -> `Ntfy` | None |
| `C02` | `C02_SEBI_OTR_BRAKE` (SEBI Order-to-Trade Ratio **`>= 35:1`** hard brake, `oms_otr_and_slippage_guards`) | `P0` | `true` | `0 s` | `Telegram + PwaPush` -> `Ntfy + EmailSmtp` | Every `120 s`, max `10` |
| `C02` | `C02_SEBI_OTR_WARN` (SEBI Order-to-Trade Ratio **`>= 28:1`** warning) | `P1` | `true` | `3 s` | `Telegram + PwaPush` -> `Ntfy` | None |
| `C02` | `C02_SLIPPAGE_CIRCUIT_TRIP` (Realized slippage circuit breaker tripped, `oms_execution_incident_log`) | `P1` | `true` | `3 s` | `Telegram + PwaPush` -> `Ntfy` | None |
| `C05` | `C05_RL_POLICY_ROLLBACK` (Challenger/Champion RL policy rolled back via `/api/v1/rl/rollback/{policy_id}`) | `P1` | `true` | `3 s` | `Telegram + PwaPush` -> `EmailSmtp` | None |
| `C01` | `STALE_BROKER_CAPITAL` (`LiveBrokerAccountState` age `> 30 s`, fail-closed `Opening`/`ScaleIn`) | `P0` | `true` | `0 s` | `Telegram + PwaPush` -> `Ntfy + EmailSmtp` | Every `120 s`, max `10` |
| `C01` | `C01_CAS_LOCKOUT_ACTIVE` (Closing Auction Session lockout active — zero new entries/modifies) | `P1` | `true` | `3 s` | `Telegram + PwaPush` | None |
| `C01` | `C01_BROKER_RATE_LIMIT_80PCT` / `C01_FYERS_STRIKE_WARNING` (broker API rate-limit `>= 80%` — Fyers 3-strike warning) | `P1` | `true` | `5 s` | `Telegram + PwaPush` -> `Ntfy` | None |
| `C03` | `C03_PREMARKET_RISK_PLAN_READY` (`08:45 IST` pre-market `allocatable_margin` & `daily_max_loss` derived cleanly) | `P2` | `false` | `0 s` | `Telegram + PwaPush` | None |
| `C03` | `C03_PREMARKET_RISK_PLAN_FAIL_CLOSED` (`08:45 IST` pre-market derivation failed — live entries hard-blocked) | `P0` | `true` | `0 s` | `Telegram + PwaPush` -> `Ntfy + EmailSmtp` | Every `120 s`, max `10` |
| `C03` | `C03_EXPIRY_ELM_2PCT_NO_SPREAD_BENEFIT` (expiry day `+2%` ELM surcharge active & zero calendar-spread margin benefit) | `P1` | `false` | `10 s` | `Telegram + PwaPush` | None |
| `C10` | `C10_CIRCULAR_STRUCTURAL_SHIFT_STAGED` (18-source autonomous circular watcher staged lot/expiry/STT/eligibility shift) | `P1` | `true` | `5 s` | `Telegram + PwaPush` -> `EmailSmtp` | None |
| `C16` | `C16_TOP20_CONVICTION_SKIP` (candidate skipped outside Top-20 `MIS` rank, `< 7_500 bps` floor, or pre-market budget exhausted) | `P2` | `false` | `30 s` | `Telegram` | None |
| `C13` | `C13_PARQUET_CORRUPT_CHECKSUM`, `C13_COVERAGE_SLA_BREACH`, `DISK_CAP_WARNING` (`< 20%` free of host SSD budget) | `P1` | `false` | `3 s` | `Telegram` -> `EmailSmtp` | None |
| `C14` | `C14_SEARCH_SPACE_SATURATION_MILESTONE` | `P3` | `false` | Digest | `Digest` | None |
| `C15` | `C15_THERMAL_CRITICAL_THROTTLE`, `C15_METAL_DEVICE_RESET` | `P1` | `false` | `3 s` | `Telegram` -> `PwaPush` | None |
| `C16` | `C16_HARD_DD_CAP_TRIGGERED`, `C16_ANTI_TILT_REJECT` | `P1` | `false` | `3 s` | `Telegram + PwaPush` | None |
| `C17` | `C17_AUTOFACTORY_OVERNIGHT_SUMMARY`, `C17_ZERO_WINNERS_REPORT` | `P3` | `false` | Digest | `Digest` -> `EmailSmtp` | None |
| `C18` | `C18_PROMOTION_DOSSIER_READY`, `C18_CERT_EXPIRING_7D`, `C18_AUTO_PROBATION` | `P1` | `false` | `3 s` | `Telegram + PwaPush` -> `EmailSmtp` | None |
| `C19` | `C19_KILL_SWITCH_TRIPPED`, `C19_WATCHDOG_DEADMAN_FIRED`, `C19_KILL_REARM_FAILED` | `P0` | `true` | `0 s` | `Telegram + PwaPush` -> `Ntfy + EmailSmtp` | Every `120 s`, max `10` |
| `C20` | `C20_CHAOS_DRILL_FAILURE` | `P1` | `false` | `3 s` | `Telegram` -> `EmailSmtp` | None |
| `C21` | `C21_PAPER_CONTAMINATION_ATTEMPT` | `P0` | `true` | `0 s` | `Telegram + PwaPush` -> `Ntfy + EmailSmtp` | Every `120 s`, max `10` |
| `C21` | `C21_SEC_44AB_THRESHOLD_80PCT`, `C21_ADVANCE_TAX_DUE_7D`, `C21_CONTRACT_NOTE_DIFF` | `P1` | `false` | `3 s` | `Telegram + EmailSmtp` | None |
| `C22` | `C22_SCREENER_UNIVERSE_CHANGED` (weekly digest diff of tier promotions/demotions & pins) | `P3` | `false` | Digest | `Digest` -> `EmailSmtp` | None |
| `INFRA` | `INFRA_POSTGRES_DOWN`, `INFRA_TRADING_ENGINE_CRASH`, `INFRA_DISK_CRITICAL_5PCT`, `STALE_HOST_SESSION_LOCK` (concurrent second-host boot attempt, `host_session_locks`, `RACE-19`) | `P0` | `true` | `0 s` | `Telegram + PwaPush` -> `Ntfy + EmailSmtp` | Every `120 s`, max `10` |
| `INFRA` | `INFRA_KERNEL_P99_HIGH`, `INFRA_OPENBAO_SEALED` | `P1` | `true` | `3 s` | `Telegram` -> `Ntfy` | None |

#### Exact Secret-Redaction Scrubber Rules (`crates/app-notify/src/scrubber.rs`)
| Pattern ID | Target Secret Class | Exact Regex / Key Rule | Replacement Token |
|---|---|---|---|
| `SCRUB-01` | Bearer / JWT Tokens | `(?i)(bearer\s+)[A-Za-z0-9\-_]+\.[A-Za-z0-9\-_]+\.[A-Za-z0-9\-_]+` | `[REDACTED:JWT]` |
| `SCRUB-02` | OpenBao Root / Service Tokens | `\b(hvs|hvb|hvr|s)\.[A-Za-z0-9]{20,120}\b` | `[REDACTED:OPENBAO_TOKEN]` |
| `SCRUB-03` | Telegram Bot Token | `\bbot[0-9]{8,12}:[A-Za-z0-9_-]{35}\b` | `[REDACTED:TG_BOT_TOKEN]` |
| `SCRUB-04` | Broker API Keys / Secrets / Access Tokens | `(?i)(api_key\|api_secret\|access_token\|enctoken\|client_secret\|webhook_secret\|hmac_secret)\s*[:=]\s*["']?[^\s"',}]{8,}["']?` | `$1=[REDACTED:SECRET]` |
| `SCRUB-05` | TOTP Base32 Seeds | `(?i)(totp_seed\|otp_secret\|base32_seed)\s*[:=]\s*["']?[A-Z2-7=]{16,64}["']?` | `$1=[REDACTED:TOTP_SEED]` |
| `SCRUB-06` | MPIN / PIN / Password Fields | `(?i)(mpin\|pin\|password\|passwd\|smtp_pass)\s*[:=]\s*["']?[^\s"',}]{4,}["']?` | `$1=[REDACTED:CRED]` |
| `SCRUB-07` | Ed25519 / PEM Private Keys | `-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----` | `[REDACTED:PRIVATE_KEY]` |
| `SCRUB-08` | Indian PAN Masking (Non-Tax Alerts) | `\b[A-Z]{5}[0-9]{4}[A-Z]\b` (masked outside explicit `C21` encrypted export logs) | `[REDACTED:PAN]` |

#### Exact Telegram Bot Two-Way Command Specification
- **Transport Auth:** Every inbound webhook request to canonical **`POST /webhooks/v1/telegram`** (plus backward-compatible route alias `POST /api/v1/webhooks/telegram` per [API Design & Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md)) MUST match constant-time equality on HTTP header `X-Telegram-Bot-Api-Secret-Token` (stored in OpenBao `secret/truefill/c12/channels/telegram`) AND both `message.chat.id` and `message.from.id` MUST appear in the operator's numeric `i64` allowlist. Failures drop silently (`HTTP 200` empty body to avoid leaking existence), log a security event in `app-audit`, and emit `C12_UNAUTHORIZED_TELEGRAM_CMD` (`P1`).
- **Commands & Exact Response Format:**

| Command Syntax | Nonce / TOTP Requirement | Target `api-gateway` Endpoint | Exact Callback Response Template |
|---|---|---|---|
| `/status` | Allowlist only (read-only) | `GET /api/v1/system/status` | `[STATUS {MODE}] Kill={ARMED\|TRIPPED} \| Feeds={5/5 OK} \| Regime={name} \| OpenPos={n} \| TS={HH:MM:SS IST}` |
| `/pnl` | Allowlist only (read-only) | `GET /api/v1/portfolio/pnl` | `[PNL {MODE}] Realized={₹x} \| Unrealized={₹y} \| Fees={₹f} \| Net={₹n} \| MarginUsed={m}% \| Cash50:50={r}%` |
| `/positions` | Allowlist only (read-only) | `GET /api/v1/portfolio/positions` | Up to 15 lines: `{InstrumentId} \| Qty={q} \| Avg={₹a} \| LTP={₹l} \| MTM={₹m}` + deep-link if `> 15` |
| `/regime` | Allowlist only (read-only) | `GET /api/v1/regime/current` | `[REGIME] Dominant={name} ({p}%) \| BOCPD_Shock={s}% \| VIX={v} \| GEX={g} \| ActiveStrats={k}` |
| `/approve <req_id> <totp>` | Single-use HMAC nonce (`TTL = 300 s`) + `6-digit` RFC 6238 TOTP | `POST /api/v1/action-center/{req_id}/approve` (forwards to C02 `POST /api/v1/oms/{mode}/approvals/{order_id}/decide` + `tf.oms.approval.cmd.{mode}`) | `[APPROVED] req={req_id} \| order_id={oid} \| status={ACCEPTED\|EXPIRED_ACTION\|TOTP_INVALID}` |
| `/reject <req_id> <reason>` | Single-use HMAC nonce (`TTL = 300 s`) | `POST /api/v1/action-center/{req_id}/reject` (forwards to C02 `POST /api/v1/oms/{mode}/approvals/{order_id}/decide` + `tf.oms.approval.cmd.{mode}`) | `[REJECTED] req={req_id} \| reason={escaped_reason} \| logged_audit_id={aid}` |
| `/kill <scope> <mode>` | **Zero-MFA instant trip** (Allowlist + header secret only; `<scope>` in `GLOBAL\|BROKER:<name>\|SEGMENT:<seg>\|STRATEGY:<id>`, `<mode>` in `HALT_NEW\|CANCEL_ALL\|FLATTEN_ALL`) | `POST /oob-kill/trip` (`api-gateway` isolated non-rate-limited handler -> proxies directly to `http://127.0.0.1:9199/oob-kill/trip` on C19) | `[KILL TRIPPED] scope={scope} \| mode={mode} \| latch_seq={seq} \| open_orders_cancelling={n} \| ts={HH:MM:SS.sss IST}` |

#### Exact Automated Daily & Weekly Digest Card Field Layouts
1. **`09:00 IST` Pre-Market Readiness Card (`P2`):**
   - `trading_date_ist`, `exchange_sessions` (`NSE: 09:15-15:30`, `BSE: 09:15-15:30`, `MCX: 09:00-23:30/23:55`)
   - `broker_auth_matrix`: status per `BrokerId` (`Dhan`, `Zerodha`, `Fyers` -> `OK | DEGRADED | OFFLINE`)
   - `span_and_rules_sync`: SPAN file timestamp, active F&O ban stock list count, today's corporate actions count
   - `margin_and_collateral`: Total Available Margin (`₹`), Cash-to-Collateral Ratio (`%` vs `50%` floor)
   - `live_readiness`: Active C18 Certified Live Strategies count, Pre-Market C06 Regime vector, C19 Kill Latch state (`ARMED`), Lane 3 state (`PAUSED`)
2. **`15:45 IST` End-of-Day Summary Card (`P2`):**
   - `mode_summary`: Separate totals for `LIVE` and `PAPER` (never commingled)
   - `pnl_breakdown`: Gross PnL (`₹`), Statutory Charges + Brokerage (`₹`), Implementation Shortfall / Slippage (`₹`), Net Realized + MTM (`₹`)
   - `risk_posture`: Peak Margin Utilization (`%`), **`08:45 IST` Pre-Market Plan (`allocatable_margin` / `daily_max_loss`) status**, Overnight Carry Positions count (`0` invariant for automated `MIS`), **CAS Lockout Audit (`0` violations)**, **Broker Rate-Limit Peak (`%`, Fyers strikes)**, **Top-20 Conviction Skips count**, EOD 50:50 Cash Ratio (`%`), Max Intraday Drawdown (`%`)
   - `operational_anomalies`: Count of `P0`/`P1` events, broker rejects, ML drift fallbacks, and Lane 2 EOD job queue status
3. **`Sunday 18:00 IST` Weekly Research, Counterfactual & Tax Digest (`P3`):**
   - `c08_counterfactuals`: Top 3 early-exit regrets (`₹`), top 3 skipped-signal opportunities (`₹`), weekly `app-llm` plain-English post-mortem (3 bullets)
   - `c17_autofactory`: Total trials evaluated (`Delta N`), gauntlet survivors count, strategies promoted to `PAPER_SHADOW`, pending C18 Promotion Dossiers
   - `c22_screener`: Tier promotions/demotions summary (`C22_SCREENER_UNIVERSE_CHANGED`, hard-pinned count, estimated daily storage MB)
- `c10_upcoming_30d`: Upcoming exchange holidays, expiry shifts, SEBI circular effective dates
   - `c21_tax_pulse`: FY-to-date STCG/LTCG (`₹`), ICAI F&O Turnover (`₹` & `%` of Sec 44AB limit), next quarterly Advance Tax due date & estimated amount (`₹`)

#### Exact Alertmanager Webhook Mapping Contract (`POST /internal/alerts/alertmanager`)
```json
{
  "version": "4",
  "status": "firing",
  "alerts": [
    {
      "status": "firing",
      "fingerprint": "9f86d081884c7d65",
      "labels": {
        "alertname": "TrueFillPostgresDown",
        "severity": "critical",
        "service": "postgres"
      },
      "annotations": {
        "summary": "PostgreSQL 17 unreachable for > 15s",
        "description": "pg_up == 0 on primary container"
      },
      "startsAt": "2026-11-12T04:10:02Z"
    }
  ]
}
```
Deterministic mapping: `labels.severity == "critical"` -> `Severity::P0Critical` (`bypass_quiet_hours = true`); `"warning"` -> `Severity::P1Actionable` (`bypass_quiet_hours = true` if `service` in `["trading-engine","market-ingestor","openbao","postgres"]`); `"info"` -> `Severity::P3ResearchDigest`. `group_key` is set to `alertmanager:{fingerprint}` so repeated webhook evaluations coalesce cleanly.

### 6.3 Exact PostgreSQL 17 DDL, Valkey Keys & NATS Subjects

```sql
CREATE TABLE notifications (
    notif_id            UUID PRIMARY KEY,
    event_code          TEXT NOT NULL,
    source_component    TEXT NOT NULL,
    severity            SMALLINT NOT NULL CHECK (severity IN (0, 1, 2, 3)),
    group_key           TEXT,
    bypass_quiet_hours  BOOLEAN NOT NULL DEFAULT FALSE,
    title_redacted      TEXT NOT NULL,
    body_md_redacted    TEXT NOT NULL,
    linked_entity_type  TEXT,
    linked_entity_id    TEXT,
    deep_link_path      TEXT,
    state               TEXT NOT NULL CHECK (state IN (
                          'PENDING','COALESCING','DISPATCHED','ESCALATING',
                          'ACKED','SUPPRESSED_QUIET','FAILED_EXHAUSTED'
                        )),
    coalesced_count     INT NOT NULL DEFAULT 1 CHECK (coalesced_count >= 1),
    escalation_repeats  SMALLINT NOT NULL DEFAULT 0 CHECK (escalation_repeats >= 0),
    next_escalation_at  TIMESTAMPTZ,
    acked_at            TIMESTAMPTZ,
    acked_by            TEXT,
    emitted_at          TIMESTAMPTZ NOT NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_notifications_active_p0
    ON notifications (next_escalation_at ASC)
    WHERE severity = 0 AND state = 'ESCALATING';

CREATE INDEX idx_notifications_recent
    ON notifications (created_at DESC, severity ASC);

CREATE TABLE notification_deliveries (
    delivery_id         UUID PRIMARY KEY,
    notif_id            UUID NOT NULL REFERENCES notifications(notif_id) ON DELETE CASCADE,
    channel             TEXT NOT NULL CHECK (channel IN (
                          'TELEGRAM','PWA_PUSH','NTFY','EMAIL_SMTP','DISCORD','SLACK','OUTBOUND_WEBHOOK'
                        )),
    attempt             SMALLINT NOT NULL CHECK (attempt >= 1),
    is_failover         BOOLEAN NOT NULL DEFAULT FALSE,
    status              TEXT NOT NULL CHECK (status IN ('SENT','TIMEOUT','RATE_LIMITED','HTTP_ERROR','PERMANENT_FAIL')),
    provider_msg_id     TEXT,
    latency_ms          INT NOT NULL CHECK (latency_ms >= 0),
    error_redacted      TEXT,
    sent_at             TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_notif_deliveries_notif ON notification_deliveries (notif_id, sent_at DESC);

CREATE TABLE notification_routes (
    route_id            UUID PRIMARY KEY,
    severity            SMALLINT NOT NULL CHECK (severity IN (0, 1, 2, 3)),
    event_code_pattern  TEXT NOT NULL DEFAULT '*',
    primary_channels    TEXT[] NOT NULL CHECK (array_length(primary_channels, 1) >= 1),
    backup_channels     TEXT[] NOT NULL DEFAULT '{}',
    enabled             BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (severity, event_code_pattern)
);

CREATE TABLE notification_nonces (
    nonce_id            UUID PRIMARY KEY,
    action_type         TEXT NOT NULL CHECK (action_type IN ('APPROVE','REJECT')),
    target_request_id   UUID NOT NULL,
    hmac_digest         BYTEA NOT NULL,
    expires_at          TIMESTAMPTZ NOT NULL,
    consumed_at         TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_notif_nonces_expiry ON notification_nonces (expires_at) WHERE consumed_at IS NULL;

CREATE TABLE notification_digest_buffer (
    buffer_id           UUID PRIMARY KEY,
    digest_bucket       TEXT NOT NULL CHECK (digest_bucket IN ('MORNING_DEFERRED','WEEKLY_DIGEST')),
    notif_id            UUID NOT NULL REFERENCES notifications(notif_id) ON DELETE CASCADE,
    flushed_at          TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

| Transport | Subject / Key / Vault Path | Purpose & Retention |
|---|---|---|
| NATS JetStream | `tf.alerts.emit.{p0\|p1\|p2\|p3}` | Durable ingest stream for all components `C01`–`C21` (WorkQueue/Limits retention `7d`) |
| NATS Core | `tf.alerts.ack` | Broadcasts operator `ACK` across UI, Telegram, and escalation timer immediately (`0 ms` conflation bypass) |
| NATS Core | `tf.kill.latch` | Subscribed directly by C12's in-memory `P0` fast listener (zero PostgreSQL queue dependency) |
| NATS JetStream | `tf.rules.circular.radar`, `tf.ml.drift.alert`, `tf.compute.telemetry`, `tf.risk.events` | Domain alert feeds normalized into canonical `AlertEnvelope` (`P0`/`P1`/`P2`) |
| Valkey 8 | `tf:notify:coalesce:{group_key}` | Accumulates burst events during `3s`/`8s` coalesce window (`TTL = 30 s`) |
| Valkey 8 | `tf:notify:rate:{channel}` | Token bucket enforcing per-channel rate cap (`TTL = 60 s`) |
| Valkey 8 | `tf:notify:nonce:{nonce_id}` | Fast O(1) replay guard paired with Postgres `notification_nonces` (`TTL = 300 s`) |
| OpenBao KV v2 | `secret/truefill/c12/channels/{channel_id}` (API: `secret/data/truefill/c12/channels/{channel_id}`) | Per-channel credentials (`telegram`, `pwa_vapid`, `ntfy`, `email_smtp`, `discord`, `slack`, `outbound_webhook`); `1 h` lease refresh |
| OpenBao KV v2 | `secret/truefill/c19/emergency_token` (API: `secret/data/truefill/c19/emergency_token`) | Read-only 256-bit bearer token used by `api-gateway`'s `/oob-kill/trip` handler to dial `127.0.0.1:9199/oob-kill/trip` |

### 6.4 Exact Internal & Cross-Component Interfaces
- **OpenAPI 3.1 Endpoints (`services/api-gateway`):**
  - `GET /api/v1/notifications?severity={0..3}&unacked_only={bool}&limit={1..100}`
  - `POST /api/v1/notifications/{notif_id}/ack` (publishes `tf.alerts.ack`, halts P0 repeat loop)
  - `POST /api/v1/notifications/push-subscriptions` (registers browser Web Push VAPID endpoint)
  - `POST /api/v1/notifications/test-failover` (dry-run synthetic failover verification across configured channels)
  - `POST /webhooks/v1/telegram` (canonical Caddy-routed 2-way Telegram webhook receiver; backward-compatible alias `POST /api/v1/webhooks/telegram` routes identically; dispatches `/kill` directly to `/oob-kill/trip`)
  - `POST /oob-kill/trip` (shared isolated non-rate-limited OOB kill proxy used by both C12 Telegram `/kill` and UI Sticky Header -> `http://127.0.0.1:9199/oob-kill/trip`)
  - `POST /internal/alerts/alertmanager` (loopback/Docker-network Alertmanager ingress)

### 6.5 Cross-Cluster Integration & Handshake Matrix
| Direction | Peer Component | Exact Protocol / Key / Subject / Endpoint Handshake | Contract Guarantee & Failure-Propagation Behavior |
|---|---|---|---|
| **Upstream Producer** | [C19 Kill Switch](C19_failsafe_kill_switch.md) | Core NATS `tf.kill.latch` + JetStream `tf.alerts.emit.p0` | C12's in-memory P0 fast listener bypasses Postgres and quiet hours, firing primary (`< 2 s`) and parallel backup (`< 5 s`) even during total DB outage; repeats every `30 s`–`120 s` until `tf.alerts.ack`. |
| **Upstream Producer** | [C01](C01_broker_gateway_market_data.md)–[C18](C18_lifecycle_broker_approval_gates.md), [C20](C20_chaos_verification_harness.md), [C21](C21_indian_itr_tax_accounting.md), [C22](C22_autonomous_instrument_screener.md), Infra | JetStream `tf.alerts.emit.{p0\|p1\|p2\|p3}`, `tf.rules.circular.radar`, `tf.ml.drift.alert`, `tf.compute.telemetry`, `tf.screener.universe.updated`, `POST /internal/alerts/alertmanager` | Mandatory `SecretScrubber` (`RedactedText`) runs before Postgres write or HTTP send; `P1`/`P2` coalesce via `tf:notify:coalesce:{group_key}`; `P3` buffers into `09:00` / `15:45` / Sunday `18:00 IST` digests. |
| **Upstream Reference** | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | `C10Calendar::active_session_state(now)` + `tf.rules.session.transition` | Per-exchange quiet hours gate `P2`/`P3` (keeping MCX active until `MCX_CLOSE+15m` while muting NSE); if C10 is unreachable, fails open for `P0`/`P1` and holds `P2`/`P3` in `notification_digest_buffer`. |
| **Bidirectional Control** | [C19 Kill Switch](C19_failsafe_kill_switch.md) & [UI Cockpit](UI_operator_command_center.md) | Telegram `/kill <scope> <mode>` -> `api-gateway` `POST /oob-kill/trip` -> `127.0.0.1:9199/oob-kill/trip` (Bearer `secret/truefill/c19/emergency_token`) | Shares the identical isolated non-rate-limited OOB kill path with UI; zero TOTP required to trip; unauthorized Telegram sender drops silently (`HTTP 200`), logs `app-audit`, and emits `C12_UNAUTHORIZED_TELEGRAM_CMD` (`P1`). |
| **Bidirectional Control** | [C02 OMS](C02_oms_l5_simulator.md) & [C18 Gates](C18_lifecycle_broker_approval_gates.md) | Telegram `/approve <id> <totp>` & `/reject <id> <reason>` -> `POST /api/v1/action-center/{id}/{approve\|reject}` -> `C02` `/api/v1/oms/{mode}/approvals/{order_id}/decide` | Enforces single-use `300 s` HMAC nonce (`tf:notify:nonce:{nonce_id}` + `notification_nonces`) and RFC 6238 TOTP; expired or replayed nonces return `EXPIRED_ACTION` / `NONCE_ALREADY_CONSUMED` with zero OMS mutation. |
| **Downstream Sync** | [UI Cockpit](UI_operator_command_center.md) & [C11 Jobs](C11_resumable_job_workflow_engine.md) | Core NATS `tf.alerts.ack` (UI `0 ms` bypass) + C11 Lane 1 durable retry for failed non-P0/backup deliveries | Any Telegram or UI `ACK` clears active P0 sirens across all connected devices in `< 500 ms` and halts the repeat timer; channel HTTP timeouts (`3000 ms`) fail over immediately in parallel while C11 retries primary delivery. |
| **Verification Gate** | [C20 Chaos Harness](C20_chaos_verification_harness.md) | Loopback mock Telegram/ntfy/SMTP servers using ephemeral `secret/truefill/c12/channels/{channel_id}` in Drills 01, 02, 06, 07, 08, 09, 10, 11, 13, 14 | Proves `< 2 s` P0 direct-fire during `60 s` Postgres pause (Drill 10), `0` secret leakage, exact P0 delivery on tampered C18 cert (Drill 07), watchdog fire (Drill 06), `Fyers(3)` auth failure (Drill 11), `STALE_HOST_SESSION_LOCK` + `STALE_BROKER_CAPITAL` `P0` (Drill 13), and `DISK_CAP_WARNING` `P1` under host SSD cap (Drill 14). |

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

- **Execution Plan & Beads:** [P1 — C10 Rules & C11 / C12 Spine](../implementation_plan/phase1/P1_f2_f3_c11_jobs_and_c12_alerts.md) (`tf-p1-f3`), [C10 / C11 / C12 / C13 Sub-Spec](subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md), and [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md).

#### Exact Rust File Tree & Helper Module Alignment (`crates/app-notify`, `services/event-worker`, `services/api-gateway`)
```text
crates/app-notify/                          # Scaffold crate extended in-place (#![forbid(unsafe_code)])
├── Cargo.toml                              # Inherits [lints] workspace = true
└── src/
    ├── lib.rs                              # Re-exports canonical helpers: redacted, p0_direct, failover, telegram_2way
    ├── catalog.rs                          # Canonical C01-C21 + Alertmanager Severity & EventRouteDefault map
    ├── redacted.rs                         # Alias module -> scrubber.rs: compile-time RedactedText + 8-class SecretScrubber
    ├── scrubber.rs                         # SCRUB-01..08 regex/entropy rules + 12-canary boot self-test (PRE-C12-04)
    ├── p0_direct.rs                        # In-memory P0 direct-fire listener (NATS Core tf.kill.latch + tf.alerts.emit.p0)
    ├── failover.rs                         # Parallel primary (3000 ms) -> backup (5000 ms) cascade + 120 s escalation loop
    ├── coalescer.rs                        # group_key sliding window (0s/3s/8s/digest) over Valkey + in-memory ring
    ├── dispatcher.rs                       # Orchestrates p0_direct, failover, coalescer, C10 quiet-hours gate, C11 Lane 1 handoff
    ├── digests.rs                          # 09:00 IST Pre-Market, 15:45 IST EOD & Sunday 18:00 IST Weekly card formatters
    ├── telegram_2way.rs                    # Constant-time secret check, numeric allowlist, 300 s HMAC nonce, command router
    └── channels/
        ├── mod.rs                          # ChannelSender trait & ProviderDeliveryReceipt / ChannelError (thiserror 2.0)
        ├── telegram.rs                     # reqwest 0.13 Telegram Bot API client via Envoy allowlist (api.telegram.org)
        ├── pwa.rs                          # Web Push VAPID sender backed by ui_push_subscriptions
        ├── ntfy.rs                         # reqwest 0.13 ntfy/Pushover backup sender via Envoy allowlist (ntfy.sh)
        ├── email.rs                        # TLS SMTP failover sender (credentials zeroized via SecretString)
        └── webhooks.rs                     # Discord, Slack & HMAC-signed OutboundWebhook senders
services/event-worker/src/notify_loop.rs    # tf-event-worker runtime: JetStream TF_JOBS_ALERTS consumer + P0 fast path
services/api-gateway/src/routes/notify.rs   # tf-api-gateway Axum 0.8 + utoipa 6.0 routes (/api/v1/notifications/*, /webhooks/v1/telegram)
crates/app-migrations/src/m0010_tf_c11_jobs_and_c12_alerts.rs  # Reversible SeaORM 2.0 migration for 5 C12 tables
```

#### Exact Pinned Crates (`rust-app-scaffold v1.2.3` + `deny.toml` Compliant)
| Dependency | Version | Purpose in C12 |
|---|---|---|
| `reqwest` (`rustls`) | `0.13` | HTTP/2 TLS dispatch to `api.telegram.org`, `ntfy.sh`, Discord, Slack, and outbound webhooks strictly through `TF_EGRESS_PROXY_URL` |
| `axum` + `utoipa` + `utoipa-axum` | `0.8` / `6.0` / `0.3` | OpenAPI 3.1 route handlers + `--dump-openapi` powering `make contracts` (`ui/src/api/schema.d.ts`) |
| `hmac` + `sha2` + `subtle` | `0.13` / `0.11` / `2.6` | Constant-time `X-Telegram-Bot-Api-Secret-Token` validation and single-use `300 s` `/approve`/`/reject` HMAC nonces |
| `async-nats` + `deadpool-redis` | `0.53` / `0.23` | Core NATS `tf.kill.latch` / `tf.alerts.ack`, JetStream `TF_JOBS_ALERTS` (`DiscardNew`), dual Valkey safety/cache pools |
| `sea-orm` + `sea-orm-migration` | `2.0` | Reversible `m0010_tf_c11_jobs_and_c12_alerts.rs` persistence for `notifications` and `notification_deliveries` |
| `zeroize` + `thiserror` + `tracing` | `1.9` / `2.0` / `0.1` | `SecretString` memory zeroization on channel tokens, closed `ChannelError` enum, structured telemetry spans |

#### Scaffold v1.2.3 Reuse Anchors, Network Wiring & Route Reconciliation
- **Migrations Anchor (`crates/app-migrations/src/lib.rs`):** Registers `m0010_tf_c11_jobs_and_c12_alerts.rs` inside `// FACTORY_ANCHOR:migration_mods` and `// FACTORY_ANCHOR:migration_list`, passing `make check-migrations` (`up -> down -> up` round-trip).
- **Ingress & Egress Configs:**
  - `infra/ingress/Caddyfile` (`truefill-ingress` on `:80/:443` under `compose.prod.yaml --profile tailnet`) maps Priority 1 `handle /oob-kill/trip` (`Cache-Control: no-store`, `flush_interval -1`, zero rate limit) and Priority 3 `handle /webhooks/v1/*` + `handle /api/v1/*` to `truefill-api-gateway:3000`, while blocking `/internal/alerts/alertmanager` from external edge exposure.
  - `infra/egress/envoy.yaml` (`truefill-egress` `:3128`) allowlists `api.telegram.org` and `ntfy.sh` (`443` TLS only), denying all unregistered outbound hosts (`HTTP 403` + `tf_egress_denied_total`).
- **Dual Valkey Pool Boundary ([Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md)):** Replay-protection nonces (`tf:notify:nonce:*`) live exclusively in `truefill-redis-safety` (`256 MiB`, **`noeviction`** + AOF `everysec`) so memory pressure can never evict an active nonce, while coalescing and rate buckets (`tf:notify:coalesce:*`, `tf:notify:rate:*`) live in `truefill-redis-cache` (`1_792 MiB`, `allkeys-lru`).
- **API Contract & Route Alias Reconciliation ([API Design & Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md)):** Canonical Telegram ingress is **`POST /webhooks/v1/telegram`** (matching `infra/ingress/Caddyfile`), with **`POST /api/v1/webhooks/telegram`** mounted as a thin zero-logic compatibility alias pointing to the identical handler. All endpoints emit RFC 7807 `application/problem+json` responses sanitized through `RedactedText` and enforce `RL_WEBHOOK_INBOUND` (`30 req/min` per source) except `/kill` -> `POST /oob-kill/trip` (`RL_OOB_BYPASS`, unlimited).
- **C11 Recurring Schedules ([Async Eventing & Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md)):** `JOB_C12_PREMARKET_GREENLIGHT_CARD` (`NSE_OPEN-15m` = `09:00 IST`), `DAG_EOD_SUMMARY_AUDIT_AND_TAX` (`NSE_CLOSE+15m` = `15:45 IST`), `JOB_WEEKLY_CALIBRATION_AND_DIGESTS` (`FIXED_IST(18:00)` Sunday), and `JOB_QUARTERLY_ADVANCE_TAX_REMINDER`.

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 End-to-End Alert Routing, Secret Redaction, Coalescing & Failover Pipeline
```mermaid
flowchart TB
  SRC["Components C01-C21\n+ Alertmanager Infra"] --> SCRUB["Mandatory SecretScrubber\n(RedactedText Newtype Gate)"]
  SCRUB --> SEV{"Severity Router\n(P0 | P1 | P2 | P3)"}

  SEV -->|"P0 Critical\n(0s Coalesce)"| FAST["In-Memory P0 Direct-Fire\n(Bypasses DB Queue & Quiet Hours)"]
  FAST --> P0_CH1["Primary: Telegram + PWA Push\n(3000ms Timeout)"]
  P0_CH1 -->|"Timeout / 5xx"| P0_CH2["Parallel Backup Failover\n(ntfy + Email SMTP)"]
  FAST -. "async durable log" .-> DB["Postgres 17 + app-audit\n+ 120s Escalation Timer (Max 10)"]

  SEV -->|"P1 / P2 / P3"| QH{"C10 Quiet Hours?\n(Exchange Session Check)"}
  QH -->|"Suppressed P2/P3"| DIG["Digest Buffer\n(Next Morning / Sunday 18:00 IST)"]
  QH -->|"Active / P1 Bypass"| COA["group_key Coalescer\n(P1: 3s | P2: 8s | P3: Digest)"]
  COA --> CH1["Primary Channel Dispatch"]
  CH1 -->|"Error"| C11["C11 Lane 1 Durable Retry\n+ Backup Channel"]
  CH1 --> DB
  DIG --> DB

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef p0 fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef log fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class SRC in
  class SCRUB,SEV,QH,COA gate
  class FAST,P0_CH1,P0_CH2 p0
  class CH1,C11 ok
  class DIG,DB log
```

### 7.2 P0 Escalation, Parallel Failover & Operator ACK Sequence
```mermaid
sequenceDiagram
  autonumber
  participant C19 as C19 Kill Switch
  participant C12 as C12 Direct-Fire Engine
  participant TG as Telegram Bot API
  participant BK as Backup (ntfy + Email)
  participant UI as PWA UI & Audit DB
  participant OP as Solo Operator

  C19->>C12: Publish tf.kill.latch + tf.alerts.emit.p0
  par Immediate Direct-Fire
    C12->>TG: Send P0 Alert (timeout=3000ms)
    C12->>UI: Push P0 Alert + Audio Siren
  and Async Persistence
    C12->>UI: Persist notification + app-audit row
  end
  alt Telegram Fails or Exceeds 3000ms
    C12->>BK: Immediate Parallel Failover (ntfy + Email)
    BK-->>OP: Emergency Alert Delivered (< 5s total)
  else Telegram Succeeds
    TG-->>OP: High-Priority P0 Card + ACK Button (< 2s)
  end
  loop Every 120s Until ACK (Max 10 Repeats)
    C12->>TG: Re-escalate P0 ([REPEAT k/10] Unacknowledged!)
    C12->>BK: Re-escalate P0 on Backup Channels
  end
  OP->>C12: Tap ACK (Telegram or PWA UI)
  C12->>UI: Publish tf.alerts.ack, cancel timer, log ACK audit
```

### 7.3 Authenticated Two-Way Telegram Command Flow
```mermaid
flowchart LR
  TG_IN["Telegram Webhook POST\n(Header Secret + Numeric IDs)"] --> AUTH{"Constant-Time Secret &\nNumeric chat_id/user_id Check"}
  AUTH -->|"Mismatch"| DROP["Drop Silently (HTTP 200)\nLog app-audit + Emit P1 Warning"]
  AUTH -->|"Allowed"| CMD{"Command Classifier"}
  CMD -->|"/status /pnl\n/positions /regime"| RO["Read-Only api-gateway Query\n(Formatted Monospace Card)"]
  CMD -->|"/approve /reject"| NONCE{"Verify HMAC Nonce (<= 300s)\n& Single-Use DB Consume"}
  NONCE -->|"Expired / Used"| EXP["Reply EXPIRED_ACTION\n(Zero Mutation)"]
  NONCE -->|"Valid"| TOTP["Forward to api-gateway\nVerify RFC 6238 TOTP & C18/C02"]
  CMD -->|"/kill scope mode"| OOB["Shared OOB POST /oob-kill/trip\n-> 127.0.0.1:9199/oob-kill/trip\n(Zero-MFA Instant C19 Latch)"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef log fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class TG_IN in
  class AUTH,CMD,NONCE gate
  class RO,TOTP ok
  class DROP,OOB err
  class EXP log
```

### 7.4 State Transition Guard Table
| From State | Event / Trigger | Exact Guard Condition | Target State | Emitted Side Effects & Audit |
|---|---|---|---|---|
| `PENDING` | Ingested (`P0`) | `severity == P0Critical` AND `RedactedText` verified | `ESCALATING` | Direct-fire primary; schedule `next_escalation_at = NOW() + 120s` |
| `PENDING` | Ingested (`P1`/`P2`) | Quiet hours inactive OR `bypass_quiet_hours == true` | `COALESCING` | Insert into `tf:notify:coalesce:{group_key}` (`3s` or `8s`) |
| `PENDING` | Ingested (`P2`/`P3`) | C10 quiet hours active AND `bypass_quiet_hours == false` (or `P3`) | `SUPPRESSED_QUIET` | Insert into `notification_digest_buffer` for next scheduled card |
| `COALESCING` | Window timer fires or count `== 50` | Coalesced group count `>= 1` | `DISPATCHED` | Format single summary card; send primary (failover on error); log delivery |
| `ESCALATING` | Escalation timer ticks | `acked_at IS NULL` AND `escalation_repeats < 10` | `ESCALATING` | Increment `escalation_repeats`; re-send across all P0 channels |
| `ESCALATING` | Escalation cap reached | `acked_at IS NULL` AND `escalation_repeats == 10` | `FAILED_EXHAUSTED` | Log `ESCALATION_EXHAUSTED` in `app-audit`; pin red unacked banner in UI |
| `ESCALATING` / `DISPATCHED` | Operator `ACK` | Authenticated operator ID verified | `ACKED` | Set `acked_at = NOW()`; publish `tf.alerts.ack`; stop repeat loop |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Exhaustive Edge-Case & Failure-Mode Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C12-01` | **Unauthorized Telegram user sends `/kill` or `/approve`** | `chat_id` or `user_id` absent from numeric allowlist, OR invalid `X-Telegram-Bot-Api-Secret-Token` | Drop command silently (return empty `HTTP 200`), record sender metadata in `app-audit`, and emit `C12_UNAUTHORIZED_TELEGRAM_CMD` (`P1`) to real operator. | Automatic; zero unauthorized mutations; operator rotates webhook secret if spoofed. |
| `EC-C12-02` | **Telegram API outage or 5xx during live market crash** | Primary HTTP call times out at `3000 ms` or returns `HTTP 5xx` | Immediately fire parallel failover to `ntfy` + `EmailSmtp` + `PwaPush` (completing in `< 5 s` total) and enqueue C11 Lane 1 retry for Telegram. | Automatic failover; primary self-heals on next healthy probe. |
| `EC-C12-03` | **Flapping broker WebSocket emits 100 reconnect alerts in 2 minutes** | Matching `group_key = "ws_reconnect:{broker_id}"` hits coalescer and `max_events_per_group` (`50`) | Coalesce into one summary card: *"Broker X reconnected 50 times in 42s (currently DEGRADED)"* and apply per-key cooldown (`30 s`) for repeated non-P0 flaps. | Automatic; completely eliminates notification storms. |
| `EC-C12-04` | **Operator taps stale Telegram `/approve` button 10 minutes later** | `NOW() > notification_nonces.expires_at` (`300 s` TTL exceeded) | Reject cleanly without calling OMS; reply `[EXPIRED_ACTION] Request expired at HH:MM:SS IST` with current request state. | Operator inspects fresh status in UI Action Center if still desired. |
| `EC-C12-05` | **Network retry or attacker replays a previously accepted `/approve` webhook** | `UPDATE notification_nonces SET consumed_at = NOW() WHERE nonce_id = $1 AND consumed_at IS NULL` affects `0` rows | Reject immediately with `NONCE_ALREADY_CONSUMED` and record replay attempt in `app-audit`. | Automatic; zero duplicate order approvals. |
| `EC-C12-06` | **Broker SDK error trace accidentally includes API secret or TOTP seed** | `SecretScrubber` runs unconditionally inside `AlertEnvelope` constructor prior to serialization | Replace matched token with `[REDACTED:*]` placeholder before Postgres write or HTTP dispatch. | Automatic; verified by boot canary self-test (`PRE-C12-04`). |
| `EC-C12-07` | **Trading host loses external internet completely** | All outbound channel HTTP/SMTP requests fail with DNS/connect error | Buffer notifications locally in Postgres (`c12.offline.buffer_max_rows = 10000`, dropping `P3` first if full); on reconnect deliver with `[DELAYED from HH:MM IST]` prefix. | Independent local C19 Watchdog protects open broker orders; alerts flush automatically upon reconnect. |
| `EC-C12-08` | **PostgreSQL 17 is restarting or locked when C19 trips Kill Switch** | `tf.kill.latch` arrives on NATS Core while DB pool returns timeout/error | P0 direct-fire worker dispatches Telegram + backup channels straight from memory *first*, buffering the audit row in memory until Postgres returns (`<= 5 min` retry). | Automatic; zero dependency on DB availability for P0 safety alerts. |
| `EC-C12-09` | **Telegram returns `HTTP 429 Too Many Requests` with `retry_after`** | HTTP `429` status + JSON `parameters.retry_after` header | Pause non-P0 Telegram sends for exact `retry_after` seconds via Valkey token bucket; route `P0`/`P1` immediately over backup channels (`ntfy`/`PwaPush`). | Automatic backoff; resumes Telegram once window clears. |
| `EC-C12-10` | **Long trade or error summary exceeds Telegram's `4096`-character limit** | UTF-8 character count `> c12.telegram.max_message_chars` (`3900`) | Truncate cleanly on UTF-8 char boundary, append `\n... [TRUNCATED — View full detail: <deep_link>]`, and send without HTTP `400`. | Automatic; full redacted body remains viewable in PWA Notification Center. |
| `EC-C12-11` | **Broker rejection string contains raw Markdown/HTML characters (`_`, `*`, `<script>`)** | Unescaped user/broker text inside alert fields | Strictly escape all dynamic values for Telegram `HTML` parse mode (`&`, `<`, `>`) and sanitize in React UI; never interpolate raw strings as formatting markup. | Automatic; prevents parse failures (`HTTP 400`) and XSS. |
| `EC-C12-12` | **Operator sleeps through or misses all 10 `P0` escalation repeats (`20 min`)** | `escalation_repeats == 10` with `acked_at IS NULL` | Transition notification to `FAILED_EXHAUSTED`, send one final summary email noting escalation capped, and keep a persistent crimson unacknowledged banner pinned in the UI header. | Operator reviews incident and explicitly clicks `ACK` in UI. |
| `EC-C12-13` | **MCX evening session is active (`21:00 IST`) after NSE closed at `15:30 IST`** | C10 query returns `nse_open = false, mcx_open = true` | Quiet-hours gate evaluates active session *for the event's exchange*: MCX fills (`P2`) deliver immediately while NSE research digests remain buffered. | Automatic via per-exchange C10 session check. |
| `EC-C12-14` | **Mobile PWA Push subscription token expires (`HTTP 410 Gone`)** | Web Push service responds with `410` or `404` | Automatically deactivate stale subscription row in Postgres, fall back to Telegram, and prompt operator to re-enable Push on next PWA open. | Self-cleaning; operator taps "Re-enable Push" once in PWA settings. |
| `EC-C12-15` | **Prometheus Alertmanager sends repeated firing webhooks every `30 s`** | Identical `alert.fingerprint` already active in `notifications` | Deduplicate into existing `group_key = alertmanager:{fingerprint}` row (`coalesced_count++`) without re-spamming; emit single `RESOLVED` update when `status == "resolved"`. | Automatic deduplication. |
| `EC-C12-16` | **Operator sends Telegram `/kill` while `api-gateway` normal routes are saturated** | High latency on regular API thread pool | Telegram webhook inspects command prefix `/kill` before general routing and dispatches directly onto `api-gateway`'s isolated non-rate-limited `/oob-kill/trip` handler proxying to `127.0.0.1:9199/oob-kill/trip` (`C19`). | Executes C19 kill latch in `< 100 ms` regardless of analytics load. |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds
Exact mapping to [Concurrency, Race Conditions & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) and [Performance & Data Integrity Engineering](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md):

| Canonical ID | Exact Race / Continuity Scenario | C12 Mechanism & Quantitative Bound | Verification Proof |
|---|---|---|---|
| **`RACE-05`** | C19 Kill Switch tripped microseconds while a live order is in flight on wire | Core NATS `tf.kill.latch` triggers C12 in-memory P0 direct-fire (`< 2.0 s` primary, `< 5.0 s` failover) and overrides escalation cadence to `30 s` floor on residual flatten positions until operator `ACK`. | C19 flatten + C12 escalation suite |
| **`RACE-07`** | `trading-engine` hangs (`SIGSTOP` / deadlock) while `tf-watchdog` cancels working broker orders | Standalone `tf-watchdog` emits `C19_WATCHDOG_DEADMAN_FIRED` (`P0`) straight onto NATS + direct-fire path without depending on `trading-engine` liveness; `0` false alerts on `ENGINE_STATE_SHUTDOWN_CLEAN (3)`. | [C20 Drill 06](C20_chaos_verification_harness.md) |
| **`RACE-08`** | Valkey vs PostgreSQL split-brain on C19 boot (`9`-cell quorum truth table) | All `8` non-clear quorum cells emit `P0`/`P1` divergence alert via C12 direct-fire path even when `truefill-db` or `truefill-redis-safety` is unreachable (`cells 6–9`). | C19 9-cell quorum integration test |
| **`RACE-15`** | Midnight / IST boundary & US-DST MCX `23:30` vs `23:55 IST` session shift | Quiet-hours filter queries C10 `active_session_state(now)` per exchange using UTC nanoseconds + dynamic `America/New_York` offset: MCX `P2` fills deliver until `MCX_CLOSE+15m` while NSE digests hold cleanly. | C10 `2020–2030` US-DST fixture suite |
| **`RACE-16`** | PostgreSQL `60 s` live outage during active market trading (`1,000 ticks/s`) | C12's `p0_direct` listener consumes `tf.kill.latch` and `tf.alerts.emit.p0` directly from memory without touching `truefill-db`, delivering `INFRA_POSTGRES_DOWN` (`P0`) in **`< 2.0 s`** and buffering the audit row in RAM (`<= 10,000` rows, `P0`/`P1` never dropped) for idempotent DB backfill upon recovery. | [C20 Drill 10](C20_chaos_verification_harness.md) |
| **Continuity Proof (Cross-Device ACK & Offline Buffer)** | Operator taps `ACK` on Telegram mobile while desktop PWA siren rings, or ISP drops completely | `tf.alerts.ack` bypasses UI `150 ms` WS conflation (`0 ms` delay) and silences all tabs within `< 500 ms`; total internet loss buffers up to `10,000` rows locally (evicting `P3` first) and replays with `[DELAYED from HH:MM IST]` prefix on restore. | RFC-C12-02 + offline buffer chaos test |
| **Integrity & Throughput Bounds** | High-volume alert burst, secret safety, and JetStream backpressure | `P0` emit-to-send **`< 2,000 ms` p99** under `200 P2/s` background load; primary-to-backup failover **`< 5,000 ms`**; unauthorized webhook drop **`< 10 ms` p99** at `1,000 req/s`; `TF_JOBS_ALERTS` (`DiscardNew`, `2 GiB`) triggers `P0` at `85%` fill; **`0`** leaked secrets (`ARCH-10` compile-time `RedactedText` + 12-canary boot self-test). | Synthetic probe + `ARCH-10` + canary fuzz |

---

## 9. ADRs & RFCs

### 9.1 Architecture Decision Records

#### `ADR-C12-01` — Dual-Path P0 Direct-Fire Bypass + Durable C11 Failover Queue
- **Status:** Accepted (Pending User Review)
- **Context:** A purely database-polled notification queue fails during the exact emergencies where alerts matter most (PostgreSQL lock contention, disk-full WAL stall, or container restart).
- **Decision:** Route `P0` alerts over an in-memory async direct-fire path triggered straight from NATS Core (`tf.kill.latch`, `tf.alerts.emit.p0`) *in parallel* with durable PostgreSQL persistence and C11 Lane 1 retry tracking.
- **Alternatives Considered:** Postgres-only outbox poller (rejected: breaks when Postgres is the failing component); fire-and-forget without persistence (rejected: loses audit trail and 120s escalation loop).
- **Consequences:** Sub-2-second `P0` delivery even under total Postgres unavailability, paired with full auditability once DB writes succeed.

#### `ADR-C12-02` — Numeric Allowlist + Single-Use Nonce + Existing `api-gateway` Gates for Two-Way Controls
- **Status:** Accepted (Pending User Review)
- **Context:** Adding chat-bot action buttons often leads teams to bypass core authentication or build duplicate execution logic inside webhook handlers, creating dangerous backdoors.
- **Decision:** Bind Telegram 2-way webhooks exclusively to numeric `chat_id` + `user_id` allowlists plus constant-time `X-Telegram-Bot-Api-Secret-Token` validation, enforce `300 s` single-use HMAC nonces on `/approve` and `/reject`, and forward every command to `api-gateway`'s standard authenticated endpoints (requiring RFC 6238 TOTP for `/approve`, while keeping `/kill` zero-MFA instant per `ADR-C19-01`).
- **Alternatives Considered:** Username-based allowlist (rejected: Telegram usernames can be changed or reassigned); separate Telegram-only OMS executor (rejected: splits security invariants).
- **Consequences:** Ergonomic mobile supervision with zero weakening of C18/C19 governance boundaries.

#### `ADR-C12-03` — Compile-Time Enforced `RedactedText` Newtype Pre-Persistence Gate
- **Status:** Accepted (Pending User Review)
- **Context:** Error messages from broker HTTP libraries and stack traces regularly embed `Authorization: Bearer ...` headers, API keys, or query-string tokens. Once persisted into Postgres or sent to Telegram/Discord, secrets are permanently compromised.
- **Decision:** Require `AlertEnvelope` fields to hold `RedactedText`, constructible *only* through `SecretScrubber::scrub()`, and run a blocking 12-canary self-test at service boot (`PRE-C12-04`).
- **Alternatives Considered:** Best-effort redaction inside individual channel adapters (rejected: leaves plaintext secrets stored in PostgreSQL and risks missing new adapters).
- **Consequences:** Structurally impossible to persist or transmit unredacted alert text across any channel.

### 9.2 Requests for Comments

#### `RFC-C12-01` — Distinct Audio & Browser Notification Profiles for P0–P3 in the PWA Cockpit
- **Problem:** Uniform browser notification chimes desensitize the operator during active trading sessions.
- **Proposal:** Ship three distinct Web Audio API / PWA notification profiles configurable per severity: `P0` urgent repeating two-tone siren (ignores mute switch unless globally silenced with explicit confirmation banner), `P1` crisp double-chime for Action Center approvals, `P2` soft single ping for coalesced fills, and `P3` silent badge increment only.

#### `RFC-C12-02` — Cross-Device `ACK` & Notification Read-State Synchronization
- **Problem:** Acknowledging a `P0` alert on Telegram while the desktop cockpit is open leaves stale badges on the desktop until manual reload.
- **Proposal:** Broadcast every Telegram or UI `ACK` event over `tf.alerts.ack` -> `api-gateway` conflated WebSocket proxy so all connected desktop, iPad, and mobile PWA sessions clear the siren and mark the alert `ACKED` within `500 ms`.

---

## 10. Verification & Acceptance Criteria

### 10.1 Unit & Property Tests
- [ ] `SecretScrubber` test suite verifies `100%` redaction across all 8 secret classes (`SCRUB-01` through `SCRUB-08`) including multiline PEM keys, URL-encoded tokens, and nested JSON errors (`0` leaks across `500` fuzz inputs).
- [ ] `two_way` parser validates all 7 Telegram commands (`/status`, `/pnl`, `/positions`, `/regime`, `/approve`, `/reject`, `/kill`), rejects malformed scopes/modes, and enforces HTML escaping against XSS/Markdown injection payloads.
- [ ] Digest formatter unit tests verify exact field presence and `Paise(i64)` -> `₹` formatting for `09:00 IST` Pre-Market, `15:45 IST` EOD, and Sunday `18:00 IST` Weekly cards.

### 10.2 Integration & Contract Tests
- [ ] Coalescing test emits `10` rapid `C02_ORDER_FILLED` events sharing `group_key = "split_order:b1"` within `2 s` and asserts exactly `1` outbound summary card is dispatched after `8 s` with `coalesced_count == 10`.
- [ ] Quiet-hours test sets C10 session to `CLOSED` (Sunday) and verifies `P2`/`P3` buffer into `notification_digest_buffer`, while `P0` dispatches immediately.
- [ ] Alertmanager ingress test posts firing + duplicate firing + resolved v4 payloads to `/internal/alerts/alertmanager` and asserts exact `P0`/`P1`/`P3` severity mapping and single-group deduplication.
- [ ] Nonce replay test submits a valid `/approve` twice and a stale `/approve` after `301 s`, verifying `NONCE_ALREADY_CONSUMED` and `EXPIRED_ACTION` rejections respectively.

### 10.3 Performance, Load & Latency Gates
- [ ] `P0` direct-fire latency test confirms `< 2000 ms` p99 emit-to-primary-HTTP-send under `200` concurrent `P2` alerts/sec background load.
- [ ] Failover benchmark injects `3500 ms` latency into mock Telegram server and verifies backup `ntfy` + `EmailSmtp` receive the `P0` alert within `< 5000 ms` from initial emit.
- [ ] Unauthorized webhook flood (`1,000 req/s` invalid `chat_id`) confirms `< 10 ms` p99 rejection with zero impact on legitimate P0 dispatch.

### 10.4 Chaos, Security & Fail-Safe Drills
- [ ] Postgres-down drill pauses PostgreSQL 17 container completely, triggers a synthetic `C19_KILL_SWITCH_TRIPPED` (`P0`) on NATS, and verifies Telegram + backup delivery succeeds in `< 2 s` and audit row backfills automatically once Postgres resumes.
- [ ] Escalation drill leaves a `P0` alert unacknowledged and verifies repeats fire at `120 s` intervals (accelerated clock in test) until `ACK` halts the loop cleanly, and verifies cap at `10` repeats transitions state to `FAILED_EXHAUSTED`.
- [ ] Security drill sends `/kill GLOBAL CANCEL_ALL` from an unlisted numeric `chat_id` and confirms `0` C19 mutations, `app-audit` security entry created, and `C12_UNAUTHORIZED_TELEGRAM_CMD` (`P1`) delivered to the real operator.

### 10.5 Component Definition of Done (DoD)
Aligned verbatim with the 8 mandatory gates in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md):
- [ ] **Gate 1 (Spec Parity):** All `FR-C12-01..09`, `c12.*` config bounds, 5 `m0010` PostgreSQL tables, `TF_JOBS_ALERTS` subjects, `tf:notify:*` dual-Valkey keys, and `secret/truefill/c12/channels/*` OpenBao paths match this spec 1:1.
- [ ] **Gate 2 (Code Hygiene):** `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, or `await_holding_lock`; all channel secrets wrapped in `SecretString` (`ZeroizeOnDrop`) and all outbound text enforced via `RedactedText`; spans log `notif_id`, `event_code`, `severity`, and linked `decision_id`/`client_order_id`.
- [ ] **Gate 3 (Static, Arch & Deny Gates):** `make check` (`cargo clippy --workspace --all-targets -- -D warnings`), `cargo test -p arch-tests` (specifically `ARCH-02`, `ARCH-05`, `ARCH-06`, `ARCH-10`, `ARCH-12`), and `cargo deny check` exit `0` on both native macOS ARM64 and Linux CI.
- [ ] **Gate 4 (Unit, Property & Canary Tests):** `cargo test -p app-notify --lib` passes `100%`, proving all 8 `SCRUB-01..08` secret classes across `500` fuzz inputs (`0` leaks), all 7 Telegram commands, HTML escaping, and exact Pre-Market/EOD/Weekly digest layouts.
- [ ] **Gate 5 (Real-Infra Integration Tests):** `make check-migrations` passes `m0010` `up -> down -> up`; real PG17, `truefill-redis-safety` (`noeviction`), `truefill-nats` (`TF_JOBS_ALERTS`), and loopback mock Telegram/ntfy/SMTP tests prove `10 -> 1` coalescing, C10 quiet-hours suppression, Alertmanager deduplication, and single-use `300 s` nonce replay rejection.
- [ ] **Gate 6 (Benchmarks & Latency SLAs):** Synthetic load suite verifies `P0` emit-to-send `< 2,000 ms` p99 under `200 P2/s`, failover `< 5,000 ms`, and unauthorized webhook rejection `< 10 ms` p99 at `1,000 req/s`.
- [ ] **Gate 7 (Docs & OpenAPI Contracts):** `make contracts` (`api-gateway --dump-openapi` -> `ui/src/api/schema.d.ts`) produces `0` diff across `/api/v1/notifications/*`, `/webhooks/v1/telegram` (and alias `/api/v1/webhooks/telegram`), and `/oob-kill/trip`.
- [ ] **Gate 8 (Solo-Ops Runbook, Metrics & Chaos Drill):** `tf_c12_*` Prometheus counters/histograms wired; Envoy allowlist verified for `api.telegram.org` and `ntfy.sh`; `make chaos` passes **C20 Drills 06, 07, 10 (60 s Postgres outage P0 direct-fire), and 11**.

---

## 11. Traversal

- **Previous:** [C11 — Resumable Job & Workflow Engine](C11_resumable_job_workflow_engine.md) | **Next:** [C13 — Medallion Data Pipeline](C13_medallion_data_pipeline.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Async Eventing & Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [API Design & Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md) | [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Performance & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Related Sub-Specs:** [C10 / C11 / C12 / C13 Sub-Spec — Rules, Jobs, Alerts & Lakehouse Spec](subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [SUB-C18/C19 — Governance Crypto & Flatten Protocol](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)
- **Implementation Plan & Beads:** [P1 — C10 Rules & C11 / C12 Spine](../implementation_plan/phase1/P1_f2_f3_c11_jobs_and_c12_alerts.md) (`tf-p1-f3`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Connected:** [C01 Brokers](C01_broker_gateway_market_data.md) | [C02 OMS](C02_oms_l5_simulator.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C10 Rules](C10_bitemporal_market_rules_ledger.md) | [C11 Jobs](C11_resumable_job_workflow_engine.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](C19_failsafe_kill_switch.md) | [C20 Chaos](C20_chaos_verification_harness.md) | [C21 Tax](C21_indian_itr_tax_accounting.md) | [C22 Screener](C22_autonomous_instrument_screener.md) | [UI Cockpit](UI_operator_command_center.md)

---

## Paper UI Permutation Design Captures

### 03.5 · Approvals — Alert Feed & Notification Channels Tab

![03.5 · Approvals — Alert Feed & Notification Channels Tab](../design/paper/screens/03-approvals-and-alerts/03-5-approvals-alert-feed-channels.png)

### 03.6 · Approvals — Decision Audit History Tab (Signed Log)

![03.6 · Approvals — Decision Audit History Tab (Signed Log)](../design/paper/screens/03-approvals-and-alerts/03-6-approvals-decision-audit-history.png)
