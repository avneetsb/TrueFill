# Day-2 Solo-Maintainer Runbook & Disaster Recovery Guide

[Home](../../README.md) | [Scaffold Guide](SCAFFOLD_INTEGRATION_GUIDE.md) | [Naming & Topology](NAMING_AND_TOPOLOGY_REGISTRY.md) | [Libraries Index](libraries/README.md) | [LIB-04 Scaffold Runtime](libraries/LIB_04_scaffold_runtime_ui_and_ops.md) | [Implementation Plan](../../implementation_plan/README.md) | [Bead Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)

> **Operational Budget:** Designed for a **single operator** spending **`<= 15 min/day`** on weekdays and **`<= 60 min/week`** on Sundays on a **single auto-detected host** (any Mac or unknown Linux cloud VM — zero peer networking!), with offline portable switch via USB-C `/Volumes/TrueFillVault` or optional Google Drive `20 TB`. Mirrors `rust-app-scaffold/docs/runbooks/` with TrueFill-specific 3-broker (`Dhan F&O`, `Zerodha EQ`, `Fyers MCX`), OpenBao, Envoy, kill-switch, PostgreSQL partition, C22 screener (**`~15 GB/yr` live / `~29 GB` 5-yr bootstrap, `<= 45 GB` cap**, `ADR-C13-07`), `Disaster SL-L`, SEBI `OTR 35:1`, realized slippage breaker, 3-loop closed-loop RL rollback, `08:45 IST` `LiveBrokerAccountState`, Top-20 conviction intraday MIS allocation (`ADR-C16-05`; supersedes `ADR-C16-04`), and Indian ITR recovery procedures.
>
> **Authoritative Scope:** `106` total `.md` docs (incl. `context/*.md` & `design/paper/README.md`) · `102` Paper screens (`16` pages, `13` UI views, `93` semantic tokens, `20` shared components) · `24` components (`C01..C23 + UI`) · `3` segment-locked live brokers (`Dhan = 1` F&O, `Zerodha = 2` Cash EQ, `Fyers = 3` MCX COM; `Sim = 255`) · `22` workspace `crates/tf-*` (`20` safe + `2` unsafe; single shared pure-Rust feature pipeline in `crates/tf-strategy/src/features.rs`) · `18` migrations (`m0007..m0024`, `120` unique tables) · `93` ADRs · `58` RFCs · `26` races (`RACE-01..RACE-26`) · `14` `ARCH-*` (`ARCH-01..ARCH-14`) · `20` C20 Chaos Drills (`D01..D20`) · `18` external updaters · `~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap) · `370` total beads (`298` atomic `< 5 min` tasks).

---

## 1. Operating Cadence Overview

```mermaid
flowchart LR
  subgraph DAY["Weekday Loop (<= 15 min/day)"]
    D1["08:30-09:05 IST\nPre-Market Check\nOAuth | Smoke | Kill Latch"] --> D2["09:15-15:30 IST\nPassive Live Session\nException-Only P0/P1 Alerts"]
    D2 --> D3["15:45 IST\nEOD Card Review\nRecon | Slippage | WAL Hash"]
    D3 --> D4["23:30 / 23:55 IST\nMCX Close Watch\nUS-DST Schedule Flip"]
  end

  subgraph WK["Sunday Governance (<= 60 min/week)"]
    W1["C10 30-Day\nCircular Radar"] --> W2["C18 Dossiers &\nDecay Alerts"]
    W2 --> W3["C14 Trial Counter\nSanity Check"]
    W3 --> W4["Backup & Restore\nDrill Scorecard"]
  end

  subgraph YR["Annual Close (<= 120 min/year)"]
    Y1["31 Mar FY Close\nHG-07 Opening Lots\nDiffs <= Rs 1"] --> Y2["TOTP Lock\ntax_fy_snapshots\n8-File CA ZIP (< 2 s)"]
  end

  D4 --> W1
  W4 --> Y1

  classDef pre fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef live fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef eod fill:#e0f2fe,stroke:#0369a1,stroke-width:1.5px,color:#0c4a6e
  classDef gov fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef ops fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef tax fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class D1 pre
  class D2 live
  class D3,D4 eod
  class W1,W2,W3 gov
  class W4 ops
  class Y1,Y2 tax
