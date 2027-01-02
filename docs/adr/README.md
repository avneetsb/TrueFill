# Architecture Decision Records (ADRs)

ADRs capture durable architectural decisions and trade-offs. Use [ADR_TEMPLATE.md](../templates/ADR_TEMPLATE.md) when adding a new record.

## TrueFill Domain ADRs (93 ADRs)

- [Master ADR & RFC Index (`ADR-C01..C23`, `ADR-UI-01..06`)](ADR_RFC_INDEX.md)
- [Historical Decision Ledger](../context/DECISION_LEDGER.md)

## Accepted Scaffold Foundation ADRs

- [ADR-0001: Single-Machine Hybrid Database Stack](0001-database-stack.md)
- [ADR-0002: Valkey (BSD-3-Clause) as Redis-Compatible Cache](0002-redis-valkey-cache.md)
- [ADR-0003: OpenBao Dedicated Secret Manager](0003-openbao-secret-manager.md)
- [ADR-0004: NATS JetStream for Event & Queue Management](0004-nats-jetstream-events.md)
- [ADR-0005: Isolated Ingress (Caddy) and Egress (Envoy) Containers](0005-ingress-egress-isolation.md)
- [ADR-0006: Enforced Centralized Connection Pooling (`app-pools`)](0006-enforced-connection-pooling.md)

## TrueFill Domain ADR Records (ADR-0007 … ADR-0120)

Every TrueFill domain ADR (114 records: 94 registered component/UI ADRs + 0 unregistered + 20 Phase 5 control-plane ADRs) is published as a standalone file, numbered in registry order. The unified registry is [ADR_RFC_INDEX.md](ADR_RFC_INDEX.md); each owning spec keeps the original heading with a pointer to the extracted record.

### C01 Brokers

