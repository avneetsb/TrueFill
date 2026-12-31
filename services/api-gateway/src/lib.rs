#![forbid(unsafe_code)]
//! Shared library surface for `api-gateway` Phase 2 OMS, C16 policy, C19 OOB kill, and C18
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
use app_notify::dispatcher::{C12Dispatcher, DispatcherConfig, InMemoryNotificationStore};
use axum::{Router, extract::FromRef, middleware as axum_middleware};
use tf_rules::RulesSnapshotHandle;
use tf_shm::ShmKillLatch;
use utoipa_axum::router::OpenApiRouter;

/// External control-plane client adapters (OpenBao Transit Ed25519 signer).
pub mod clients;

/// C27 global deny-by-default zero-trust authentication middleware (`tf-p5-f1-t09`, `ARCH-15`).
#[path = "middleware/zero_trust.rs"]
pub mod zero_trust;

/// C27 global auth, rotating dual-cookie sessions, passkeys, lockout & API keys (`tf-p5-f1-t09`).
#[path = "routes/auth.rs"]
pub mod auth;

/// C25 OpenBao Secret Vault Control Center REST & status WS routes (`tf-p5-f2-t07`).
#[path = "routes/vault.rs"]
pub mod vault;

/// C24 Broker Integration Hub REST & auth-events routes (`tf-p5-f3-t07`).
#[path = "routes/brokers.rs"]
pub mod brokers;

/// C26 Unified Observability Monitor REST & 150ms batched WS routes (`tf-p5-f4-t08`).
#[path = "routes/monitor.rs"]
pub mod monitor;

/// 17-View Global Command Palette Search & Inbound Webhook Audit routes (`tf-p5-f5-t04`).
#[path = "routes/search_and_webhooks.rs"]
pub mod search_and_webhooks;

/// Re-exported Phase 5 route namespace so `routes::<mod>::tests::` test paths match verbatim.
pub mod routes {
    pub use crate::{auth, brokers, monitor, search_and_webhooks, vault};
}

/// C02 OMS HMAC webhook ingress and Semi-Auto Action Center approval routes.
#[path = "routes/oms.rs"]
pub mod oms;

/// C16 Policy Engine dry-run, runtime-state, and Anti-Tilt activation routes.
#[path = "routes/policies.rs"]
pub mod policies;

/// C19 unthrottled OOB emergency kill proxy and 2-step authenticated TOTP re-arm routes.
#[path = "routes/oob_kill.rs"]
pub mod oob_kill;

/// C18 Lifecycle & Broker Approval Gates dossier, approval, revocation, and matrix routes.
#[path = "routes/governance.rs"]
pub mod governance;

/// C02/C12 Read-only execution-protection snapshot, redacted incidents, and P0–P2 alert routes.
#[path = "routes/execution_protection.rs"]
pub mod execution_protection;

/// C20 Strictly read-only chaos scorecards route (`tf-p2-f8-t1`, zero fault-injection endpoints).
#[path = "routes/chaos.rs"]
pub mod chaos;

/// C15 Compute backend status and 5-kernel parity self-test routes (`tf-p3-f2-t4`).
#[path = "routes/compute.rs"]
pub mod compute;

/// C14 Permutation search registry coverage, counters, trials, invalidation & memo stats (`tf-p3-f3-t5`).
#[path = "routes/registry.rs"]
pub mod registry;

/// C04 Strategy Discovery campaigns, StrategyIr, and 6-stage gauntlet routes (`tf-p3-f4-t4`, `tf-p3-f4-t5`).
#[path = "routes/strategies.rs"]
pub mod strategies;

/// C07 Managed position tranches and adjustment P&L attribution routes (`tf-p3-f5-t5`).
#[path = "routes/positions.rs"]
pub mod positions;

/// C08 Decision Ledger replay, HNSW similarity, post-mortem, tagging, and export routes (`tf-p3-f6-t5`, `tf-p3-f7-t4`).
#[path = "routes/ledger.rs"]
pub mod ledger;

/// C08 Trade Journal rollups, calendar heatmap, timing counterfactuals & comparison routes (`tf-p3-f7-t7`).
#[path = "routes/journal.rs"]
pub mod journal;

/// Host-native Local AI Engine (`Splash` & `oMLX`) read, SSRF-safe probe & audited config (`tf-p3-f10-t3`).
#[path = "routes/ai_engine.rs"]
pub mod ai_engine;

/// C05 ML scorecards/drift/clear-fallback, C06 regime state, & C17 AutoFactory routes (`tf-p4-f2..f4`).
#[path = "routes/ml.rs"]
pub mod ml;

/// C21 Indian ITR Tax CSV import, summary, expenses, TOTP FY lock & 8-file CA ZIP routes (`tf-p4-f6..f7`).
#[path = "routes/tax.rs"]
pub mod tax;