```

### 1.1 Quick Escalation Rule

- **P0 (Immediate Stop / Loss Risk):** Kill switch tripped, watchdog timeout `> 3,000 ms`, row landed in a `DEFAULT` overflow partition, broker orphan order, or `MISSING_OPENING_LOT` / `403` outage on an active broker host. Stop new entries first; investigate second.
- **P1 (Same-Day Action):** `make restore-drill` failure, OpenBao sealed after host reboot, expiring broker token before `09:00 IST`, missing `T+1` monthly partition within 7 days of month-end, or C05 PSI/Brier drift breach.
- **P2/P3 (Sunday Batch):** Circular radar notices effective `> 14` days out, C18 strategy decay warnings, C14 dead-zone sweeps, and UI preferences cleanup.

---

## 2. Daily Weekday Routine (`<= 15 min/day`)

### 2.1 `08:30–09:05 IST` — Pre-Market Check (`~10 min`)

1. Run the single diagnostic command and verify zero red items, then check [C23 Data Analytics & Readiness](../components/C23_data_analytics_and_readiness.md) (`08:40 IST` DAG refresh):
   ```bash
   tf-cli doctor --check-egress-ip
   tf-cli analytics readiness
   # Checks: OpenBao unsealed, Envoy :9901 /ready (internal), PG17/Valkey/NATS up,
   #         /tf_kill_watchdog_v1 (384 B) healthy, C10 rules snapshot hash loaded,
   #         C11 Lane 3 research worker preempted cleanly before 08:45 IST,
   #         C23 BACKTESTING/MODEL_TRAINING/PAPER_TRADING/LIVE_TRADING gates (0 open P0 gaps, 0 Float16 clips).
   ```
2. **3-Broker Pre-Market Check (`Zerodha EQ`, `Dhan F&O`, `Fyers MCX`):** Confirm session validity, `LiveBrokerAccountState` freshness (`15 s` poll, `<= 5 s` pre-order freshness, `> 30 s` fail-closed `BlockReason::StaleBrokerCapital`), `StrategyCapitalSpec` caps, and **`MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05)`** (`BlockReason::BrokerSingleSymbolLock`) across all 3 segment-locked adapters:
   - **`Zerodha = 2` (Cash EQ):** OAuth token valid, holdings & margin synced, single active EQ underlying locked.
   - **`Dhan = 1` (F&O: NFO/BFO):** Access token valid, option chain & SPAN margin synced, single active F&O underlying locked.
   - **`Fyers = 3` (MCX COM):** Auth token valid, US-DST MCX close slot loaded, single active COM underlying locked.
   Refresh any expired OAuth token via Section 4 (`< 30 s` each).
3. Verify Envoy static-IP egress health and confirm `tf_egress_denied_total` shows zero unexpected broker/exchange denials overnight (Section 6).
4. Confirm `kill_switch_state` shows `DISARMED` only after overnight reconciliation matched `0 paise` delta and `tf-watchdog` heartbeat seq is incrementing every `250 ms`.
5. Confirm NSE/BSE/MCX holiday/special-session flags in C10 `market_session_slots` (for example Muhurat trading, budget day, or settlement holidays).

### 2.2 `09:15–15:30 IST` — Passive Exception-Only Monitoring (`0 min` baseline)

- Keep the Operator Command Center closed or pinned in a passive tab — **do not babysit charts**.
- Alerts fire exclusively on exceptions through C12 (`NtfyNotifier` + Telegram 2-way bot):
  - `P0` triggers immediate push + sound (`kill trip`, `watchdog trip`, `orphan order`, `DEFAULT partition insert`, `EGRESS_403_BROKER`).
  - `P1` sends one actionable message (`token expiry < 30 min`, `broker WS disconnect > 15 s`, `reconciliation diff > 0 paise`, `margin utilization > 85%`).
- If an alert requires instant halt from mobile, send `/kill GLOBAL FLATTEN_ALL` in Telegram (allowlisted chat ID, **zero TOTP**).

### 2.3 `15:45 IST` — EOD Card Review (`~5 min`)

1. Open the EOD Card in TrueFill UI (or run `tf-cli status --json`). Verify all 5 numbers:
   - `OMS vs Broker Fill Recon`: `0` unresolved breaks.
   - `C09 Live vs Replay WAL Hash`: `100%` BLAKE3 match (exit code `0`).
   - `C13 Bronze -> Silver Compaction`: queued on C11 Lane 2 with `DQ >= 99.5%`.
   - `C08 Waterfall Check`: `chk_waterfall_exact_zero` passed (`0 paise` drift).
   - `C21 Live Tax Sync`: intraday live fills ingested (`mode = 'LIVE'`, `is_virtual_netting = FALSE`).
2. Confirm clean post-close shutdown writes `ENGINE_STATE_SHUTDOWN_CLEAN = 3` into `/tf_kill_watchdog_v1` Cache Line 1 so `tf-watchdog` does not treat intentional shutdown as a crash (Section 7).

### 2.4 MCX Evening Session & US-DST Awareness (`23:30 / 23:55 IST`)

- MCX commodities follow US Daylight Saving Time (non-agri contracts close at **`23:30 IST`** during US DST and **`23:55 IST`** during US Standard Time).
- Do **not** hardcode cron jobs to `23:30 IST` or `23:55 IST`. Read the active closing slot from C10 `market_session_slots` before triggering MCX EOD reconciliation, WAL rotation, or `tf-trading-engine` graceful shutdown (`sentinel = 3`).
- On the two transition Sundays each year (March US DST start, November US DST end), verify Monday's pre-market `tf-cli doctor --check-egress-ip` reports the shifted MCX close timestamp.

---

## 3. Weekly Sunday Governance Routine (`<= 60 min/week`)

| Time Block | Duration | Exact Review Task | Pass Criterion / Action |
|---|---|---|---|
| **1. C10 30-Day Circular Radar** | `12 min` | Inspect `circular_impact_reports` for NSE/BSE/MCX/SEBI/CBDT circulars effective in the next 30 days (lot sizes, STT/stamp duty, expiry day shifts, margin rules, holidays). | Every circular either marked `APPLIED` (new bi-temporal row, zero overwrite) or `NO_IMPACT` with note. |
| **2. C22 Universe Screener Review** | `10 min` | Run `tf-cli screener run --profile standard` & inspect `tf-cli screener universe`: review Top-20 per broker (`<= 52` active live symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX), pending demotions (`PENDING_DEMOTION`), operator pins/excludes, and daily MB/day vs **`~42–60 MB/trading day` (`~15 GB/yr` live / `~29 GB` 5-yr bootstrap, `<= 45 GB` cap, `ADR-C13-07`)** budget. | Zero unpinned active risk; broker WS slot utilization `< 85%`; `CompactL5Codec` v2 + `DeltaTickDedup` healthy. |
| **3. C18 Promotion Dossiers & Decay** | `18 min` | Review pending `promotion_dossiers` (check margin freshness, CPCV/WFO/DSR/PBO gates) and active strategies showing CUSUM decay or C05 PSI/Brier drift. | Sign approved certs via OpenBao Transit `truefill-cert-signer` (TOTP required) or demote decaying strategies to shadow/retired. |
| **4. C14 Trial Counter Sanity** | `8 min` | Run SQL check on `registry_global_counters`: verify `cumulative_unique_trials_n` increased monotonically and zero unauthorized holdout touches occurred in `registry_holdout_touches`. | `trg_prevent_counter_decrement` active; holdout budget untouched outside approved final tests. |
| **5. Backup, Disk, `02:30`/`02:45 IST` Aging/Analytics & Restore Drill Card** | `12 min` | Inspect last 7 nightly `03:00 IST` `make restore-drill` entries in `offsite_restore_drills` + `app_audit`, verify **`02:30 IST` `>90d` `ATM ± 6` outer-wing & `>180d` `ZSTD(19)` aging**, **`02:45 IST` C23 coverage/gap/health scan** (`tf-cli analytics coverage --days 7`), & **`C14` `90d` losing-trial memo blob prune** completed cleanly (hashes/params/metrics 100% retained), confirm `T+1..T+3` monthly DB partitions exist, verify active PG `< 2.5 GB` (`< 120 MB/yr` permanent PG + `< 25 MB` 5-yr rules) & SSD cap **`<= 45 GB` on `256 GB` SSD (`~15 GB/yr` live / `~29 GB` 5-yr bootstrap, `ADR-C13-07`)**, and check `tf-cli archive status` lag. | `7/7` green drills; `0` rows in `*_default` overflow partitions; `rclone crypt` offsite lag `< 24 h`; `0` open `P0` C23 gaps; `C21` tax online `< 50 MB/yr`. |

---

## 4. Manual OAuth / Anti-CAPTCHA Broker Recovery (`< 30 s`)

Indian brokers expire access tokens daily or gate logins behind OTP/CAPTCHA. **Never** attempt to automate, solve, or bypass a CAPTCHA or bot challenge in scripts or headless browsers.

1. Open the TrueFill UI -> **Brokers** tab (or click the deep link from the `08:30 IST` C12 token-expiry alert).
2. Click **Reconnect `<Broker>`** (`Zerodha EQ`, `Dhan F&O`, or `Fyers MCX`).
3. Complete the broker's official OAuth / OTP / CAPTCHA login directly inside your visible browser window (`< 30 s`).
4. On redirect, `api-gateway` exchanges the auth code through `truefill-egress` (`:3128`), writes the encrypted session bundle to OpenBao KV v2 at:
   ```text
   secret/truefill/broker/sessions/{broker_id}
   ```
   and emits `tf.broker.session.updated` on NATS.
5. `tf-market-ingestor` and `tf-trading-engine` hot-reload the session token from OpenBao with **zero process restart** and **zero dropped positions**.
6. Verify green `SESSION_OK` status in `tf-cli doctor --check-egress-ip` (or UI header dot). An `app_audit` entry records the operator rotation timestamp without logging the secret value.

---

## 5. OpenBao Unseal Ceremony & Secret / Token Rotation

### 5.1 Non-Negotiable Hardening Check

- `truefill-openbao` (`ghcr.io/openbao/openbao:2.7.4`, `:8200`) runs with `cap_add: [IPC_LOCK]`.
- **Never** set `disable_mlock = true` in OpenBao config. If container startup fails on `mlock`, fix host `ulimit -l` / `IPC_LOCK` capability — do **not** disable memory locking.

### 5.2 Unseal Ceremony (After Host Reboot or Container Recreate)

1. Confirm sealed state: `app_secrets::check_openbao_health` returns `503` (or run `bao status` against `http://127.0.0.1:8200`).
2. Supply your quorum unseal shares directly on the terminal (never commit shares to git, `.env`, or shell history — prefix with a space or use interactive prompt):
   ```bash
   bao operator unseal   # repeat until Progress == Threshold and Sealed == false
   bao status            # confirm Sealed: false
   ```
