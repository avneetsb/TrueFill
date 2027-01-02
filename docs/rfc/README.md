# Request for Comments (RFCs)

RFCs propose major design or scope changes before architectural lock-in. Use [RFC_TEMPLATE.md](../templates/RFC_TEMPLATE.md) for new proposals.

## TrueFill Domain RFCs (58 RFCs)

- [Master ADR & RFC Index (`RFC-C01..C23`, `RFC-UI-01..03`)](../adr/ADR_RFC_INDEX.md)

## Scaffold Foundation RFCs

- [RFC-0001: Initial Pure-Rust Enterprise Platform Architecture](0001-initial-architecture.md)

## TrueFill Domain RFC Records (RFC-0002 … RFC-0065)

Every TrueFill domain RFC (64 records: 58 registered component/UI RFCs + 0 unregistered + 6 Phase 5 control-plane RFCs) is published as a standalone file, numbered in registry order. The unified registry is [ADR_RFC_INDEX.md](../adr/ADR_RFC_INDEX.md).

### C01 Brokers

- [RFC-0002: Dynamic Latency-Ranked Broker Priority for Market Data & Certified Execution](0002-dynamic-latency-ranked-broker-priority-for-market-data-and.md) — `RFC-C01-01`
- [RFC-0003: Binary WebSocket Proxy Compression (`zstd` Streaming Frame Mode)](0003-binary-websocket-proxy-compression-zstd-streaming-frame-mode.md) — `RFC-C01-02`
- [RFC-0004: Dynamic Broker Plan-Tier Discovery & Auto-Sharding Across Dhan 20-Depth & Fyers TBT Sockets](0004-dynamic-broker-plan-tier-discovery-and-auto-sharding-across.md) — `RFC-C01-03`

### C02 OMS

- [RFC-0005: Weekly Self-Calibration Governance & Campaign Reproducibility Pinning](0005-weekly-self-calibration-governance-and-campaign.md) — `RFC-C02-01`
- [RFC-0006: Cancel-Before-Net Race Elimination Protocol for Virtual Internal Netting](0006-cancel-before-net-race-elimination-protocol-for-virtual.md) — `RFC-C02-02`
- [RFC-0007: Broker-Native Modify-vs-Cancel-Replace Latency Profiler for Minimal OTR Footprint](0007-broker-native-modify-vs-cancel-replace-latency-profiler-for.md) — `RFC-C02-03`

### C03 RMS

- [RFC-0008: MCX Commodity Tender-Period & Staggered Delivery Guardrails](0008-mcx-commodity-tender-period-and-staggered-delivery.md) — `RFC-C03-01`
- [RFC-0009: Intraday SPAN Parameter Hot-Reload Without Engine Restart](0009-intraday-span-parameter-hot-reload-without-engine-restart.md) — `RFC-C03-02`
- [RFC-0010: Post-Budget-2026 Statutory Cost Engine & Expiry-Day Margin Shock Stress Test](0010-post-budget-2026-statutory-cost-engine-and-expiry-day.md) — `RFC-C03-03`

### C04 Strategy

- [RFC-0011: Provenance-Weighted Fitness Scoring (`REAL` vs `BACKFILL_SYNTH`)](0011-provenance-weighted-fitness-scoring-real-vs-backfill-synth.md) — `RFC-C04-01`
- [RFC-0012: Regime-Stratified IC Feature Selection Prior](0012-regime-stratified-ic-feature-selection-prior.md) — `RFC-C04-02`

### C05 ML

- [RFC-0013: Offline RL Reward Shaping Spec (Aligned Verbatim With C08)](0013-offline-rl-reward-shaping-spec-aligned-verbatim-with-c08.md) — `RFC-C05-01`
- [RFC-0014: Conformal Prediction Intervals for Quantile MAE/MFE Stops](0014-conformal-prediction-intervals-for-quantile-mae-mfe-stops.md) — `RFC-C05-02`
- [RFC-0015: Multi-Step Counterfactual Importance-Weighted Offline RL Advantage Estimation](0015-multi-step-counterfactual-importance-weighted-offline-rl.md) — `RFC-C05-03`

### C06 Regime

- [RFC-0016: Underserved Regime Discovery Feedback Signal to C17 AutoFactory](0016-underserved-regime-discovery-feedback-signal-to-c17.md) — `RFC-C06-01`
- [RFC-0017: Multi-Underlying Cross-Index Regime Consensus](0017-multi-underlying-cross-index-regime-consensus.md) — `RFC-C06-02`

### C07 Position

- [RFC-0018: Cost-Aware Dynamic Delta-Hedge Deadband Sizing](0018-cost-aware-dynamic-delta-hedge-deadband-sizing.md) — `RFC-C07-01`
- [RFC-0019: Intraday Core + Satellite Re-Entry Around Anchored VWAP](0019-intraday-core-plus-satellite-re-entry-around-anchored-vwap.md) — `RFC-C07-02`

### C08 Ledger

