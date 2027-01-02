#![forbid(unsafe_code)]
//! Shared library surface for `api-gateway` Phase 2 OMS, policy, OOB kill, and approval gates
//! governance route modules plus deterministic HTTP integration-test harnesses
//! (`tf-p2-f1-t5`, `tf-p2-f3-t5`, `tf-p2-f5-t6`, `tf-p2-f6-t4`).

use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use app_audit::{AuditStore, InMemoryAuditStore};
use app_cache::{CacheStore, InMemoryCache};
use app_config::AppConfig;
use app_core::SecretString;
use app_events::{EventPublisher, RecordingPublisher};
use app_notify::channels::LoopbackEmailAdapter;
use app_notify::dispatcher::{AlertDispatcher, DispatcherConfig, InMemoryNotificationStore};
use axum::{Router, extract::FromRef, middleware as axum_middleware};
use tf_rules::RulesSnapshotHandle;
use tf_shm::ShmKillLatch;
use utoipa_axum::router::OpenApiRouter;

/// External control-plane client adapters (OpenBao Transit Ed25519 signer).
pub mod clients;

/// Auth global deny-by-default zero-trust authentication middleware (`tf-p5-f1-t09`, `ARCH-15`).
#[path = "middleware/zero_trust.rs"]
pub mod zero_trust;

/// global auth, rotating dual-cookie sessions, passkeys, lockout & API keys (`tf-p5-f1-t09`).
#[path = "routes/auth.rs"]
pub mod auth;

/// OpenBao Secret Vault Control Center REST & status WS routes (`tf-p5-f2-t07`).
#[path = "routes/vault.rs"]
pub mod vault;

/// Option Chain, Payoff Preview, Underlying Catalog & Lakehouse Quality routes (`03.1`–`03.10`, `19.3`).
#[path = "routes/option_chain.rs"]
pub mod option_chain;

/// Broker Integration Hub REST & auth-events routes (`tf-p5-f3-t07`).
#[path = "routes/brokers.rs"]
pub mod brokers;

/// Unified Observability Monitor REST & 150ms batched WS routes (`tf-p5-f4-t08`).
#[path = "routes/monitor.rs"]
pub mod monitor;

/// 17-View Global Command Palette Search & Inbound Webhook Audit routes (`tf-p5-f5-t04`).
#[path = "routes/search_and_webhooks.rs"]
pub mod search_and_webhooks;

/// C23 Historical & Live Data Analytics REST & WebSocket routes (`Paper 13.1`–`13.9`).
#[path = "routes/analytics.rs"]
pub mod analytics;

/// Re-exported Phase 5 route namespace so `routes::<mod>::tests::` test paths match verbatim.
pub mod routes {
    pub use crate::{analytics, auth, brokers, monitor, search_and_webhooks, vault};
}

/// OMS HMAC webhook ingress and Semi-Auto Action Center approval routes.
#[path = "routes/oms.rs"]
pub mod oms;

/// Unified Approvals & Alerts (`/action-center`, Paper `04.1`–`04.9` + `19.2`) routes.
#[path = "routes/action_center.rs"]
pub mod action_center;

/// Policy Engine dry-run, runtime-state, and Anti-Tilt activation routes.
#[path = "routes/policies.rs"]
pub mod policies;

/// Indian RMS, SPAN, Stress Matrix, read-only What-If, Limit Profiles & Risk Overview routes.
#[path = "routes/rms.rs"]
pub mod rms;

/// Kill switch unthrottled OOB emergency kill proxy and 2-step authenticated TOTP re-arm routes.
#[path = "routes/oob_kill.rs"]
pub mod oob_kill;

/// Parameterized PostgreSQL repository for governance dossiers and approvals.
#[path = "routes/governance_pg.rs"]
pub mod governance_pg;

/// Lifecycle & Broker Approval Gates dossier, approval, revocation, and matrix routes.
#[path = "routes/governance.rs"]
pub mod governance;