3. Verify services pass `/readyz` (`check_openbao_health` == `200`) and run `tf-cli doctor --check-egress-ip`.

### 5.3 Routine & Emergency Rotation

| Secret / Key | OpenBao Path | Rotation Trigger | Exact Procedure & Safety Check |
|---|---|---|---|
| **Transit Cert Signer** | `transit/keys/truefill-cert-signer` | Every `180` days or suspected leak | Run `bao write -f transit/keys/truefill-cert-signer/rotate`. Existing `TRUEFILL-CERT-V1` certs remain verifiable by key version; re-sign active live certs during weekend window and audit `cert_revocations`. |
| **Emergency Kill Token** | `secret/truefill/kill_switch/emergency_token` | Every `90` days or device loss | Write new CSPRNG token via `bao kv put`, restart `tf-watchdog` (`127.0.0.1:9199`) and `api-gateway` sequentially **outside market hours**, update Telegram bot bridge config, then run one `HALT` dry check (`tf-cli kill status`). |
| **Broker Session Token** | `secret/truefill/broker/sessions/{id}` | Daily / expiry | Use manual browser OAuth flow (Section 4). Zero engine restart required. |
| **Broker Static API Credentials** | `secret/truefill/broker/brokers/{id}` | On compromise or vendor roll | Update KV v2 secret version in OpenBao, revoke old key in broker portal, reload `tf-market-ingestor` and `tf-trading-engine` outside market hours. |
| **Offsite Backup Key** | `secret/truefill/lakehouse/rclone_crypt` | Never rotate in place without re-encryption | Store an offline copy in encrypted password manager. Changing key breaks decryption of older `pg_dump` and Parquet archives. |

---

## 6. Envoy Static-IP Egress Verification

Every outbound broker, exchange, and alerting request flows through `truefill-egress` (`envoyproxy/envoy:v1.40.0`, proxy `:3128`, admin `internal:9901`). Containers set `EGRESS_PROXY_URL` and native macOS daemons set `TF_EGRESS_PROXY_URL`:

```bash
# Inside Docker network (internal):
EGRESS_PROXY_URL=http://egress:3128
# Native macOS daemons (via compose.native.yaml 127.0.0.1:3128:3128):
TF_EGRESS_PROXY_URL=http://127.0.0.1:3128
```

### 6.1 Three-Command Health & Allowlist Proof

```bash
# 1. Probe Envoy admin readiness WITHOUT curl inside truefill-egress (admin :9901 is internal-only):
docker exec truefill-egress bash -c 'exec 3<>/dev/tcp/127.0.0.1/9901 && printf "GET /ready HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n" >&3 && cat <&3'
# Expected: HTTP/1.1 200 OK ... LIVE

# 2. Prove unlisted external domains are BLOCKED with HTTP 403:
curl -sS -o /dev/null -w "%{http_code}\n" -x "${EGRESS_PROXY_URL}" https://example.com
# Expected: 403

# 3. Verify allowlisted broker endpoint reaches TLS handshake (no 403):
curl -sS -o /dev/null -w "%{http_code}\n" -x "${EGRESS_PROXY_URL}" https://api.dhan.co
# Expected: non-403 HTTP status (e.g., 200, 401, or 404)
```

- **Confirm internal bypass:** Services using `app_pools::HttpClientPool` configure `.no_proxy(...)` for internal Compose DNS names (`truefill-db`, `truefill-redis`, `truefill-nats`, `truefill-openbao`, `truefill-api-gateway`, `truefill-ml-service`, `truefill-tempo`, `truefill-prometheus`). Check `tf_egress_denied_total` in Prometheus — any spike means either a missing `.no_proxy` entry or an unauthorized outbound call.

---

## 7. Kill Switch, `tf-watchdog` Fire Drill & 2-Step TOTP Re-Arm