/// Closed-Loop RL, DR-OPE, weekly learning briefs & `RACE-24` rollback routes (`tf-p4-f10-t6..t7`).
#[path = "routes/rl_closed_loop.rs"]
pub mod rl_closed_loop;

/// Typed OpenAPI 3.1 read-only endpoints backing the 38 UI permutations (`tf-p4-f11-t1`).
#[path = "routes/permutations.rs"]
pub mod permutations;

static TEST_SHM_SEQ: AtomicU64 = AtomicU64::new(1);

/// Lightweight state composing Phase 2 sub-routers for integration tests.
#[derive(Clone)]
pub struct Phase2GatewayState {
    /// C02 OMS webhook & approval state.
    pub oms: oms::OmsGatewayState,
    /// C16 policy & Anti-Tilt state.
    pub policies: policies::PoliciesGatewayState,
    /// C19 OOB kill & 2-step TOTP re-arm state.
    pub oob_kill: oob_kill::OobKillGatewayState,
    /// C18 governance dossier, Ed25519 cert & matrix state.
    pub governance: governance::GovernanceGatewayState,
    /// C02/C12 execution-protection read-only state.
    pub execution_protection: execution_protection::ExecutionProtectionGatewayState,
    /// C20 read-only chaos scorecards state.
    pub chaos: chaos::ChaosScorecardsGatewayState,
    /// C15 compute status & parity self-test state.
    pub compute: compute::ComputeGatewayState,
    /// C14 permutation search registry state.
    pub registry: registry::RegistryGatewayState,
    /// C04 strategy discovery & gauntlet state.
    pub strategies: strategies::StrategiesGatewayState,
    /// C07 managed position tranches & attribution state.
    pub positions: positions::PositionsGatewayState,
    /// C08 decision ledger replay & similarity state.
    pub ledger: ledger::LedgerGatewayState,
    /// C08 trade journal rollups & comparison state.
    pub journal: journal::JournalGatewayState,
    /// Host-native Local AI Engine (`Splash` & `oMLX`) state.
    pub ai_engine: ai_engine::AiEngineGatewayState,
    /// C05 ML, C06 Regime, & C17 AutoFactory state.
    pub ml: ml::MlGatewayState,
    /// C21 Indian ITR Tax state.
    pub tax: tax::TaxGatewayState,
    /// Closed-Loop RL, DR-OPE & `RACE-24` policy router state.
    pub rl_closed_loop: rl_closed_loop::RlClosedLoopGatewayState,
    /// C27 Global Auth & Zero-Trust perimeter state.
    pub auth: auth::AuthGatewayState,
    /// C25 OpenBao Secret Vault Control Center state.
    pub vault: vault::VaultGatewayState,
    /// C24 Broker Integration Hub state.
    pub brokers: brokers::BrokersHubGatewayState,
    /// C26 Unified Observability Monitor state.
    pub monitor: monitor::MonitorGatewayState,
    /// 17-View Search & Inbound Webhook Audit state.
    pub search_and_webhooks: search_and_webhooks::SearchAndWebhooksGatewayState,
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
    /// Shared OMS state (secrets, approval queue, C03/C16/C18/C19 freshness gates).
    pub oms: oms::OmsGatewayState,
    /// Shared Policies state (active policy, dry-run source, DB outage switch, C10 probe mode).
    pub policies: policies::PoliciesGatewayState,
    /// Shared C19 OOB kill & re-arm state.
    pub oob_kill: oob_kill::OobKillGatewayState,
    /// Isolated POSIX SHM kill latch mapped for this test gateway (unlinked on drop).
    pub shm_latch: Arc<ShmKillLatch>,
    /// Shared C18 governance state (dossiers, `CertCache`, `margin_feed`, `rev_epoch`).
    pub governance: governance::GovernanceGatewayState,
    /// Shared C02/C12 execution-protection snapshot & incidents state.
    pub execution_protection: execution_protection::ExecutionProtectionGatewayState,
    /// Deterministic local Ed25519 signer handle with OpenBao outage drill toggle (`set_available`).
    pub local_signer: Arc<clients::openbao_signer::LocalEd25519CertSigner>,
    /// Recording NATS event publisher (`tf.policy.updated`, `tf.kill.latch`, `tf.certs.updated`).
    pub events: Arc<RecordingPublisher>,
    /// In-memory compliance audit store.
    pub audit: Arc<InMemoryAuditStore>,
    /// In-memory C12 notification store.
    pub c12_store: Arc<InMemoryNotificationStore>,
    /// Shared C21 Indian ITR Tax state.
    pub tax: tax::TaxGatewayState,
    /// Shared Closed-Loop RL & `RACE-24` policy router state.
    pub rl_closed_loop: rl_closed_loop::RlClosedLoopGatewayState,
    /// Shared C27 global auth & session state.
    pub auth: auth::AuthGatewayState,
    /// Shared C25 OpenBao secret vault state.
    pub vault: vault::VaultGatewayState,
    /// Shared C24 Broker Integration Hub state.
    pub brokers: brokers::BrokersHubGatewayState,
    /// Shared C26 Unified Observability Monitor state.
    pub monitor: monitor::MonitorGatewayState,
    /// Shared 17-View Search & Inbound Webhook Audit state.
    pub search_and_webhooks: search_and_webhooks::SearchAndWebhooksGatewayState,
}

