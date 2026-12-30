#![forbid(unsafe_code)]
//! Shared library surface for `api-gateway` Phase 2 OMS and C16 policy route modules and
//! deterministic HTTP integration-test harnesses (`tf-p2-f1-t5`, `tf-p2-f3-t5`).

use std::sync::Arc;

use app_audit::{AuditStore, InMemoryAuditStore};
use app_auth::{AuthMiddlewareState, AuthProvider, SingleOwnerAuth, require_auth_with_revocation};
use app_cache::{CacheStore, InMemoryCache};
use app_config::AppConfig;
use app_core::SecretString;
use app_events::{EventPublisher, RecordingPublisher};
use app_notify::channels::LoopbackEmailAdapter;
use app_notify::dispatcher::{C12Dispatcher, DispatcherConfig, InMemoryNotificationStore};
use axum::{Router, extract::FromRef, middleware as axum_middleware};
use tf_rules::RulesSnapshotHandle;
use utoipa_axum::router::OpenApiRouter;

/// C02 OMS HMAC webhook ingress and Semi-Auto Action Center approval routes.
#[path = "routes/oms.rs"]
pub mod oms;

/// C16 Policy Engine dry-run, runtime-state, and Anti-Tilt activation routes.
#[path = "routes/policies.rs"]
pub mod policies;

/// Lightweight state composing `oms` and `policies` sub-routers for integration tests.
#[derive(Clone)]
pub struct Phase2GatewayState {
    /// C02 OMS webhook & approval state.
    pub oms: oms::OmsGatewayState,
    /// C16 policy & Anti-Tilt state.
    pub policies: policies::PoliciesGatewayState,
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
    /// Recording NATS event publisher (`tf.policy.updated` verification).
    pub events: Arc<RecordingPublisher>,
    /// In-memory compliance audit store.
    pub audit: Arc<InMemoryAuditStore>,
    /// In-memory C12 notification store.
    pub c12_store: Arc<InMemoryNotificationStore>,
}

/// Build an isolated, zero-network Axum router serving all C02 OMS and C16 Policies endpoints.
///
/// # Panics
/// Does not panic; returns an error only if the seeded C10 rules snapshot fails to initialize.
pub fn build_phase2_test_gateway() -> Result<Phase2TestGateway, String> {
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

    let oms_state = oms::OmsGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        Arc::clone(&audit_dyn),
    );
    let policies_state = policies::PoliciesGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        event_pub,
        audit_dyn,
        rules,
        c12_dispatcher,
    );

    let state = Phase2GatewayState {
        oms: oms_state.clone(),
        policies: policies_state.clone(),
    };

    let auth_provider = Arc::new(SingleOwnerAuth::from_config(&config));
    let auth_mw_state = AuthMiddlewareState {
        auth: auth_provider as Arc<dyn AuthProvider>,
        revocation_cache: Some(cache),
    };

    let (router, _) = OpenApiRouter::new()
        .merge(oms::router::<Phase2GatewayState>())
        .merge(policies::router::<Phase2GatewayState>())
        .split_for_parts();

    let app = app_http::observe_router(
        router
            .layer(axum_middleware::from_fn_with_state(
                auth_mw_state,
                require_auth_with_revocation,
            ))
            .with_state(state),
        "api-gateway",
    );

    Ok(Phase2TestGateway {
        app,
        config,
        oms: oms_state,
        policies: policies_state,
        events,
        audit,
        c12_store,
    })
}