```mermaid
flowchart TB
  subgraph TRIP["Triple-Path Kill Trip (< 15 ms, ZERO TOTP)"]
    CLI["tf-cli kill trip\n--scope global --mode flatten"]
    UI["UI SafetyHeader / Telegram /kill\nPOST /oob-kill/trip"]
    WD["tf-watchdog Dead-Man\n> 3,000 ms OR ESRCH\nwithout sentinel 3"]
  end

  CLI --> SHM["POSIX SHM /tf_kill_watchdog_v1\n384 B (3x128 B cache lines)\nCL0: 128 B Kill Bitmap"]
  CLI --> OOB["POST http://127.0.0.1:9199/oob-kill/trip\n(Bearer emergency_token)"]
  CLI --> PERS["Valkey tf:kill:*\n+ PG kill_switch_state"]
  UI --> OOB
  OOB --> SHM & PERS
  WD --> SHM & PERS

  SHM --> FLAT["C19 7-Phase Short-First\nHedge-Safe Flatten\n(Cancel Working -> Cover Short -> Exit Long)"]
  PERS --> AUDIT["app_audit Entry +\nAlert P0 Push Alert"]

  subgraph REARM["2-Step TOTP Re-Arm (Post-Incident Only)"]
    R1["Step 1: preflight\n0 open orders | 0 recon diffs\nroot cause written"] --> R2["Step 2: confirm\n6-Digit Phone Code\n(Authenticator App, not SMS)\n+ >= 12-char reason"]
  end

  FLAT --> R1

  classDef trip fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef shm fill:#fef3c7,stroke:#b45309,stroke-width:2px,color:#78350f
  classDef exec fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef log fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef pre fill:#e0f2fe,stroke:#0369a1,stroke-width:1.5px,color:#0c4a6e
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class CLI,UI,WD trip
  class SHM,OOB shm
  class PERS,FLAT exec
  class AUDIT log
  class R1 pre
  class R2 ok
```

### 7.1 Triple-Path Trip (Zero TOTP Required)

```bash
# Primary operator CLI (works even if api-gateway, NATS, and Postgres are dead):
tf-cli kill trip \
  --scope global \
  --mode flatten \
  --reason "broker feed stall > 10 s during expiry"

# Direct loopback OOB fallback (hits tf-watchdog directly):
curl -sfS -X POST http://127.0.0.1:9199/oob-kill/trip \
  -H "Authorization: Bearer ${TF_EMERGENCY_TOKEN}" \
  -H "Content-Type: application/json" \
  -d '{"scope":"GLOBAL","target":"all","mode":"FLATTEN_ALL","reason":"manual oob trip"}'
```

### 7.2 Inspecting `/tf_kill_watchdog_v1` (`384 B` SHM) & Sentinel `3`

`WatchdogShmRegion` occupies exactly **`384` bytes (`3 × 128 B` cache lines, `#[repr(C, align(128))]`)**:
- **Cache Line 0 (`0..128 B`):** Atomic kill-latch bitmap (`global`, `broker`, `segment`, `strategy` bits).
- **Cache Line 1 (`128..256 B`):** Written exclusively by `tf-trading-engine` (`heartbeat_seq`, `CLOCK_MONOTONIC` `last_ts_ns` every `<= 10 ms`, and `engine_state`). On clean post-close shutdown, `tf-trading-engine` writes **`ENGINE_STATE_SHUTDOWN_CLEAN = 3`**.
- **Cache Line 2 (`256..384 B`):** Written exclusively by `tf-watchdog` (`250 ms` heartbeat + `watchdog_tripped` flag).

```bash
tf-cli kill status
# Prints: SHM size == 384 B, CL0 bitmap hex, CL1 heartbeat age (ms),
#         engine_state (3 = SHUTDOWN_CLEAN), CL2 watchdog_tripped (0|1),
#         Valkey/PG latch_epoch, and open working orders across 3 segment-locked brokers.
```

### 7.3 Monthly `tf-watchdog` Fire Drill (Non-Market Hours Only)

1. Confirm `SIM` mode or zero live positions and zero working orders.
2. Run `kill -STOP $(pgrep tf-trading-engine)` to simulate a deadlocked engine.
3. Wait `4 s` (`> 3,000 ms` dead-man threshold). Verify:
   - `tf-watchdog` flips `watchdog_tripped = 1` + `CANCEL_ALL` in SHM `< 5 s`.
   - C12 delivers a `P0` alert to phone and Telegram.
   - `kill_switch_state` and `app_audit` persist the incident.
4. Resume with `kill -CONT $(pgrep tf-trading-engine)`, confirm the engine halts fail-closed without placing orders, then execute the 2-step re-arm below.

### 7.4 2-Step TOTP Re-Arm (Mandatory After Every Trip)

```bash
# Step 1: Preflight check via POST /api/v1/kill/rearm/preflight (must pass 0 working orders, 0 recon diffs, clean feed)
tf-cli kill status

# Step 2: Re-arm with live "6-Digit Phone Code (Authenticator App)" (RFC 6238 TOTP — NOT SMS OTP) + mandatory >= 12-char root-cause reason
tf-cli kill rearm \
  --scope global \
  --totp 123456 \
  --reason "fire drill passed; engine resumed clean"
```

---

## 8. Stuck Jobs, Partition Drain & Disaster Recovery

```mermaid
flowchart TB
  INC["Incident Detected\n(Corrupt DB / Bad Binary /\nStuck Job / DEFAULT Row)"] --> Q{"Failure Class?"}

  Q -->|"Stuck C11 Job"| J1["Inspect jobs & job_dlq\nCheck expired lease_token\nRequeue or Dead-Letter"]
  Q -->|"Row in *_default"| P1["Create missing monthly child\nTemp-table CTE DELETE..RETURNING\nVerify *_default count == 0"]
  Q -->|"PnL / Hash Divergence"| R1["Run tf-cli replay bisect\nBinary-search 10k checkpoints\nFind exact seq_id (< 10 s)"]
  Q -->|"DB / Disk Loss"| DR1["Pull rclone crypt backup\nRestore pg_dump + Parquet\nVerify counts & m0007..m0024"]

  J1 & P1 & R1 & DR1 --> VER["Verify Parity:\nmake restore-drill |\ntf-cli doctor --check-egress-ip |\n0 rows in *_default"]

  classDef start fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef dec fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef job fill:#e0f2fe,stroke:#0369a1,stroke-width:1.5px,color:#0c4a6e
  classDef sql fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef rep fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class INC start
  class Q dec
  class J1 job
  class P1,DR1 sql
  class R1 rep
  class VER ok
```

### 8.1 Stuck C11 Jobs (`jobs` & `job_dlq`)

```sql
-- 1. Find running jobs whose fenced lease expired:
SELECT id, kind, lane, attempt, lease_token, lease_expires_at, updated_at
FROM jobs
WHERE status = 'running' AND lease_expires_at < now()
ORDER BY lease_expires_at ASC;

-- 2. Inspect dead-letter queue failures before retrying:
SELECT job_id, kind, lane, error_summary, failed_at
FROM job_dlq
ORDER BY failed_at DESC
LIMIT 20;
```

- Safe idempotent jobs (C13 Silver compaction, C08 counterfactuals, C10 circular fetches) recover automatically once their expired lease allows the next worker to claim with `lease_token + 1`. Never manually delete a `job_dlq` row until its root cause is logged.