- [RFC-0020: Counterfactual Reward Calibration Against Real L5 Slippage & C03 Charges](0020-counterfactual-reward-calibration-against-real-l5-slippage.md) — `RFC-C08-01`
- [RFC-0021: Setup Embedding Schema Versioning & Zero-Downtime Re-Indexing](0021-setup-embedding-schema-versioning-and-zero-downtime-re.md) — `RFC-C08-02`

### C09 Kernel

- [RFC-0022: Multi-Shard Horizontal Scaling Across Apple Silicon Performance Cores](0022-multi-shard-horizontal-scaling-across-apple-silicon.md) — `RFC-C09-01`
- [RFC-0023: Automated Binary-Search Divergence Debugger (`truefill replay bisect`)](0023-automated-binary-search-divergence-debugger-truefill-replay.md) — `RFC-C09-02`

### C10 Rules

- [RFC-0024: Weekly "Market Rules Changelog & Next-30-Day Radar" Operator Card](0024-weekly-market-rules-changelog-and-next-30-day-radar.md) — `RFC-C10-01`
- [RFC-0025: Semi-Automated Exchange Circular PDF Draft Extractor (Human-Gated Only)](0025-semi-automated-exchange-circular-pdf-draft-extractor-human.md) — `RFC-C10-02`
- [RFC-0026: Automated Exchange Circular Diff Pipeline & Multi-Lot Coexistence Replay](0026-automated-exchange-circular-diff-pipeline-and-multi-lot.md) — `RFC-C10-03`

### C11 Jobs

- [RFC-0027: 90-Day Job Checkpoint Retention & C13 Parquet Cold Archival](0027-90-day-job-checkpoint-retention-and-c13-parquet-cold.md) — `RFC-C11-01`
- [RFC-0028: Adaptive Lane 3 Thermal & Memory Pressure Throttling on Apple Silicon](0028-adaptive-lane-3-thermal-and-memory-pressure-throttling-on.md) — `RFC-C11-02`

### C12 Alerts

- [RFC-0029: Distinct Audio & Browser Notification Profiles for P0–P3 in the PWA Cockpit](0029-distinct-audio-and-browser-notification-profiles-for-p0-p3.md) — `RFC-C12-01`
- [RFC-0030: Cross-Device `ACK` & Notification Read-State Synchronization](0030-cross-device-ack-and-notification-read-state-synchronization.md) — `RFC-C12-02`

### C13 Lakehouse

- [RFC-0031: Adaptive Zstd Dictionary Training for Intraday Bronze Binary Streams](0031-adaptive-zstd-dictionary-training-for-intraday-bronze.md) — `RFC-C13-01`
- [RFC-0032: Live Streaming Gold Option-Chain Materialization (1-Second Micro-Greeks)](0032-live-streaming-gold-option-chain-materialization-1-second.md) — `RFC-C13-02`
- [RFC-0033: Automated Cold-Partition Remote-Vault Prefetcher & Learned Zstd Dictionary Rotation Cadence](0033-automated-cold-partition-remote-vault-prefetcher-and.md) — `RFC-C13-03`

### C14 Registry

- [RFC-0034: Behavioral Return-Stream Correlation Deduplication (MinHash / Sketch)](0034-behavioral-return-stream-correlation-deduplication-minhash.md) — `RFC-C14-01`
- [RFC-0035: Cross-Dataset Warm-Start Transfer of Dead-Zone Priors](0035-cross-dataset-warm-start-transfer-of-dead-zone-priors.md) — `RFC-C14-02`

### C15 Compute

- [RFC-0036: Adaptive 2-Second Startup CPU-vs-Metal Crossover Auto-Tuner](0036-adaptive-2-second-startup-cpu-vs-metal-crossover-auto-tuner.md) — `RFC-C15-01`
- [RFC-0037: Shared Deterministic Philox4x32-10 Counter-Based PRNG Across Metal and Rust CPU](0037-shared-deterministic-philox4x32-10-counter-based-prng.md) — `RFC-C15-02`
- [RFC-0038: Battery/Thermal-Aware Cooperative Research Yield & Dynamic Tile Scaling](0038-battery-thermal-aware-cooperative-research-yield-and.md) — `RFC-C15-03`

### C16 Constraints

- [RFC-0039: Declarative Drawdown Step-Down Auto-Scaler](0039-declarative-drawdown-step-down-auto-scaler.md) — `RFC-C16-01`
- [RFC-0040: Scoped Anti-Tilt Cooling Period for Scheduled Loosenings](0040-scoped-anti-tilt-cooling-period-for-scheduled-loosenings.md) — `RFC-C16-02`
- [RFC-0041: High-Conviction Selectivity Floor & Correlation-Capped Intraday Scaling](0041-high-conviction-selectivity-floor-and-correlation-capped.md) — `RFC-C16-03`

### C17 AutoFactory