/// OMS/Alerting Read-only execution-protection snapshot, redacted incidents, and P0–P2 alert routes.
#[path = "routes/execution_protection.rs"]
pub mod execution_protection;

/// Strictly read-only chaos scorecards route (`tf-p2-f8-t1`, zero fault-injection endpoints).
#[path = "routes/chaos.rs"]
pub mod chaos;

/// Compute backend status and 5-kernel parity self-test routes (`tf-p3-f2-t4`).
#[path = "routes/compute.rs"]
pub mod compute;

/// Single-host hardware profile, auto-scaling, portable backup vault, session-lock takeover,
/// zero-loss cloud offboarding, and restore drills routes (Paper Page 14: `14.1`–`14.9`).
#[path = "routes/host.rs"]
pub mod host;

/// Permutation search registry coverage, counters, trials, invalidation & memo stats (`tf-p3-f3-t5`).
#[path = "routes/registry.rs"]
pub mod registry;

/// Strategy Discovery campaigns, StrategyIr, and 6-stage gauntlet routes (`tf-p3-f4-t4`, `tf-p3-f4-t5`).
#[path = "routes/strategies.rs"]
pub mod strategies;

/// Managed position tranches and adjustment P&L attribution routes (`tf-p3-f5-t5`).
#[path = "routes/positions.rs"]
pub mod positions;

/// Decision Ledger replay, HNSW similarity, post-mortem, tagging, and export routes (`tf-p3-f6-t5`, `tf-p3-f7-t4`).
#[path = "routes/ledger.rs"]
pub mod ledger;

/// Trade Journal rollups, calendar heatmap, timing counterfactuals & comparison routes (`tf-p3-f7-t7`).
#[path = "routes/journal.rs"]
pub mod journal;

/// Host-native Local AI Engine (`Splash` & `oMLX`) read, SSRF-safe probe & audited config (`tf-p3-f10-t3`).
#[path = "routes/ai_engine.rs"]
pub mod ai_engine;

/// Parameterized PostgreSQL repository for ML, Regime, AutoFactory & RL tables.
#[path = "routes/ml_pg.rs"]
pub mod ml_pg;

/// ML scorecards/drift/clear-fallback, regime state, & AutoFactory routes (`tf-p4-f2..f4`).
#[path = "routes/ml.rs"]
pub mod ml;

/// Indian ITR Tax CSV import, summary, expenses, TOTP FY lock & 8-file CA ZIP routes (`tf-p4-f6..f7`).
#[path = "routes/tax.rs"]
pub mod tax;

/// Closed-Loop RL, DR-OPE, weekly learning briefs & `RACE-24` rollback routes (`tf-p4-f10-t6..t7`).
#[path = "routes/rl_closed_loop.rs"]
pub mod rl_closed_loop;

/// Typed OpenAPI 3.1 read-only endpoints backing the 38 UI permutations (`tf-p4-f11-t1`).
#[path = "routes/permutations.rs"]
pub mod permutations;

/// Home Operator Command Center routes (`02.1`–`02.11`: header snapshot, P&L, positions, orders).
#[path = "routes/home.rs"]
pub mod home;

/// Daily Tasks & Storage Command Center routes (`06.1`–`06.9`: checklist, DAG, DLQ, tiering, pins, ledger).
#[path = "routes/daily_tasks.rs"]
pub mod daily_tasks;

/// Parameterized PostgreSQL repository for C22 Symbol Picker screener state (`m0039`).
#[path = "routes/screener_pg.rs"]
pub mod screener_pg;

/// C22 Autonomous Instrument Screener & Symbol Picker routes (`Paper 12.1`–`12.9`).
#[path = "routes/screener.rs"]
pub mod screener;

static TEST_SHM_SEQ: AtomicU64 = AtomicU64::new(1);