### 8.2 Automated Restore Drill & Full `pg_dump` + `rclone crypt` Recovery

- Nightly at `03:00 IST`, `make restore-drill` pulls the latest encrypted `pg_dump --format=custom --compress=zstd:9` from the active `rclone crypt` remote (`usb_vault_crypt` at `/Volumes/TrueFillVault` or optional `gdrive_ultra_crypt`), restores into an ephemeral Postgres 17 container, checks row counts and checksums on `tax_fy_snapshots`, `promotion_certificates`, `registry_global_counters`, `bitemporal_tax_rules`, `host_runtime_profiles`, `host_session_locks`, `pipeline_readiness_gates`, `oms_disaster_sl_links`, `rl_ope_evaluations`, and `decision_ledger`, confirms `m0007..m0024` (`120` unique tables) parity, destroys the ephemeral container, and logs the result in `app_audit` + `offsite_restore_drills`.
- **Full Bare-Metal Recovery Order:**
  1. Restore OpenBao + unseal (Section 5.2) to unlock `secret/truefill/lakehouse/rclone_crypt`.
  2. Decrypt and restore latest PostgreSQL dump (`pg_restore --no-owner --exit-on-error`) into fresh `truefill-db` and verify `m0007..m0024` (`120` tables) migrated.
  3. Pull missing Bronze/Silver/Gold Parquet partitions and `TFWL` WAL segments via `rclone sync tf_crypt:truefill-lakehouse/ /var/lib/truefill/lakehouse/`.
  4. Verify `tf-cli replay --wal <path.tfwl> --mode verify --expected-hash <blake3>` matches the last sealed BLAKE3 `state_hash`.
  5. Reconcile positions and cash across all 3 segment-locked brokers (`Dhan F&O`, `Zerodha EQ`, `Fyers MCX`) **before** clearing the fail-closed kill latch.

### 8.3 Draining Overflow `DEFAULT` Partitions & Safe Partitioned Exports

A row in `oms_orders_default`, `oms_fills_default`, `decision_ledger_default`, or `trade_actions_default` triggers a **`P0`** alert. Drain it inside one atomic transaction using the temp-table CTE pattern (never `CREATE TEMP TABLE ... AS DELETE ... RETURNING *`, which PostgreSQL rejects):

```sql
BEGIN;
CREATE TEMP TABLE _drain_buf (LIKE public.oms_orders) ON COMMIT DROP;

WITH moved AS (
  DELETE FROM public.oms_orders_default
  WHERE created_at >= TIMESTAMPTZ '2026-12-01 00:00:00+00'
    AND created_at <  TIMESTAMPTZ '2027-01-01 00:00:00+00'
  RETURNING *
)
INSERT INTO _drain_buf SELECT * FROM moved;

CREATE TABLE IF NOT EXISTS public.oms_orders_2026_12
  PARTITION OF public.oms_orders
  FOR VALUES FROM ('2026-12-01 00:00:00+00') TO ('2027-01-01 00:00:00+00');

INSERT INTO public.oms_orders SELECT * FROM _drain_buf;
SELECT count(*) AS remaining_default_rows FROM public.oms_orders_default;  -- must equal 0
COMMIT;
```

- **Bulk Export Rule on Partitioned Parents:** PostgreSQL rejects bare `COPY public.oms_orders TO ...` on partitioned parent tables. Always use `\COPY (SELECT ...)`:
  ```sql
  \COPY (SELECT * FROM public.oms_orders WHERE created_at >= '2026-12-01') TO '/tmp/oms_orders_2026_12.csv' WITH CSV HEADER
  ```

### 8.4 Root-Causing Divergence with `tf-cli replay bisect`

Whenever a refactor or candidate binary produces a different BLAKE3 `state_hash` or PnL delta (`exit code 2`/`3`):

```bash
tf-cli replay bisect \
  --wal /var/lib/truefill/wal/live_shard0_20261224.tfwl \
  --baseline-bin /usr/local/bin/tf-trading-engine.prev \
  --candidate-bin /usr/local/bin/tf-trading-engine.cand \
  --checkpoint-step 10000
```

- Binary-searches `10,000`-event BLAKE3 checkpoints in `<= 9` steps across `5,000,000` events (`< 10 s`) and prints the exact divergent `seq_id`, `KernelEvent`, and mutated `BTreeMap` field as JSON.

---

## 9. Offline Portable Machine Switch, Disk-Cap Maintenance & Zero-Lock-In Offboarding

### 9.1 Offline Portable Machine Switch (`tf-cli portable export` -> `import`, Zero Peer Networking!)
Move TrueFill cleanly from one single host to **any Mac or arbitrary unknown Linux cloud VM** with zero peer-to-peer LAN/Tailscale networking and zero split-brain risk (`RACE-19`, `D13`):

> [!WARNING]
> **Power & Active-Session Guard:** Never run `tf-cli portable import` on a second machine while the source host still holds live broker connections. `export` drains the source host and releases `host_session_locks`; `import` verifies no conflicting broker active session exists before arming.

1. **Step 1 — Inspect Source Host & Drain Live Orders:** Run `tf-cli status --json` and confirm `0` working orders (or flatten safely first outside/during emergency stop).
2. **Step 2 — Export Encrypted Portable Bundle (`usb_vault_crypt` or Optional Google Drive `20 TB`):**
   ```bash
   # Primary air-gapped USB-C vault (/Volumes/TrueFillVault):
   tf-cli portable export \
     --to usb_vault_crypt \
     --totp 123456 \
     --reason "Offline switch to new Mac or Linux cloud VM"
   # Optional cloud staging via Google AI Ultra 20 TB:
   # tf-cli portable export --to gdrive_ultra_crypt --totp 123456 --reason "Cloud VM migration"
   ```
   Drains in-flight events, writes `ENGINE_STATE_SHUTDOWN_CLEAN = 3` into `/tf_kill_watchdog_v1`, releases `host_session_locks`, and writes a BLAKE3-verified bundle containing incremental `TFWL` WAL, `pg_dump --format=custom --compress=zstd:9`, `CompactL5Codec` Silver/Gold delta, and encrypted **OpenBao Raft snapshot**.
3. **Step 3 — Move Media & Import on Target Host (Any Mac or Unknown Linux Cloud VM):**
   ```bash
   tf-cli portable import \
     --from usb_vault_crypt \
     --bundle /Volumes/TrueFillVault/truefill_portable_latest.tfb \
     --totp 123456 \
     --reason "Restoring live single-host desk on target"
   ```
   `import` verifies `100%` BLAKE3 checksums, restores PG/WAL/OpenBao/lakehouse, automatically executes **`tf-cli host detect`** (sizing RAM/CPU/GPU/SSD limits for the unknown hardware), acquires a fresh `host_session_locks` row, and checks active sessions across `Dhan F&O`, `Zerodha EQ`, and `Fyers MCX`.