/// Build an isolated, zero-network Axum router serving all Phase 2–5 endpoints with C27 strict
/// cookie + `tf_ak_*` enforcement (`strict_session_only = true`, zero static owner API key bypass).
pub fn build_c27_strict_test_gateway() -> Result<Phase2TestGateway, String> {
    build_test_gateway_inner(true)
}

/// Build an isolated, zero-network Axum router serving all Phase 2–5 endpoints.
///
/// # Panics
/// Does not panic; returns an error only if the seeded C10 rules snapshot or test SHM fails to initialize.
pub fn build_phase2_test_gateway() -> Result<Phase2TestGateway, String> {
    build_test_gateway_inner(false)
}

fn build_test_gateway_inner(strict_session_only: bool) -> Result<Phase2TestGateway, String> {
    let mut cfg = AppConfig::for_tests();
    cfg.service_name = "api-gateway".to_string();
    cfg.webhook_signing_secret = Some(SecretString::new("whsec-phase2-oms-test-secret-01"));
    let config = Arc::new(cfg);

    let cache: Arc<dyn CacheStore> = Arc::new(InMemoryCache::default());
    let events = Arc::new(RecordingPublisher::default());
    let event_pub: Arc<dyn EventPublisher> = events.clone();
    let audit = Arc::new(InMemoryAuditStore::default());
    let audit_dyn: Arc<dyn AuditStore> = audit.clone();

    let rules_snapshot = tf_rules::seeds::build_seeded_2021_2026_snapshot()
        .map_err(|e| format!("seeded C10 snapshot failed: {e}"))?;
    let rules = Arc::new(RulesSnapshotHandle::new(rules_snapshot));

    let c12_store = Arc::new(InMemoryNotificationStore::default());
    let c12_dispatcher = Arc::new(C12Dispatcher::new(
        c12_store.clone(),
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
        rules,
        Arc::clone(&c12_dispatcher),
    );
    let execution_protection_state =
        execution_protection::ExecutionProtectionGatewayState::new(c12_dispatcher);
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
    let ml_state = ml::MlGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        Arc::clone(&event_pub),
        Arc::clone(&audit_dyn),
    );
    let tax_state = tax::TaxGatewayState::new(Arc::clone(&config), Arc::clone(&audit_dyn));
    let rl_closed_loop_state = rl_closed_loop::RlClosedLoopGatewayState::new(
        Arc::clone(&audit_dyn),
        Arc::clone(&event_pub),
    );
    let auth_state = auth::AuthGatewayState::new(&config, Arc::clone(&cache));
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
    let search_and_webhooks_state = search_and_webhooks::SearchAndWebhooksGatewayState::new(
        brokers_state.clone(),
        vault_state.clone(),
        monitor_state.clone(),
    );
    let oob_kill_state = oob_kill::OobKillGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        Arc::clone(&event_pub),
        Arc::clone(&audit_dyn),
        Some(Arc::clone(&shm_latch)),
    );
    let governance_state = governance::GovernanceGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        event_pub,
        audit_dyn,
        local_signer.clone(),
    );

    let state = Phase2GatewayState {
        oms: oms_state.clone(),
        policies: policies_state.clone(),
        oob_kill: oob_kill_state.clone(),
        governance: governance_state.clone(),
        execution_protection: execution_protection_state.clone(),
        chaos: chaos_state,
        compute: compute_state,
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
        .merge(oms::router::<Phase2GatewayState>())
        .merge(policies::router::<Phase2GatewayState>())
        .merge(oob_kill::router::<Phase2GatewayState>())
        .merge(governance::router::<Phase2GatewayState>())
        .merge(execution_protection::router::<Phase2GatewayState>())
        .merge(chaos::router::<Phase2GatewayState>())
        .merge(compute::router::<Phase2GatewayState>())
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
        policies: policies_state,
        oob_kill: oob_kill_state,
        shm_latch,
        governance: governance_state,
        execution_protection: execution_protection_state,
        local_signer,
        events,
        audit,
        c12_store,
        tax: tax_state,
        rl_closed_loop: rl_closed_loop_state,
        auth: auth_state,
        vault: vault_state,
        brokers: brokers_state,
        monitor: monitor_state,
        search_and_webhooks: search_and_webhooks_state,
    })
}