/// Lightweight state composing Phase 2 sub-routers for integration tests.
#[derive(Clone)]
pub struct Phase2GatewayState {
    /// OMS webhook & approval state.
    pub oms: oms::OmsGatewayState,
    /// Unified Approvals & Alerts Action Center state.
    pub action_center: action_center::ActionCenterGatewayState,
    /// policy & Anti-Tilt state.
    pub policies: policies::PoliciesGatewayState,
    /// OOB kill & 2-step TOTP re-arm state.
    pub oob_kill: oob_kill::OobKillGatewayState,
    /// governance dossier, Ed25519 cert & matrix state.
    pub governance: governance::GovernanceGatewayState,
    /// OMS/alerting execution-protection read-only state.
    pub execution_protection: execution_protection::ExecutionProtectionGatewayState,
    /// read-only chaos scorecards state.
    pub chaos: chaos::ChaosScorecardsGatewayState,
    /// compute status & parity self-test state.
    pub compute: compute::ComputeGatewayState,
    /// Single-host profile, portable backup vault, session lock & restore drills state.
    pub host: host::HostGatewayState,
    /// permutation search registry state.
    pub registry: registry::RegistryGatewayState,
    /// strategy discovery & gauntlet state.
    pub strategies: strategies::StrategiesGatewayState,
    /// managed position tranches & attribution state.
    pub positions: positions::PositionsGatewayState,
    /// decision ledger replay & similarity state.
    pub ledger: ledger::LedgerGatewayState,
    /// trade journal rollups & comparison state.
    pub journal: journal::JournalGatewayState,
    /// Host-native Local AI Engine (`Splash` & `oMLX`) state.
    pub ai_engine: ai_engine::AiEngineGatewayState,
    /// ML, Regime, & AutoFactory state.
    pub ml: ml::MlGatewayState,
    /// Indian ITR Tax state.
    pub tax: tax::TaxGatewayState,
    /// Closed-Loop RL, DR-OPE & `RACE-24` policy router state.
    pub rl_closed_loop: rl_closed_loop::RlClosedLoopGatewayState,
    /// Global Auth & Zero-Trust perimeter state.
    pub auth: auth::AuthGatewayState,
    /// OpenBao Secret Vault Control Center state.
    pub vault: vault::VaultGatewayState,
    /// Broker Integration Hub state.
    pub brokers: brokers::BrokersHubGatewayState,
    /// Unified Observability Monitor state.
    pub monitor: monitor::MonitorGatewayState,
    /// 17-View Search & Inbound Webhook Audit state.
    pub search_and_webhooks: search_and_webhooks::SearchAndWebhooksGatewayState,
    /// C23 Historical & Live Data Analytics state.
    pub analytics: analytics::AnalyticsGatewayState,
    /// Option Chain & Lakehouse Quality state.
    pub option_chain: option_chain::OptionChainGatewayState,
    /// Home Operator Command Center state (`02.1`–`02.11`).
    pub home: home::HomeGatewayState,
    /// Daily Tasks & Storage state (`06.1`–`06.9`).
    pub daily_tasks: daily_tasks::DailyTasksGatewayState,
    /// Indian RMS, stress matrix, What-If & limit profiles state.
    pub rms: rms::RmsGatewayState,
    /// Live/DB-backed permutation endpoints state (Pre-Market, Top-20, CAS, Rate Limits).
    pub permutations: permutations::PermutationsGatewayState,
    /// C22 Autonomous Instrument Screener & Symbol Picker state (`Paper 12.1`–`12.9`).
    pub screener: screener::ScreenerGatewayState,
    /// Shared compliance audit store.
    pub audit: Arc<dyn AuditStore>,
}

impl FromRef<Phase2GatewayState> for screener::ScreenerGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.screener.clone()
    }
}

impl FromRef<Phase2GatewayState> for Arc<dyn AuditStore> {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        Arc::clone(&input.audit)
    }
}

impl FromRef<Phase2GatewayState> for rms::RmsGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.rms.clone()
    }
}

impl FromRef<Phase2GatewayState> for permutations::PermutationsGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.permutations.clone()
    }
}

impl FromRef<Phase2GatewayState> for home::HomeGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.home.clone()
    }
}