4. **Step 4 — Pre-Flight Verify & Unseal:** Unseal OpenBao (Section 5.2), run `tf-cli doctor --check-egress-ip`, and confirm `host_session_locks` points strictly to the new host before re-arming.

### 9.2 Single-Host Auto-Detected Disk Caps (`~15 GB/yr` Live / `~29 GB` 5-Yr Bootstrap, `<= 45 GB` Cap, `ADR-C13-07`)
With `C22` + `ADR-C13-07` honest Top-20 intraday sizing (**`~42–60 MB/trading day` = `~15 GB/yr` live + `~14 GB` 2021–2024 cold 1m OHLCV = `~29 GB` 5-yr bootstrap, `<= 45 GB` local SSD cap on `256 GB` SSD**; `< 25 MB` 5-yr rules, `< 120 MB/yr` permanent PG, `0 GB` permanent Gold), TrueFill auto-computes local disk ceilings via `tf-cli host detect`:
- **`256 GB` free SSD:** **`<= 112 GB` used for 8 yrs** (`>= 131 GB` / **`51%` free**, holding **`8+` full yrs** local).
- **`512 GB` free SSD:** **`16+` full yrs** local with generous OS/WAL headroom.
- **Unknown Linux cloud VM:** **`floor(usable_free_disk_gb * 0.65)`** (reserving `35%` OS/swap/WAL headroom).

| Free SSD Threshold | Automated Response | Exact Solo-Operator Recovery Action |
|---|---|---|
| **`< 20%` free** | **`C12 P1`** warning emitted; nightly `rclone` verification highlighted | Run `tf-cli archive status` and verify `offsite_verified_at IS NOT NULL`, then safely prune Bronze `.bin.zst` segments (`3 × 112 KiB` dicts) older than **`7d`** (`<= 300 GB`) / **`14d`** (`301–600 GB`) / **`30d`** (`> 600 GB`). Confirm nightly `02:30 IST` Tier-B `> 180d` aging (`CompactL1Summary` `~1.9 B/row`) ran clean. |
| **`< 15%` free** | **`C12 P0`** fired; **C11 Lane 3 automatically paused** to protect PG17 & `TFWL` WAL | 1. Prune verified Bronze via C13 GC after `tf-cli archive sync`.<br>2. Confirm `C14` **`90d` losing-trial memo blob TTL prune** ran and trim LRU memo down toward `75%` of `clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB` (`7 GiB` on `256 GB` free, `15 GiB` on `512 GB` free, max `16 GiB`; hashes/params/metrics stay 100% retained).<br>3. Verify PG cold partitions (`> 90d`) are exported to `ZSTD(15)` Parquet and detached (active PG **`< 2.5 GB`**; **`C21` tax stays permanently online `< 50 MB/yr`**).<br>4. Confirm `free >= 20%` before resuming Lane 3. |

### 9.3 Zero-Lock-In Google AI Ultra `20 TB` Offboarding (`tf-cli archive migrate-off-gdrive`)
`gdrive_ultra_crypt` (Google AI Ultra `20 TB`) and any GCP `asia-south1` credit egress IP are **strictly optional convenience tiers** — TrueFill operates with zero vendor lock-in:

1. **Mount Destination Remote:** Attach your encrypted external SSD vault (`usb_vault_crypt` mounted at **`/Volumes/TrueFillVault`**).
2. **Execute Verified Zero-Loss Migration:**
   ```bash
   tf-cli archive migrate-off-gdrive \
     --to usb_vault_crypt \
     --verify-blake3
   ```
   Copies all encrypted `CompactL5Codec` Silver/Gold partitions, `pg_dump` archives, and `8`-year `C21` tax packs while checking `100%` of BLAKE3 manifests before any remote deletion.
3. **Remove Optional Google Remote:** Once `tf-cli archive verify --remote usb_vault_crypt --sample-pct 100` returns exit `0`, run `tf-cli archive migrate-off-gdrive --to usb_vault_crypt --verify-blake3 --remove-remote` (or delete `gdrive_ultra_crypt` from `rclone.conf`) and point backups solely to `usb_vault_crypt`.
4. **Swap Optional GCP `asia-south1` Egress Proxy (Zero Trading Downtime):** During a non-market window, spin up your replacement static-IP proxy (OCI Always Free Mumbai VM, Indian VPS, or ISP static IP) running `envoyproxy/envoy:v1.40.0` (`:3128`), whitelist the new IP at all 3 broker portals (`Dhan`, `Zerodha`, `Fyers`), flip `TF_EGRESS_PROXY_URL` / `EGRESS_PROXY_URL` to the new endpoint, and prove non-`403` broker reachability + `403` block on `example.com` (Section 6.1). Zero data loss and zero trading downtime.

---

## 10. Annual Indian ITR FY Lock & CA Handoff Checklist (`<= 120 min/year`)

Complete this sequence after `31 Mar` close and before ITR filing deadline:

- [ ] **1. Gate `HG-07` — Legacy Opening Lots CSV:** Confirm every pre-TrueFill demat equity holding has a verified opening lot (`(PAN, ISIN)`, acquisition date, cost basis, Sec 112A `2018-01-31` FMV where applicable). Zero rows flagged **`MISSING_OPENING_LOT`** in `tax_recon_diffs`.
- [ ] **2. Broker Statement Parity (`<= ₹1.00`):** Import final contract notes / annual P&L CSVs from all 3 segment-locked brokers (`Dhan F&O`, `Zerodha EQ`, `Fyers MCX`). Resolve every variance `> ₹1.00` until `GET /api/v1/tax/fy/{fy_label}/recon` shows `0` unresolved diffs.
- [ ] **3. Live-Only Data Isolation Check:** Verify `tax_trade_fills` contains strictly `mode = 'LIVE'`, `is_virtual_netting = FALSE`, and `broker_id IN (1,2,3)`. Paper/SIM fills never enter tax calculations.
- [ ] **4. Statutory Summary Review:** Check STCG/LTCG (including pre/post `2024-07-23` Budget split where applicable), intraday speculative vs F&O non-speculative business PnL, ICAI turnover, Sec 44AB tax-audit threshold status, 8-year loss carry-forward schedule, and Advance Tax Sec 234B/C interest lines.
- [ ] **5. FY Lock (`tax_fy_snapshots`) with Offline Phone Code:** Trigger `POST /api/v1/tax/fy/{fy_label}/lock` with your offline **"6-Digit Phone Code (Authenticator App)"** (RFC 6238 TOTP — never SMS OTP). Expect `409 ERR_TAX_UNRESOLVED_DIFFS` if any `> ₹1.00` variance or `MISSING_OPENING_LOT` row remains open. Lock writes an immutable versioned `tax_fy_snapshots` row.
- [ ] **6. Export Signed 8-File CA ZIP (`< 2 s`):** Download via UI Tax Desk or:
  ```bash
  tf-cli tax export --fy 2026-27 --pan "${PAN_ENTITY_ID}" --verify-lock --out ~/Desktop/truefill_ca_pack_2026_27.zip
  ```
  Verify the ZIP contains all 8 signed files (SHA-256 manifest + CSV/XLSX schedules via `app_io`) and archive a permanent copy offsite under `rclone crypt` (`8`-year statutory Indian Income Tax Sec 149 retention).