- [ADR-0007: Fixed-Point `Price(i64)` (`1e-4`) and 128-Byte Aligned 256-Byte `TickL5`](0007-fixed-point-price-i64-1e-4-and-128-byte-aligned-256-byte.md) — `ADR-C01-01`
- [ADR-0008: Multi-Broker Live Aggregation Before Black-76 Synthetic Backfill](0008-multi-broker-live-aggregation-before-black-76-synthetic.md) — `ADR-C01-02`
- [ADR-0009: OpenBao Secrets + Strict Anti-CAPTCHA Manual Fallback](0009-openbao-secrets-plus-strict-anti-captcha-manual-fallback.md) — `ADR-C01-03`
- [ADR-0010: Three Segment-Locked Brokers (`Dhan=F&O`, `Zerodha=EQ`, `Fyers=MCX`) — Removing Redundant AngelOne & Upstox](0010-three-segment-locked-brokers-dhan-f-and-o-zerodha-eq-fyers.md) — `ADR-C01-04`
- [ADR-0011: Segregated 4-Lane Broker Streaming (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`) & Plan-Tiered Load Distribution](0011-segregated-4-lane-broker-streaming-exec-hot-quorum-peer.md) — `ADR-C01-05`

### C02 OMS

- [ADR-0012: Single Compiled OMS Core with Swappable `ExecutionVenue` & `OmsStateStore`](0012-single-compiled-oms-core-with-swappable-executionvenue-and.md) — `ADR-C02-01`
- [ADR-0013: Mandatory 11-State FSM with Explicit `Ambiguous` Reconciliation State](0013-mandatory-11-state-fsm-with-explicit-ambiguous.md) — `ADR-C02-02`
- [ADR-0014: Default-On Hedge-First Basket Execution & Pre-Trade SEBI STP Netting](0014-default-on-hedge-first-basket-execution-and-pre-trade-sebi.md) — `ADR-C02-03`
- [ADR-0015: Mandatory Collared Marketable Limit Orders (`MPP`) & Exchange-Resident `Disaster SL-L` Mirror (Zero Blind Market Orders / Zero Unprotected Disconnects)](0015-mandatory-collared-marketable-limit-orders-mpp-and-exchange.md) — `ADR-C02-04`
- [ADR-0016: Deterministic Partial-Fill Chase Ladder, SEBI OTR Hard Brake (`35:1`), Orphan-Hedge Unwind & Realized-Slippage Circuit Breaker](0016-deterministic-partial-fill-chase-ladder-sebi-otr-hard-brake.md) — `ADR-C02-05`
- [ADR-0017: Zero CAS Windows, Strict Contiguous Intraday Sessions & Unified Backtest Rate-Limit Governor](0017-zero-cas-windows-strict-contiguous-intraday-sessions-and.md) — `ADR-C02-06`

### C03 RMS

- [ADR-0018: Dual-Truth Margin Enforcement (`max(Local SPAN, Live Broker Margin)`)](0018-dual-truth-margin-enforcement-max-local-span-live-broker.md) — `ADR-C03-01`
- [ADR-0019: Fixed-Point `i128 -> Paise(i64)` Charge Arithmetic Sourced from C10](0019-fixed-point-i128-paise-i64-charge-arithmetic-sourced-from.md) — `ADR-C03-02`
- [ADR-0020: Deterministic 4-Snapshot SEBI Peak-Margin Modeling Inside Backtests](0020-deterministic-4-snapshot-sebi-peak-margin-modeling-inside.md) — `ADR-C03-03`
- [ADR-0021: Zero Assumed Live Capital — Authoritative Live Broker Funds, Margin, Positions & Holdings Gate](0021-zero-assumed-live-capital-authoritative-live-broker-funds.md) — `ADR-C03-04`
- [ADR-0022: 100% Pure Intraday `MIS` Mandate, Exact Short Margin Rules & `08:45 IST` Pre-Market Per-Broker Risk Derivation](0022-100-pure-intraday-mis-mandate-exact-short-margin-rules-and.md) — `ADR-C03-05`

### C04 Strategy

- [ADR-0023: Typed, Dimension-Checked `StrategyIr` DAG Over Generated Code](0023-typed-dimension-checked-strategyir-dag-over-generated-code.md) — `ADR-C04-01`
- [ADR-0024: Mandatory Cumulative Global Trial Count `N` Inside DSR](0024-mandatory-cumulative-global-trial-count-n-inside-dsr.md) — `ADR-C04-02`
- [ADR-0025: Strict Causal Confirmation Lag (`k_confirm`) Over Zero-Lag Peak Labeling](0025-strict-causal-confirmation-lag-k-confirm-over-zero-lag-peak.md) — `ADR-C04-03`

### C05 ML

- [ADR-0026: Strategy-Conditioned Meta-Labeling Over Raw Directional Price Prediction](0026-strategy-conditioned-meta-labeling-over-raw-directional.md) — `ADR-C05-01`
- [ADR-0027: Non-Blocking Automatic Fallback to Base C04 Rules](0027-non-blocking-automatic-fallback-to-base-c04-rules.md) — `ADR-C05-02`
- [ADR-0028: In-Process Compiled Rust GBDT Evaluator for Live P-Core Inference](0028-in-process-compiled-rust-gbdt-evaluator-for-live-p-core.md) — `ADR-C05-03`
- [ADR-0029: Safe Closed-Loop Offline RL (`CQL`/`IQL` + Contextual Bandits), Doubly-Robust OPE 95% LCB & 5-Regime Anti-Catastrophic-Forgetting Gate](0029-safe-closed-loop-offline-rl-cql-iql-plus-contextual-bandits.md) — `ADR-C05-04`

### C06 Regime

- [ADR-0030: Probabilistic Forward-Only Vectors + Hysteresis Over Binary Regime Rules](0030-probabilistic-forward-only-vectors-plus-hysteresis-over.md) — `ADR-C06-01`
- [ADR-0031: Asymmetric BOCPD Shock Bypass (Fast Brake, Slow Gas Pedal)](0031-asymmetric-bocpd-shock-bypass-fast-brake-slow-gas-pedal.md) — `ADR-C06-02`
- [ADR-0032: Normal-Inverse-Gamma Affinity Shrinkage + Correlation-Capped Vol Targeting](0032-normal-inverse-gamma-affinity-shrinkage-plus-correlation.md) — `ADR-C06-03`

### C07 Position

- [ADR-0033: Decreasing House-Money Pyramiding & Default Anti-Martingale Block](0033-decreasing-house-money-pyramiding-and-default-anti.md) — `ADR-C07-01`
- [ADR-0034: Discrete C08 Ledger Attribution for Every Adjustment Event](0034-discrete-c08-ledger-attribution-for-every-adjustment-event.md) — `ADR-C07-02`
- [ADR-0035: Exact Integer Paise Risk-Lock Math Over Floating-Point PnL Checks](0035-exact-integer-paise-risk-lock-math-over-floating-point-pnl.md) — `ADR-C07-03`

### C08 Ledger

- [ADR-0036: Record Skipped Signals Alongside Taken Trades with Burst Coalescing](0036-record-skipped-signals-alongside-taken-trades-with-burst.md) — `ADR-C08-01`
- [ADR-0037: Dual Store: PostgreSQL 17 + `pgvector` for Interactive Replay and Parquet Gold for Offline RL](0037-dual-store-postgresql-17-plus-pgvector-for-interactive.md) — `ADR-C08-02`
- [ADR-0038: Telescoping Integer Attribution Waterfall with Zero-Paise Invariant Gate](0038-telescoping-integer-attribution-waterfall-with-zero-paise.md) — `ADR-C08-03`
- [ADR-0039: Institutional Trade Journal Rollups, Bidirectional Entry/Exit Timing Counterfactuals & RL Evolution Tracking (< 20 MB/yr)](0039-institutional-trade-journal-rollups-bidirectional-entry.md) — `ADR-C08-04`

### C09 Kernel

- [ADR-0040: Single-Threaded Pure Functional Core (`step`) with Swappable Outer I/O Shells](0040-single-threaded-pure-functional-core-step-with-swappable.md) — `ADR-C09-01`
- [ADR-0041: Compile-Time `syn` AST Nondeterminism Guard & `BTreeMap`-Only Kernel State](0041-compile-time-syn-ast-nondeterminism-guard-and-btreemap-only.md) — `ADR-C09-02`
- [ADR-0042: Dual-Tier WAL Durability (Local Binary `TFWL` + NATS JetStream Mirror) & Recorded Live ML Timeouts](0042-dual-tier-wal-durability-local-binary-tfwl-plus-nats.md) — `ADR-C09-03`

### C10 Rules

- [ADR-0043: PostgreSQL 17 `EXCLUDE USING gist` Bi-Temporal Tables (`valid_range` + `known_range`)](0043-postgresql-17-exclude-using-gist-bi-temporal-tables-valid.md) — `ADR-C10-01`
- [ADR-0044: Independent Per-`(Exchange, Segment)` Calendars with Dynamic IANA US-DST MCX Close](0044-independent-per-exchange-segment-calendars-with-dynamic.md) — `ADR-C10-02`
- [ADR-0045: Compiled Immutable `Arc<RulesSnapshot>` with Blake3 Hash Pinning](0045-compiled-immutable-arc-rulessnapshot-with-blake3-hash.md) — `ADR-C10-03`
- [ADR-0046: 5-Year Historical Rules Corpus (`2021–2026+`), CAS/Contiguous Windows & 18-Source Autonomous Rules Collector](0046-5-year-historical-rules-corpus-2021-2026-plus-cas.md) — `ADR-C10-04`

### C11 Jobs

- [ADR-0047: Extend Native `app-jobs` (Postgres `SKIP LOCKED`) Over External Orchestrator](0047-extend-native-app-jobs-postgres-skip-locked-over-external.md) — `ADR-C11-01`
- [ADR-0048: Mandatory Live-Market & Resource-Pressure Preemption for Lane 3 Heavy Research](0048-mandatory-live-market-and-resource-pressure-preemption-for.md) — `ADR-C11-02`
- [ADR-0049: Monotonic Fencing Token (`lease_token`) on Every Checkpoint Commit](0049-monotonic-fencing-token-lease-token-on-every-checkpoint.md) — `ADR-C11-03`

### C12 Alerts

- [ADR-0050: Dual-Path P0 Direct-Fire Bypass + Durable C11 Failover Queue](0050-dual-path-p0-direct-fire-bypass-plus-durable-c11-failover.md) — `ADR-C12-01`
- [ADR-0051: Numeric Allowlist + Single-Use Nonce + Existing `api-gateway` Gates for Two-Way Controls](0051-numeric-allowlist-plus-single-use-nonce-plus-existing-api.md) — `ADR-C12-02`
- [ADR-0052: Compile-Time Enforced `RedactedText` Newtype Pre-Persistence Gate](0052-compile-time-enforced-redactedtext-newtype-pre-persistence.md) — `ADR-C12-03`

### C13 Lakehouse

- [ADR-0053: Embedded Arrow + Zstd Parquet + Apache DataFusion Instead of External OLAP DB](0053-embedded-arrow-plus-zstd-parquet-plus-apache-datafusion.md) — `ADR-C13-01`
- [ADR-0054: Mandatory Immutable Bronze Layer Prior to All Transformations](0054-mandatory-immutable-bronze-layer-prior-to-all.md) — `ADR-C13-02`
- [ADR-0055: Dual-Plane NATS Core (Live C09) + JetStream (`TF_TICKS_LIVE` / `TF_BROKER_EVENTS`)](0055-dual-plane-nats-core-live-c09-plus-jetstream-tf-ticks-live.md) — `ADR-C13-03`
- [ADR-0056: Lossless `CompactL5Codec` v2 + Zero Materialized Synthetic L5 On Disk + Pluggable Zero-Lock-In Tiered Vault *(Storage budget superseded by `ADR-C13-05`)*](0056-lossless-compactl5codec-v2-plus-zero-materialized-synthetic.md) — `ADR-C13-04`
- [ADR-0057: Ultra-Lean `~20 GB/yr` Storage: Gold Feature Virtualization, `Float16` Non-Monetary Analytics, Tier-B `> 180d` `CompactL1Summary` Aging & C14 Memo TTL *(Storage budget superseded by `ADR-C13-06`)*](0057-ultra-lean-20-gb-yr-storage-gold-feature-virtualization.md) — `ADR-C13-05`
- [ADR-0058: Ultra-Lean `~14 GB/yr` Storage v2: Lossless `DeltaTickDedup`, `>90d` Outer-Wing Option Aging (`ATM ± 6`) & Cold `>180d` `ZSTD(19)` Delta Packing *(Storage budget superseded by `ADR-C13-07`)*](0058-ultra-lean-14-gb-yr-storage-v2-lossless-deltatickdedup-90d.md) — `ADR-C13-06`
- [ADR-0059: Honest Top-20 Intraday Storage Budget (`~15 GB/yr` live / `~29 GB` 5-yr bootstrap / `<= 45 GB` cap)](0059-honest-top-20-intraday-storage-budget-15-gb-yr-live-29-gb-5.md) — `ADR-C13-07`

### C14 Registry

- [ADR-0060: Strictly Monotonic Global Trial Counter `N` Enforced by PostgreSQL Trigger](0060-strictly-monotonic-global-trial-counter-n-enforced-by.md) — `ADR-C14-01`
- [ADR-0061: 7-Pass Canonical AST Hashing with Explicit Version-Dimension Columns](0061-7-pass-canonical-ast-hashing-with-explicit-version.md) — `ADR-C14-02`
- [ADR-0062: Atomic PostgreSQL Lease Claim Paired with Valkey O(1) Read-Through Cache](0062-atomic-postgresql-lease-claim-paired-with-valkey-o-1-read.md) — `ADR-C14-03`

### C15 Compute

- [ADR-0063: Hybrid Native macOS ARM64 Workers + Docker Compose Stateful Infrastructure](0063-hybrid-native-macos-arm64-workers-plus-docker-compose.md) — `ADR-C15-01`
- [ADR-0064: `f32` Metal GPU Screening Paired with Mandatory `i64`/`f64` CPU Final Verification](0064-f32-metal-gpu-screening-paired-with-mandatory-i64-f64-cpu.md) — `ADR-C15-02`
- [ADR-0065: `16_384`-Byte Page-Aligned Arrow Buffers and `128`-Byte Cache-Line SPSC Rings](0065-16-384-byte-page-aligned-arrow-buffers-and-128-byte-cache.md) — `ADR-C15-03`
- [ADR-0066: Automatic Unknown-Host Hardware Detection & Continuous Scaling (`Metal` vs `CpuSimdBackend`)](0066-automatic-unknown-host-hardware-detection-and-continuous.md) — `ADR-C15-04`
- [ADR-0067: Host-Native OpenAI-Compatible Local AI Engines (`Splash` & `oMLX`) With Shared MLX Checkpoints Over Mandatory Docker Ollama](0067-host-native-openai-compatible-local-ai-engines-splash-and.md) — `ADR-C15-05`

### C16 Constraints

- [ADR-0068: Risk-Reducing Orders Exempt From Entry Throttles](0068-risk-reducing-orders-exempt-from-entry-throttles.md) — `ADR-C16-01`
- [ADR-0069: Mandatory `PolicySet` Parameter in `tf-kernel::Kernel::new()`](0069-mandatory-policyset-parameter-in-tf-kernel-kernel-new.md) — `ADR-C16-02`
- [ADR-0070: Pre-Compiled Flat `EffectivePolicyTable` Over Dynamic Tree Traversal](0070-pre-compiled-flat-effectivepolicytable-over-dynamic-tree.md) — `ADR-C16-03`
- [ADR-0071: Single Active Underlying Per Segment-Locked Broker (`MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`)](0071-single-active-underlying-per-segment-locked-broker-max.md) — `ADR-C16-04`
- [ADR-0072: Top-20 Ranked Conviction Ideas Per Broker, Capital-Allocated in Decreasing Conviction Order *(supersedes `ADR-C16-04`)*](0072-top-20-ranked-conviction-ideas-per-broker-capital-allocated.md) — `ADR-C16-05`

### C17 AutoFactory

- [ADR-0073: Autonomous Discovery Through `PAPER_SHADOW`, Human-Sovereign Live Capital](0073-autonomous-discovery-through-paper-shadow-human-sovereign.md) — `ADR-C17-01`
- [ADR-0074: "Zero Winners Is a Valid Result" — Immutable Statistical Thresholds](0074-zero-winners-is-a-valid-result-immutable-statistical.md) — `ADR-C17-02`
- [ADR-0075: Compile-Time, SQL-Role & NATS-ACL Isolation of AutoFactory from Live Paths](0075-compile-time-sql-role-and-nats-acl-isolation-of-autofactory.md) — `ADR-C17-03`
- [ADR-0076: Three-Loop Autonomous Improvement Architecture (Sim-to-Paper-to-Live Auto-Calibrator, Weighted Paper+Live+Journal Offline RL & Journal-Guided Discovery Priors)](0076-three-loop-autonomous-improvement-architecture-sim-to-paper.md) — `ADR-C17-04`

### C18 Gates

- [ADR-0077: Cryptographically Signed 283-Byte Canonical Certificates Over Mutable DB Flags](0077-cryptographically-signed-283-byte-canonical-certificates.md) — `ADR-C18-01`
- [ADR-0078: Asymmetric Authority (Human Gas Pedal, Automatic Brake)](0078-asymmetric-authority-human-gas-pedal-automatic-brake.md) — `ADR-C18-02`
- [ADR-0079: Separate Mutable Revocation Set Rather Than Short-Lived 5-Minute Certs](0079-separate-mutable-revocation-set-rather-than-short-lived-5.md) — `ADR-C18-03`

### C19 Kill Switch

- [ADR-0080: Zero-Friction Trip, Strict 2-Step TOTP + Recon Re-Arm](0080-zero-friction-trip-strict-2-step-totp-plus-recon-re-arm.md) — `ADR-C19-01`
- [ADR-0081: Independent Standalone `tf-watchdog` OS Binary Over In-Process Health Task](0081-independent-standalone-tf-watchdog-os-binary-over-in.md) — `ADR-C19-02`
- [ADR-0082: Single-Word `AtomicU64` Fast-Path Bitmap for Sub-10ns Hot-Path Enforcement](0082-single-word-atomicu64-fast-path-bitmap-for-sub-10ns-hot.md) — `ADR-C19-03`

### C20 Chaos

- [ADR-0083: Mandatory 14-Drill Chaos Gate Before Any Live Capital Deployment *(expanded to 20 drills `D01..D20`)*](0083-mandatory-14-drill-chaos-gate-before-any-live-capital.md) — `ADR-C20-01`
- [ADR-0084: DNS-Resolved Loopback-Only Hard Guard (`IpAddr::is_loopback()`)](0084-dns-resolved-loopback-only-hard-guard-ipaddr-is-loopback.md) — `ADR-C20-02`
- [ADR-0085: Seeded Deterministic Fault Scripts With Full WAL Failure Bundles](0085-seeded-deterministic-fault-scripts-with-full-wal-failure.md) — `ADR-C20-03`

### C21 Tax

- [ADR-0086: Cross-Broker FIFO Keyed by `(pan_entity_id, isin)` With Hard SQL `CHECK (mode = 'LIVE')` & `CHECK (is_virtual_netting = FALSE)`](0086-cross-broker-fifo-keyed-by-pan-entity-id-isin-with-hard-sql.md) — `ADR-C21-01`
- [ADR-0087: Date-Versioned Tax Rules in C10 + Immutable Versioned FY Locking](0087-date-versioned-tax-rules-in-c10-plus-immutable-versioned-fy.md) — `ADR-C21-02`
- [ADR-0088: Exact Integer `Price(i64)` / `Paise(i64)` Accounting With Rational Corporate-Action Rounding](0088-exact-integer-price-i64-paise-i64-accounting-with-rational.md) — `ADR-C21-03`

### C22 Screener

- [ADR-0089: Storage-Budgeted 3-Tier Autonomous Universe Screening *(updated by `ADR-C13-07`: `~15 GB/yr` live / `~29 GB` 5-yr / `<= 45 GB` cap)*](0089-storage-budgeted-3-tier-autonomous-universe-screening.md) — `ADR-C22-01`
- [ADR-0090: Position/Cert-Pinned Anti-Churn Hysteresis Guard (`RACE-20`)](0090-position-cert-pinned-anti-churn-hysteresis-guard-race-20.md) — `ADR-C22-02`
- [ADR-0091: Zero-Tuning Lightweight Edge Probe Isolated From C14 `global_n`](0091-zero-tuning-lightweight-edge-probe-isolated-from-c14-global.md) — `ADR-C22-03`

### C23 Analytics

- [ADR-0092: Dedicated `C23` Data Analytics & 4-Stage Fail-Closed Readiness Gate Component (`crates/tf-analytics`)](0092-dedicated-c23-data-analytics-and-4-stage-fail-closed.md) — `ADR-C23-01`
- [ADR-0093: Zero-Copy Parquet Footer & Manifest Scanning (Zero Duplicated Ticks, `< 15 MB/yr` PG Rollups)](0093-zero-copy-parquet-footer-and-manifest-scanning-zero.md) — `ADR-C23-02`
- [ADR-0094: Separate Coverage Thresholds & Provenance Rules Across Backtest, ML Training, Paper & Live Stages](0094-separate-coverage-thresholds-and-provenance-rules-across.md) — `ADR-C23-03`

### UI Cockpit

- [ADR-0095: Server-Coalesced Live Stream (`150 ms`) & Zero Browser Trading Math](0095-server-coalesced-live-stream-150-ms-and-zero-browser.md) — `ADR-UI-01`
- [ADR-0096: Isolated Sticky Safety Bar Above All Error Boundaries](0096-isolated-sticky-safety-bar-above-all-error-boundaries.md) — `ADR-UI-02`
- [ADR-0097: Strict `NetworkOnly` PWA Rules for Live & Safety Paths](0097-strict-networkonly-pwa-rules-for-live-and-safety-paths.md) — `ADR-UI-03`
- [ADR-0098: Plain-English Non-Technical Visual-First Operator Interface — Zero Internal Spec Identifiers & Bundled Paper Artifacts](0098-plain-english-non-technical-visual-first-operator-interface.md) — `ADR-UI-04`
- [ADR-0099: Full-Page Scrollable Canvas, High-Detail Plain-English Progressive Disclosure & 64-Artboard Exhaustive Coverage *(expanded to `102` screens by `ADR-UI-06`)*](0099-full-page-scrollable-canvas-high-detail-plain-english.md) — `ADR-UI-05`
- [ADR-0100: Zero Manual Custom Trade UI & Exhaustive 102-Screen Full-Page Permutation Spec](0100-zero-manual-custom-trade-ui-and-exhaustive-102-screen-full.md) — `ADR-UI-06`

### C24 Broker Hub

- [ADR-0101: Metadata-Driven Broker Catalog](0101-metadata-driven-broker-catalog.md) — `ADR-C24-01`
- [ADR-0102: Additive `broker_accounts` Schema](0102-additive-broker-accounts-schema.md) — `ADR-C24-02`
- [ADR-0103: Zero-Token NATS Hot-Reload](0103-zero-token-nats-hot-reload.md) — `ADR-C24-03`
- [ADR-0104: Dual-Source SEBI Static IP Consensus](0104-dual-source-sebi-static-ip-consensus.md) — `ADR-C24-04`
- [ADR-0105: Read-Only Probe & Wipe Open-Pos Guard](0105-read-only-probe-and-wipe-open-pos-guard.md) — `ADR-C24-05`

### C25 Secret Vault

- [ADR-0106: Write-Only OpenBao Admin ACL](0106-write-only-openbao-admin-acl.md) — `ADR-C25-01`
- [ADR-0107: `TFVS01` Encrypted USB Raft Snapshots](0107-tfvs01-encrypted-usb-raft-snapshots.md) — `ADR-C25-02`
- [ADR-0108: Fail-Closed Vault Seal Guard](0108-fail-closed-vault-seal-guard.md) — `ADR-C25-03`
- [ADR-0109: Live `ARCH-04` Policy Drift P0 Alarm](0109-live-arch-04-policy-drift-p0-alarm.md) — `ADR-C25-04`
- [ADR-0110: Block `LIVE_ARMED` on Dev-Memory Vault](0110-block-live-armed-on-dev-memory-vault.md) — `ADR-C25-05`

### C26 Observability

- [ADR-0111: Bounded NATS `TF_LOGS` Over Loki/Promtail](0111-bounded-nats-tf-logs-over-loki-promtail.md) — `ADR-C26-01`
- [ADR-0112: Hard `<= 1.28 GB` Observability Cap](0112-hard-1-28-gb-observability-cap.md) — `ADR-C26-02`
- [ADR-0113: Offline Zstd-19 Rolling Log Archive](0113-offline-zstd-19-rolling-log-archive.md) — `ADR-C26-03`
- [ADR-0114: Allowlisted `PromQueryId` + Valkey Fallback](0114-allowlisted-promqueryid-plus-valkey-fallback.md) — `ADR-C26-04`
- [ADR-0115: Dual-Scrubbed Support Bundle & P0 Non-Silence](0115-dual-scrubbed-support-bundle-and-p0-non-silence.md) — `ADR-C26-05`

### C27 Global Auth

- [ADR-0116: Global Deny-by-Default Zero-Trust Layer](0116-global-deny-by-default-zero-trust-layer.md) — `ADR-C27-01`
- [ADR-0117: Vault-Independent Operator Authentication](0117-vault-independent-operator-authentication.md) — `ADR-C27-02`
- [ADR-0118: Rotating Dual-Cookie Sessions + `RACE-30`](0118-rotating-dual-cookie-sessions-plus-race-30.md) — `ADR-C27-03`
- [ADR-0119: Strictly Read-Only Scoped API Keys](0119-strictly-read-only-scoped-api-keys.md) — `ADR-C27-04`
- [ADR-0120: Unified `ui_operator_preferences` Binding](0120-unified-ui-operator-preferences-binding.md) — `ADR-C27-05`