impl FromRef<Phase2GatewayState> for daily_tasks::DailyTasksGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.daily_tasks.clone()
    }
}

impl FromRef<Phase2GatewayState> for option_chain::OptionChainGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.option_chain.clone()
    }
}

impl FromRef<Phase2GatewayState> for auth::AuthGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.auth.clone()
    }
}

impl FromRef<Phase2GatewayState> for vault::VaultGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.vault.clone()
    }
}

impl FromRef<Phase2GatewayState> for brokers::BrokersHubGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.brokers.clone()
    }
}

impl FromRef<Phase2GatewayState> for monitor::MonitorGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.monitor.clone()
    }
}

impl FromRef<Phase2GatewayState> for search_and_webhooks::SearchAndWebhooksGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.search_and_webhooks.clone()
    }
}

impl FromRef<Phase2GatewayState> for analytics::AnalyticsGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.analytics.clone()
    }
}

impl FromRef<Phase2GatewayState> for tax::TaxGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.tax.clone()
    }
}

impl FromRef<Phase2GatewayState> for rl_closed_loop::RlClosedLoopGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.rl_closed_loop.clone()
    }
}

impl FromRef<Phase2GatewayState> for ml::MlGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.ml.clone()
    }
}

impl FromRef<Phase2GatewayState> for ai_engine::AiEngineGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.ai_engine.clone()
    }
}

impl FromRef<Phase2GatewayState> for ledger::LedgerGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.ledger.clone()
    }
}

impl FromRef<Phase2GatewayState> for journal::JournalGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.journal.clone()
    }
}

impl FromRef<Phase2GatewayState> for strategies::StrategiesGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.strategies.clone()
    }
}

impl FromRef<Phase2GatewayState> for positions::PositionsGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.positions.clone()
    }
}

impl FromRef<Phase2GatewayState> for compute::ComputeGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.compute.clone()
    }
}

impl FromRef<Phase2GatewayState> for host::HostGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.host.clone()
    }
}

impl FromRef<Phase2GatewayState> for registry::RegistryGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.registry.clone()
    }
}

impl FromRef<Phase2GatewayState> for chaos::ChaosScorecardsGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.chaos.clone()
    }
}

impl FromRef<Phase2GatewayState> for oms::OmsGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.oms.clone()
    }
}

impl FromRef<Phase2GatewayState> for action_center::ActionCenterGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.action_center.clone()
    }
}

impl FromRef<Phase2GatewayState> for policies::PoliciesGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.policies.clone()
    }
}

impl FromRef<Phase2GatewayState> for oob_kill::OobKillGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.oob_kill.clone()
    }
}

impl FromRef<Phase2GatewayState> for governance::GovernanceGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.governance.clone()
    }
}

impl FromRef<Phase2GatewayState> for execution_protection::ExecutionProtectionGatewayState {
    fn from_ref(input: &Phase2GatewayState) -> Self {
        input.execution_protection.clone()
    }
}