- [ ] **7. Record CA Sign-Off:** Record CA acknowledgement and `HG-07` completion in the ledger (`tf-p4-f7-d1`). Keep the locked snapshot immutable; post-lock amendments create a new versioned snapshot rather than mutating the filed year.

---

## 11. Execution Hardening & Closed-Loop RL Runbooks (`m0023`, `D15..D18`)

### 11.1 (a) ISP Blackout + `Disaster SL-L` Reconciliation (`RACE-21`, `RACE-22`, `D17`)
1. **While Offline:** Exchange-resident `Disaster SL-L` orders (`oms_disaster_sl_links`) remain active at NSE/BSE/MCX protecting `100%` of open live positions. External Cloud Dead-Man Heartbeat pages mobile within `60–90 s` (`C12 P0`). **Do not** manually place duplicate closing orders unless broker mobile app confirms the `Disaster SL-L` is missing/rejected.
2. **Upon ISP Restoration (Mandatory 4-Step Barrier):**
   - Step 1: Engine keeps `HALT_NEW_ENTRIES` active in C19 (automatically).
   - Step 2: Confirm `EXEC_HOT`, `QUORUM_PEER`, NTP skew (`<= 250 ms`), and fresh `LiveBrokerAccountState` via `GET /api/v1/brokers/ws-lanes` and `GET /api/v1/oms/execution-protection`.
   - Step 3: Resolve all `AMBIGUOUS` orders, confirm every open position matches `sl_qty == abs(live_net_qty)` (`RACE-22`), and inspect any `FILLED_RACE` rows (`RACE-21`) in `oms_execution_incident_log` (`GET /api/v1/oms/incidents`).
   - Step 4: Verify `3` consecutive clean ticks advancing past `watermark_exchange_ns` (`RACE-23`). Only execute 2-step TOTP re-arm after zero position drift is confirmed.

### 11.2 (b) SEBI `OTR >= 28:1` Warning / `35:1` Hard Brake (`D16`)
- **`effective_otr >= 25:1`:** Internal chase ladder auto-tightens to `1` step.
- **`effective_otr >= 28:1` (`OTR` Operator Warning — `C12 P1`):**
  1. Check `GET /api/v1/oms/execution-protection` to identify which `(broker_id, underlying, strategy_id)` drove excessive cancels/modifies.
  2. Pause non-essential order re-quoting or widen limit offset inside pre-approved C16 bounds so passive orders fill rather than churn.
- **`effective_otr >= 35:1` (Hard Brake Tripped — `otr_brake_tripped = TRUE`):**
  1. System automatically blocks all new `Opening`, `ScaleIn`, and non-emergency `MODIFY` orders on the breached underlying while keeping `RiskReducing` and `EmergencyFlatten` exits `100%` open.
  2. Do **not** override intraday. Inspect `oms_otr_and_slippage_guards` after close, verify NSE/BSE `±40%` / `±₹20` option exemption classification, and fix root-cause chase churn before next session.

### 11.3 (c) Realized Slippage Circuit Breaker Trip (`D16`)
Triggered when rolling `5`-fill median slippage reaches **`>= 2.5×` baseline median** (min `10 bps` floor) OR **`3` consecutive broker rejects**:
1. System sets `slip_circuit_tripped = TRUE`, halts new entries for that `(strategy_id, broker_id, underlying)`, logs a forensic row in `oms_execution_incident_log`, and sends `C12 P1`.
2. Check `GET /api/v1/oms/incidents?severity=P1` and `GET /api/v1/analytics/ws-lane-health` to separate broker latency / thin orderbook spikes from wide `MPP` collars or feed lag.
3. Run the C20 Incident-to-Drill WAL Sanitizer against `wal_segment_ref` to capture the regression fixture (`sanitized_drill_ref`).
4. Leave the strategy paused for the session unless root cause is resolved externally (e.g., broker API recovered) and re-enable cleanly after review.

### 11.4 (d) Bad RL Policy Instant Rollback (`D18`)
Whenever a newly promoted `CQL`/`IQL`/`LinUCB`/Thompson policy breaches live drift (`2×` expected drawdown, `DR-OPE` live proxy `< 0` over rolling `10` days, or anomalous sizing):
```bash
# Instant zero-TOTP safety brake — reverts immediately to last TOTP-signed incumbent (0 code deploy!)
curl -sfS -X POST "http://127.0.0.1:3000/api/v1/rl/rollback/${BAD_POLICY_ID}" \
  -H "Content-Type: application/json" \
  -H "X-Idempotency-Key: rl-rb-$(date +%s)" \
  -H "X-CSRF-Token: ${TF_CSRF_TOKEN}" \
  -d '{"reason":"Live slippage/drawdown drift breached; revert to last signed incumbent"}'
```
1. Confirm `tf.rl.policy.changed` broadcast updated `GET /api/v1/rl/closed-loop/status` and `C09` now points to `restored_policy_id`.
2. Verify `rl_ope_evaluations` flags the reverted model and C14 `global_n` remains strictly monotonic (`global_n_after >= global_n_before`).
3. Quarantine the bad `manifest_id` and re-run Saturday `DAG_ML_LOOP2` + `LOOP3` (`DR-OPE` `95%` LCB `> 0`, 5-regime `>= -5%`, `ECE <= 0.04`, fresh `20d` Paper probation) before any future re-promotion.