- [RFC-0042: Diversification-Aware Stage 1 Gap Objective Weighting](0042-diversification-aware-stage-1-gap-objective-weighting.md) — `RFC-C17-01`
- [RFC-0043: Adaptive Overnight Budget Reallocation Across Multiple High-Value Gaps](0043-adaptive-overnight-budget-reallocation-across-multiple-high.md) — `RFC-C17-02`
- [RFC-0044: Automated Sim-to-Paper-to-Live Gap Attribution Scorecard & Drift Trigger](0044-automated-sim-to-paper-to-live-gap-attribution-scorecard.md) — `RFC-C17-03`

### C18 Gates

- [RFC-0045: Batch Kernel-Patch Renewal Dossier](0045-batch-kernel-patch-renewal-dossier.md) — `RFC-C18-01`
- [RFC-0046: Multi-Horizon Regime-Conditioned Decay Baselines](0046-multi-horizon-regime-conditioned-decay-baselines.md) — `RFC-C18-02`

### C19 Kill Switch

- [RFC-0047: External Cloud Dead-Man Heartbeat (Host Power/ISP Blackout Guard)](0047-external-cloud-dead-man-heartbeat-host-power-isp-blackout.md) — `RFC-C19-01`
- [RFC-0048: Broker-Native Kill Switch API Integration](0048-broker-native-kill-switch-api-integration.md) — `RFC-C19-02`

### C20 Chaos

- [RFC-0049: Monthly Live-Shadow Operator Fire Drill](0049-monthly-live-shadow-operator-fire-drill.md) — `RFC-C20-01`
- [RFC-0050: Automated Mutation Testing Gate for Safety Crates](0050-automated-mutation-testing-gate-for-safety-crates.md) — `RFC-C20-02`

### C21 Tax

- [RFC-0051: Multi-Entity / Family PAN Partitioning Inside One TrueFill Installation](0051-multi-entity-family-pan-partitioning-inside-one-truefill.md) — `RFC-C21-01`
- [RFC-0052: Optional Automated Dividend & AIS/TIS JSON Reconciliation Helper](0052-optional-automated-dividend-and-ais-tis-json-reconciliation.md) — `RFC-C21-02`

### C22 Screener

- [RFC-0053: Intraday Volatility-Shock Fast-Track Promotion to Tier-B Watchlist](0053-intraday-volatility-shock-fast-track-promotion-to-tier-b.md) — `RFC-C22-01`
- [RFC-0054: Sector-Concentration Cap & Factor-Neutral Stock F&O Diversification](0054-sector-concentration-cap-and-factor-neutral-stock-f-and-o.md) — `RFC-C22-02`

### C23 Analytics

- [RFC-0055: Unified Gap Classification Taxonomy & One-Click C11 Backfill Orchestration Protocol](0055-unified-gap-classification-taxonomy-and-one-click-c11.md) — `RFC-C23-01`
- [RFC-0056: Option Chain `ATM ± 10` Completeness & Cross-Broker Divergence Scorecard](0056-option-chain-atm-10-completeness-and-cross-broker.md) — `RFC-C23-02`

### UI Cockpit

- [RFC-0057: Read-Only `Cmd+K` Quick Jump & Keyboard Replay Scrubber](0057-read-only-cmd-plus-k-quick-jump-and-keyboard-replay-scrubber.md) — `RFC-UI-01`
- [RFC-0058: Colorblind-Safe High-Contrast Palette Toggle](0058-colorblind-safe-high-contrast-palette-toggle.md) — `RFC-UI-02`
- [RFC-0059: OpenAPI-Backed Journal/Risk/Top-20/Rules Permutation Contract](0059-openapi-backed-journal-risk-top-20-rules-permutation.md) — `RFC-UI-03`

### Phase 5 Control Plane (CP_03)

- [RFC-0060: Zero-Trust Caddy `forward_auth` & Grafana Auth-Proxy Single Sign-On Protocol](0060-zero-trust-caddy-forward-auth-and-grafana-auth-proxy-single.md) — `RFC-CP-01`
- [RFC-0061: `TFVS01` Binary Encrypted Raft Snapshot Envelope & `RACE-32` Atomic USB Protocol](0061-tfvs01-binary-encrypted-raft-snapshot-envelope-and-race-32.md) — `RFC-CP-02`
- [RFC-0062: 300-Second Single-Use PKCE OAuth + CAPTCHA Manual Redirect Fallback & `RACE-27` Mutex](0062-300-second-single-use-pkce-oauth-plus-captcha-manual.md) — `RFC-CP-03`
- [RFC-0063: Non-Blocking `ScrubbedNatsLogLayer` (`RACE-29`) & `150 ms` Batched Log WebSocket Framing](0063-non-blocking-scrubbednatsloglayer-race-29-and-150-ms.md) — `RFC-CP-04`
- [RFC-0064: Pure-Rust COSE ES256/EdDSA WebAuthn Passkey Ceremony (`0` `openssl-sys`)](0064-pure-rust-cose-es256-eddsa-webauthn-passkey-ceremony-0.md) — `RFC-CP-05`
- [RFC-0065: Integrated `C23` Stage-4 Live Readiness Control-Plane Verification Contract](0065-integrated-c23-stage-4-live-readiness-control-plane.md) — `RFC-CP-06`