/// Complete deterministic integration-test fixture returned by [`build_phase2_test_gateway`].
pub struct Phase2TestGateway {
    /// Axum router wrapped with `require_auth_with_revocation` and `observe_router`.
    pub app: Router,
    /// Gateway configuration (includes `owner_api_key` and `webhook_signing_secret`).
    pub config: Arc<AppConfig>,
    /// Shared OMS state (secrets, approval queue, RMS/policy engine /kill switch freshness gates).
    pub oms: oms::OmsGatewayState,
    /// Shared unified Action Center state (`04.1`–`04.9` + `19.2`).
    pub action_center: action_center::ActionCenterGatewayState,
    /// Shared Policies state (active policy, dry-run source, DB outage switch, market rules probe mode).
    pub policies: policies::PoliciesGatewayState,
    /// Shared OOB kill & re-arm state.
    pub oob_kill: oob_kill::OobKillGatewayState,
    /// Isolated POSIX SHM kill latch mapped for this test gateway (unlinked on drop).
    pub shm_latch: Arc<ShmKillLatch>,
    /// Shared governance state (dossiers, `CertCache`, `margin_feed`, `rev_epoch`).
    pub governance: governance::GovernanceGatewayState,
    /// Shared OMS/alerting execution-protection snapshot & incidents state.
    pub execution_protection: execution_protection::ExecutionProtectionGatewayState,
    /// Deterministic local Ed25519 signer handle with OpenBao outage drill toggle (`set_available`).
    pub local_signer: Arc<clients::openbao_signer::LocalEd25519CertSigner>,
    /// Recording NATS event publisher (`tf.policy.updated`, `tf.kill.latch`, `tf.certs.updated`).
    pub events: Arc<RecordingPublisher>,
    /// In-memory compliance audit store.
    pub audit: Arc<InMemoryAuditStore>,
    /// In-memory notification store.
    pub alert_store: Arc<InMemoryNotificationStore>,
    /// Shared Indian ITR Tax state.
    pub tax: tax::TaxGatewayState,
    /// Shared Closed-Loop RL & `RACE-24` policy router state.
    pub rl_closed_loop: rl_closed_loop::RlClosedLoopGatewayState,
    /// Shared global auth & session state.
    pub auth: auth::AuthGatewayState,
    /// Shared OpenBao secret vault state.
    pub vault: vault::VaultGatewayState,
    /// Shared Broker Integration Hub state.
    pub brokers: brokers::BrokersHubGatewayState,
    /// Shared Unified Observability Monitor state.
    pub monitor: monitor::MonitorGatewayState,
    /// Shared 17-View Search & Inbound Webhook Audit state.
    pub search_and_webhooks: search_and_webhooks::SearchAndWebhooksGatewayState,
    /// Shared C23 Historical & Live Data Analytics state.
    pub analytics: analytics::AnalyticsGatewayState,
    /// Shared Home Operator Command Center state.
    pub home: home::HomeGatewayState,
    /// Shared Indian RMS state.
    pub rms: rms::RmsGatewayState,
    /// Shared live permutations state.
    pub permutations: permutations::PermutationsGatewayState,
    /// Shared C22 screener state.
    pub screener: screener::ScreenerGatewayState,
}

/// Build an isolated, zero-network Axum router serving all Phase 2–5 endpoints with auth strict
/// cookie + `tf_ak_*` enforcement (`strict_session_only = true`, zero static owner API key bypass).
pub fn build_auth_strict_test_gateway() -> Result<Phase2TestGateway, String> {
    build_test_gateway_inner(true)
}

/// Build an isolated, zero-network Axum router serving all Phase 2–5 endpoints.
///
/// # Panics
/// Does not panic; returns an error only if the seeded rules snapshot or test SHM fails to initialize.
pub fn build_phase2_test_gateway() -> Result<Phase2TestGateway, String> {
    build_test_gateway_inner(false)
}