### 11.5 (e) `08:45 IST` Pre-Market Funds Check & Fail-Closed Recovery (`RACE-25`, `D19`)
1. Confirm `sys.premarket_risk_derive` wrote `funds_fetch_status = 'OK_FRESH'` and `opening_entries_allowed = TRUE` for all healthy live brokers via `GET /api/v1/risk/premarket-plan`.
2. If any broker shows `PARTIAL_FAILURE` or `STALE_FAIL_CLOSED`: keep new entries blocked on that broker (DB check constraint enforces `opening_entries_allowed = FALSE`). Healthy peers continue trading unaffected.
3. Verify broker portal/API health, trigger one manual atomic funds refresh after issue resolves, confirm `plan_blake3_hex` updates with `OK_FRESH`, and log incident in `app_audit`.

### 11.6 (f) CAS Lockout Window & Hard Auto-Flat Schedule Table (`m0024`)
| Exchange / Segment | Last New Entry (`IST`) | CAS Lockout Window (`IST`) | Hard Auto-Flat Trigger (`IST`) | Broker Cutoff (`IST`) |
|---|---|---|---|---|
| **NSE / BSE `EQ_MIS`** | `14:55 IST` | `15:00–15:30 IST` *(zero new entries)* | **`15:05 IST`** | `15:15–15:25 IST` |
| **NFO / BFO `FNO_MIS` (Expiry ITM)** | `14:45 IST` | `15:00–15:30 IST` *(zero new entries)* | **`15:00 IST`** *(ITM)* / **`15:05 IST`** *(all)* | `15:20–15:25 IST` |
| **MCX `COM_MIS` (US EDT)** | `22:45 IST` | Closing auction blocked *(zero new entries)* | **`22:55 IST`** *(US-DST auto-shifts)* | `23:10–23:20 IST` |

### 11.7 (g) Fyers 3-Strike Rate-Limit Recovery & Top-20 Dispatch Audit (`RACE-26`, `D20`)
1. When `GET /api/v1/risk/rate-limits?broker_id=3` reports `fyers_strike_count = 3` or `backpressure_state = 'RED_COOLDOWN_LOCK'`: halt non-emergency Fyers `Opening`/`ScaleIn` orders immediately while retaining `>= 20%` emergency reserve for close-only flatten.
2. Inspect `broker_conviction_rankings` (`GET /api/v1/conviction/top20`) to verify lower ranks exited cleanly as `SKIPPED_RATE_LIMIT` without starving rank `#1`.
3. Wait out `strike_cooldown_secs` (minimum `60 s`), confirm `http_429_count_1m == 0`, reduce `data_req_per_sec_cap` in `rate_limit_simulation_profiles` if `HIST_BACKFILL` contributed, and resume automatically only after clean health snapshot.

### 11.8 (h) Budget 2026 STT (`0.05%/0.15%`) & Circular Watcher P1 Review Runbook
1. On any `P1` alert from the `4` circular watchers (`NSE_CIRCULAR_RSS`, `BSE_NOTICE_BOARD`, `MCX_CIRCULAR_FEED`, `SEBI_MARGIN_WATCHER`, `07:30 IST` + hourly): open **Risk & Rules -> `04.5` Rule History & Updater Runs** (`GET /api/v1/rules/history`, `GET /api/v1/rules/updater-runs`).
2. Compare `old_value_json` vs `new_value_json` and inspect the archived raw PDF (`raw_pdf_blake3_hex`). **Active fee/tax rules never auto-mutate.**
3. Verify impact against **Budget 2026 STT (`0.05%` futures / `0.15%` options)**, lot size, expiry day, or CAS schedule; approve only with **6-Digit Phone Code (Authenticator App)** (`approved_by_totp = TRUE`), triggering a fresh `Arc<RulesSnapshot>` hash and C18 cost-survival re-check where material.

---

## 12. Incident Command Cheat Sheet

| Symptom | First Command (`< 10 s`) | Escalation / Reference |
|---|---|---|
| Engine hang or rogue orders | `tf-cli kill trip --scope global --mode flatten --reason "<msg>"` | Section 7 (zero TOTP, `< 15 ms`) |
| `tf-watchdog` tripped unexpectedly | `tf-cli kill status` (check `engine_state == 3` and heartbeat age) | Section 7.2–7.4 |
| Broker auth failed at `08:40 IST` | UI -> Brokers -> Reconnect `<Broker>` | Section 4 (`< 30 s`, zero restart) |
| OpenBao sealed after reboot | `bao status` -> `bao operator unseal` | Section 5.2 (never `disable_mlock`) |
| Broker API returning `403` | `docker exec truefill-egress` `/dev/tcp/127.0.0.1/9901` `/ready` + `curl -x $EGRESS_PROXY_URL` | Section 6 |
| Row landed in `*_default` | Run atomic temp-table CTE drain SQL | Section 8.3 (`0` remaining rows) |
| Replay hash mismatch | `tf-cli replay bisect --wal ... --baseline-bin ... --candidate-bin ...` | Section 8.4 (`< 10 s`) |
| Stale host session / lock conflict (`RACE-19`) | `tf-cli status --json` (check `host_session_locks` owner + broker active session) | Section 9.1 (`STALE_HOST_SESSION_LOCK`) |
| Data coverage gap / readiness gate `BLOCKED` | `tf-cli analytics readiness && tf-cli analytics gaps --open` | [C23](../components/C23_data_analytics_and_readiness.md) (`02:45`/`08:40 IST` DAGs) |
| Switching machines offline (Mac or cloud VM) | `tf-cli portable export --to usb_vault_crypt` -> `tf-cli portable import` | Section 9.1 (zero peer networking) |
| SSD free `< 20%` (`P1`) or `< 15%` (`P0`) | `tf-cli archive status` -> prune verified `7d`/`14d`/`30d` Bronze; verify `02:30 IST` Tier-B `>180d` L1 aging, `C14` `90d` memo prune & `90d` PG cold offload | Section 9.2 (`< 2.5 GB` PG; `C21` online) |
| Offboarding Google AI Ultra `20 TB` | `tf-cli archive migrate-off-gdrive --to usb_vault_crypt --verify-blake3` | Section 9.3 (zero lock-in) |
| `08:45 IST` pre-market funds fail / `RACE-25` (`D19`) | `GET /api/v1/risk/premarket-plan` (confirm `STALE_FAIL_CLOSED`) | Section 11.5 (fail-closed per broker) |
| Fyers 3-strike HTTP `429` cooldown (`D20`) | `GET /api/v1/risk/rate-limits?broker_id=3` | Section 11.7 (preserve `>= 20%` flatten reserve) |
| Circular watcher P1 / Budget 2026 STT review | `GET /api/v1/rules/history` & `/api/v1/rules/updater-runs` | Section 11.8 (TOTP required before activation) |
| FY lock returns `409` | Query `tax_recon_diffs` for `MISSING_OPENING_LOT` or `> ₹1` diff | Section 10 (`HG-07`) |