fn build_test_gateway_inner(strict_session_only: bool) -> Result<Phase2TestGateway, String> {
    let mut cfg = AppConfig::for_tests();
    cfg.service_name = "api-gateway".to_string();
    cfg.webhook_signing_secret = Some(SecretString::new("whsec-phase2-oms-test-secret-01"));
    let test_root = std::env::temp_dir().join(format!(
        "tf_gw_machine_test_{}_{}",
        std::process::id(),
        TEST_SHM_SEQ.load(Ordering::Relaxed)
    ));
    cfg.tf_usb_vault_dir = test_root.join("usb_vault").to_string_lossy().to_string();
    cfg.tf_backup_dir = test_root.join("backups").to_string_lossy().to_string();
    let config = Arc::new(cfg);

    let cache: Arc<dyn CacheStore> = Arc::new(InMemoryCache::default());
    let events = Arc::new(RecordingPublisher::default());
    let event_pub: Arc<dyn EventPublisher> = events.clone();
    let audit = Arc::new(InMemoryAuditStore::default());
    let audit_dyn: Arc<dyn AuditStore> = audit.clone();

    let rules_snapshot = tf_rules::seeds::build_seeded_2021_2026_snapshot()
        .map_err(|e| format!("seeded market rules snapshot failed: {e}"))?;
    let rules = Arc::new(RulesSnapshotHandle::new(rules_snapshot));
    let option_chain_state = option_chain::OptionChainGatewayState::new(
        Arc::clone(&rules),
        Arc::clone(&audit_dyn),
        Arc::clone(&event_pub),
    );

    let alert_store = Arc::new(InMemoryNotificationStore::default());
    let alert_dispatcher = Arc::new(AlertDispatcher::new(
        alert_store.clone(),
        vec![Arc::new(LoopbackEmailAdapter::new("owner@truefill.local"))],
        DispatcherConfig::default(),
    ));

    let seq = TEST_SHM_SEQ.fetch_add(1, Ordering::Relaxed);
    let shm_name = format!("/tfgw_{:x}_{seq}", std::process::id());
    let shm_latch = Arc::new(
        ShmKillLatch::create_new(&shm_name, true)
            .map_err(|e| format!("test shm create failed ({shm_name}): {e}"))?,
    );
    shm_latch.reset_all();

    let local_signer = governance::GovernanceGatewayState::default_local_signer(&config);

    let oms_state = oms::OmsGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        Arc::clone(&audit_dyn),
    );
    let policies_state = policies::PoliciesGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        Arc::clone(&event_pub),
        Arc::clone(&audit_dyn),
        Arc::clone(&rules),
        Arc::clone(&alert_dispatcher),
    );
    let execution_protection_state =
        execution_protection::ExecutionProtectionGatewayState::new(Arc::clone(&alert_dispatcher));
    let chaos_state = chaos::ChaosScorecardsGatewayState::default();
    let compute_state = compute::ComputeGatewayState::new();
    let registry_state = registry::RegistryGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        Arc::clone(&audit_dyn),
    );
    let strategies_state = strategies::StrategiesGatewayState::new(Arc::clone(&audit_dyn));
    let positions_state = positions::PositionsGatewayState::new();
    let ledger_state = ledger::LedgerGatewayState::new(Arc::clone(&audit_dyn));
    let journal_state =
        journal::JournalGatewayState::new(Arc::clone(&audit_dyn), Arc::clone(&event_pub));
    let http_pool = app_pools::HttpClientPool::build(&config)
        .map_err(|e| format!("test http pool failed: {e}"))?;
    let ai_engine_state =
        ai_engine::AiEngineGatewayState::new(&config, http_pool.clone(), Arc::clone(&audit_dyn));
    let auth_state = auth::AuthGatewayState::new(&config, Arc::clone(&cache));
    let host_state = host::HostGatewayState::new(
        Arc::clone(&config),
        auth_state.clone(),
        Arc::clone(&cache),
        Arc::clone(&audit_dyn),
        Some(Arc::clone(&alert_dispatcher)),
    );
    let ml_state = ml::MlGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        Arc::clone(&event_pub),
        Arc::clone(&audit_dyn),
    )
    .with_auth_gateway(auth_state.clone())
    .with_alert_dispatcher(Arc::clone(&alert_dispatcher));
    let tax_state = tax::TaxGatewayState::new(Arc::clone(&config), Arc::clone(&audit_dyn));
    let rl_closed_loop_state = rl_closed_loop::RlClosedLoopGatewayState::new(
        Arc::clone(&audit_dyn),
        Arc::clone(&event_pub),
    );
    let snap_dir =
        std::env::temp_dir().join(format!("tf_gw_vault_snaps_{seq}_{}", std::process::id()));
    let vault_state = vault::VaultGatewayState::new(&config, auth_state.clone(), snap_dir);
    let brokers_state = brokers::BrokersHubGatewayState::new(
        &config,
        http_pool.clone(),
        Arc::clone(&cache),
        Arc::clone(&event_pub),
        auth_state.clone(),
    );
    let monitor_state = monitor::MonitorGatewayState::new(&config, http_pool, Arc::clone(&cache));
    let registry_state = registry_state.with_auth(auth_state.clone());
    let strategies_state = strategies_state
        .with_events(Arc::clone(&event_pub))
        .with_cache(Arc::clone(&cache))
        .with_brokers(brokers_state.clone())
        .with_ml(ml_state.clone())
        .with_registry(registry_state.clone())
        .with_positions(positions_state.clone())
        .with_oms(oms_state.clone());
    let screener_state = screener::ScreenerGatewayState::default()
        .with_cache(Arc::clone(&cache))
        .with_events(Arc::clone(&event_pub));
    let search_and_webhooks_state = search_and_webhooks::SearchAndWebhooksGatewayState::new(
        brokers_state.clone(),
        vault_state.clone(),
        monitor_state.clone(),
    )
    .with_ml_state(ml_state.clone())
    .with_tax_state(tax_state.clone())
    .with_strategies(strategies_state.clone())
    .with_screener(screener_state.clone())
    .with_ledger(ledger_state.clone());
    let oob_kill_state = oob_kill::OobKillGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        Arc::clone(&event_pub),
        Arc::clone(&audit_dyn),
        Some(Arc::clone(&shm_latch)),
    );
    let oms_state = oms_state
        .with_auth_gateway(auth_state.clone())
        .with_oob_kill(oob_kill_state.clone())
        .with_alert_dispatcher(Arc::clone(&alert_dispatcher))
        .with_webhooks(search_and_webhooks_state.clone());
    let governance_state = governance::GovernanceGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        Arc::clone(&event_pub),
        Arc::clone(&audit_dyn),
        local_signer.clone(),
    )
    .with_auth_gateway(auth_state.clone())
    .with_alert_dispatcher(Arc::clone(&alert_dispatcher));
    let action_center_state = action_center::ActionCenterGatewayState::new(
        oms_state.clone(),
        oob_kill_state.clone(),
        governance_state.clone(),
        execution_protection_state.clone(),
        brokers_state.clone(),
        search_and_webhooks_state.clone(),
        Arc::clone(&alert_dispatcher),
        Arc::clone(&audit_dyn),
        Arc::clone(&cache),
        Arc::clone(&event_pub),
    );

    let home_state = home::HomeGatewayState::new(
        oob_kill_state.clone(),
        auth_state.clone(),
        policies_state.clone(),
        Arc::clone(&rules),
        None,
        Arc::clone(&cache),
        Arc::clone(&audit_dyn),
        Arc::clone(&event_pub),
    );

    let rms_state = rms::RmsGatewayState::new(
        Arc::clone(&cache),
        Arc::clone(&event_pub),
        Arc::clone(&audit_dyn),
        Arc::clone(&rules),
        brokers_state.clone(),
        policies_state.clone(),
        execution_protection_state.clone(),
        auth_state.clone(),
    );
    let permutations_state = permutations::PermutationsGatewayState::new(
        Arc::clone(&rules),
        brokers_state.clone(),
        execution_protection_state.clone(),
    )
    .with_tax(tax_state.clone());

    let daily_tasks_state = daily_tasks::DailyTasksGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&audit_dyn),
        Arc::clone(&event_pub),
        auth_state.clone(),
        monitor_state.clone(),
    );

    let analytics_state = analytics::AnalyticsGatewayState::default()
        .with_cache(Arc::clone(&cache))
        .with_events(Arc::clone(&event_pub))
        .with_audit(Arc::clone(&audit_dyn))
        .with_rules(Arc::clone(&rules))
        .with_control_plane(
            vault_state.clone(),
            brokers_state.clone(),
            monitor_state.clone(),
            auth_state.clone(),
        )
        .with_lakehouse(
            std::path::PathBuf::from(&config.tf_lakehouse_dir),
            config.readiness_cache_ttl_secs,
        );

    let state = Phase2GatewayState {
        home: home_state.clone(),
        daily_tasks: daily_tasks_state,
        screener: screener_state.clone(),
        audit: Arc::clone(&audit_dyn),
        oms: oms_state.clone(),
        action_center: action_center_state.clone(),
        policies: policies_state.clone(),
        rms: rms_state.clone(),
        permutations: permutations_state.clone(),
        oob_kill: oob_kill_state.clone(),
        governance: governance_state.clone(),
        execution_protection: execution_protection_state.clone(),
        chaos: chaos_state,
        compute: compute_state,
        host: host_state,
        registry: registry_state,
        strategies: strategies_state,
        positions: positions_state,
        ledger: ledger_state,
        journal: journal_state,
        ai_engine: ai_engine_state,
        ml: ml_state,
        tax: tax_state.clone(),
        rl_closed_loop: rl_closed_loop_state.clone(),
        auth: auth_state.clone(),
        vault: vault_state.clone(),
        brokers: brokers_state.clone(),
        monitor: monitor_state.clone(),
        search_and_webhooks: search_and_webhooks_state.clone(),
        analytics: analytics_state.clone(),
        option_chain: option_chain_state,
    };

    let zt_state = zero_trust::ZeroTrustMiddlewareState {
        auth: auth_state.clone(),
        config: Arc::clone(&config),
        strict_session_only,
    };

    let (router, _) = OpenApiRouter::new()
        .merge(auth::router::<Phase2GatewayState>())
        .merge(vault::router::<Phase2GatewayState>())
        .merge(brokers::router::<Phase2GatewayState>())
        .merge(monitor::router::<Phase2GatewayState>())
        .merge(search_and_webhooks::router::<Phase2GatewayState>())
        .merge(analytics::router::<Phase2GatewayState>())
        .merge(option_chain::router::<Phase2GatewayState>())
        .merge(oms::router::<Phase2GatewayState>())
        .merge(action_center::router::<Phase2GatewayState>())
        .merge(policies::router::<Phase2GatewayState>())
        .merge(rms::router::<Phase2GatewayState>())
        .merge(oob_kill::router::<Phase2GatewayState>())
        .merge(governance::router::<Phase2GatewayState>())
        .merge(execution_protection::router::<Phase2GatewayState>())
        .merge(chaos::router::<Phase2GatewayState>())
        .merge(compute::router::<Phase2GatewayState>())
        .merge(host::router::<Phase2GatewayState>())
        .merge(registry::router::<Phase2GatewayState>())
        .merge(strategies::router::<Phase2GatewayState>())
        .merge(positions::router::<Phase2GatewayState>())
        .merge(ledger::router::<Phase2GatewayState>())
        .merge(journal::router::<Phase2GatewayState>())
        .merge(ai_engine::router::<Phase2GatewayState>())
        .merge(ml::router::<Phase2GatewayState>())
        .merge(tax::router::<Phase2GatewayState>())
        .merge(rl_closed_loop::router::<Phase2GatewayState>())
        .merge(permutations::router::<Phase2GatewayState>())
        .merge(home::router::<Phase2GatewayState>())
        .merge(daily_tasks::router::<Phase2GatewayState>())
        .merge(screener::router::<Phase2GatewayState>())
        .split_for_parts();

    let app = app_http::observe_router(
        router
            .layer(axum_middleware::from_fn_with_state(
                zt_state,
                zero_trust::zero_trust_middleware,
            ))
            .with_state(state),
        "api-gateway",
    );

    Ok(Phase2TestGateway {
        app,
        config,
        oms: oms_state,
        action_center: action_center_state,
        policies: policies_state,
        oob_kill: oob_kill_state,
        shm_latch,
        governance: governance_state,
        execution_protection: execution_protection_state,
        local_signer,
        events,
        audit,
        alert_store,
        tax: tax_state,
        rl_closed_loop: rl_closed_loop_state,
        auth: auth_state,
        vault: vault_state,
        brokers: brokers_state,
        monitor: monitor_state,
        search_and_webhooks: search_and_webhooks_state,
        analytics: analytics_state,
        home: home_state,
        rms: rms_state,
        permutations: permutations_state,
        screener: screener_state,
    })
}
