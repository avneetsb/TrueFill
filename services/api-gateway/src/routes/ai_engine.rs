//! Host-Native Local AI Engine (`Splash` & `oMLX`) Read, SSRF-Safe Probe & Audited Config
//! OpenAPI 3.1 routes (`tf-p3-f10-t3`):
//! - `GET /api/v1/system/ai-engine`
//! - `POST /api/v1/system/ai-engine/probe`
//! - `PUT /api/v1/system/ai-engine`
//!
//! Strictly off-market & zero live broker credentials: every probe URL is reconstructed from
//! a closed allowlist enum of loopback/container hosts (`127.0.0.1`, `localhost`,
//! `host.docker.internal`, `ollama`, `truefill-ollama`) and numeric port (`1..=65535`).

use std::sync::{Arc, RwLock};
use std::time::Duration;

use app_audit::{AuditStore, NewAuditEntry};
use app_config::AppConfig;
use app_core::SecretString;
use app_http::ErrorBody;
use app_llm::{
    DEFAULT_HOST_MLX_MODEL, DEFAULT_HOST_OPENAI_BASE_URL, DEFAULT_SPLASH_DRAFTER_MODEL,
    LlmEnginePreset, parse_openai_models_list,
};
use app_pools::HttpClientPool;
use axum::{
    Json,
    extract::{FromRef, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

/// Closed SSRF-safe allowlist of local/container hostnames permitted for AI engine probing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllowedAiProbeHost {
    /// IPv4 loopback `127.0.0.1`.
    LoopbackV4,
    /// Localhost `localhost`.
    Localhost,
    /// Docker Desktop / Linux `host-gateway` alias `host.docker.internal`.
    HostDockerInternal,
    /// Optional Compose Ollama service `ollama`.
    OllamaService,
    /// Optional Compose Ollama container `truefill-ollama`.
    TruefillOllamaService,
}

impl AllowedAiProbeHost {
    /// Static untainted hostname string.
    #[must_use]
    pub const fn as_static_str(self) -> &'static str {
        match self {
            Self::LoopbackV4 => "127.0.0.1",
            Self::Localhost => "localhost",
            Self::HostDockerInternal => "host.docker.internal",
            Self::OllamaService => "ollama",
            Self::TruefillOllamaService => "truefill-ollama",
        }
    }
}

/// Closed path prefix enum for local OpenAI/Ollama servers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllowedAiPathPrefix {
    /// Standard OpenAI-compatible `/v1` prefix (`/v1/models`).
    OpenAiV1,
    /// Legacy Ollama root prefix (`/api/tags`).
    OllamaApi,
}

impl AllowedAiPathPrefix {
    /// Static untainted discovery path.
    #[must_use]
    pub const fn discovery_path(self) -> &'static str {
        match self {
            Self::OpenAiV1 => "/v1/models",
            Self::OllamaApi => "/api/tags",
        }
    }

    /// Canonical normalized base URL suffix.
    #[must_use]
    pub const fn base_suffix(self) -> &'static str {
        match self {
            Self::OpenAiV1 => "/v1",
            Self::OllamaApi => "",
        }
    }
}

/// Validated, SSRF-safe local AI endpoint parsed into closed untainted components.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValidatedLocalAiTarget {
    /// Closed allowlisted local/container host.
    pub host: AllowedAiProbeHost,
    /// Valid TCP port (`1..=65535`).
    pub port: u16,
    /// Closed discovery path mode.
    pub prefix: AllowedAiPathPrefix,
}

impl ValidatedLocalAiTarget {
    /// Reconstruct normalized untainted base URL string.
    #[must_use]
    pub fn canonical_base_url(self) -> String {
        format!(
            "http://{}:{}{}",
            self.host.as_static_str(),
            self.port,
            self.prefix.base_suffix()
        )
    }

    /// Reconstruct untainted `/v1/models` or `/api/tags` probe URL exclusively from static parts.
    #[must_use]
    pub fn probe_url(self) -> String {
        format!(
            "http://{}:{}{}",
            self.host.as_static_str(),
            self.port,
            self.prefix.discovery_path()
        )
    }
}

/// Parse and strictly validate a local AI endpoint URL against the loopback/host-gateway allowlist.
/// Rejects arbitrary remote hosts, non-HTTP schemes, credentials in URLs, and arbitrary paths.
pub fn validate_local_ai_base_url(
    raw_url: &str,
    preset: LlmEnginePreset,
) -> Result<ValidatedLocalAiTarget, String> {
    let trimmed = raw_url.trim().trim_end_matches('/');
    let rest = trimmed.strip_prefix("http://").ok_or_else(|| {
        "base_url must use http:// on loopback or host.docker.internal".to_string()
    })?;
    if rest.contains('@') || rest.contains('?') || rest.contains('#') {
        return Err(
            "base_url must not contain credentials, query strings, or fragments".to_string(),
        );
    }
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };
    let (host_str, port) = match authority.rsplit_once(':') {
        Some((h, p_str)) => {
            let parsed_port = p_str
                .parse::<u16>()
                .map_err(|_| "base_url contains an invalid TCP port".to_string())?;
            if parsed_port == 0 {
                return Err("base_url port must be >= 1".to_string());
            }
            (h, parsed_port)
        }
        None => {
            let default_port = if preset == LlmEnginePreset::Ollama {
                11_434
            } else {
                8_000
            };
            (authority, default_port)
        }
    };

    let host = match host_str.to_ascii_lowercase().as_str() {
        "127.0.0.1" => AllowedAiProbeHost::LoopbackV4,
        "localhost" => AllowedAiProbeHost::Localhost,
        "host.docker.internal" => AllowedAiProbeHost::HostDockerInternal,
        "ollama" => AllowedAiProbeHost::OllamaService,
        "truefill-ollama" => AllowedAiProbeHost::TruefillOllamaService,
        _ => {
            return Err(
                "only loopback (127.0.0.1, localhost), host.docker.internal, or local ollama hosts are permitted"
                    .to_string(),
            );
        }
    };

    let prefix = match path {
        "" if preset == LlmEnginePreset::Ollama => AllowedAiPathPrefix::OllamaApi,
        "" | "/v1" => AllowedAiPathPrefix::OpenAiV1,
        _ => return Err("base_url path must be empty or /v1".to_string()),
    };

    Ok(ValidatedLocalAiTarget { host, port, prefix })
}

/// Hardware-tiered shared MLX checkpoint recommendation row.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RecommendedMlxTierDto {
    /// Host RAM tier label (`>= 64 GB`, `36-63 GB`, `16-35 GB`).
    pub ram_tier: String,
    /// Shared HuggingFace MLX checkpoint ID reused by both Splash & oMLX.
    pub checkpoint_id: String,
    /// Approximate unified memory footprint.
    pub approx_ram: String,
    /// Recommended host engine & optional Splash drafter note.
    pub engine_note: String,
}

/// Guardrailed off-market job status row shown on Paper `14.10`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GuardrailedAiJobDto {
    /// Plain-English job title (zero spec jargon).
    pub job_name: String,
    /// Verification guardrail protecting downstream systems.
    pub guardrail: String,
    /// Pure-Rust fallback behavior when local AI is stopped or on battery.
    pub pure_rust_fallback: String,
}

/// Response payload for `GET /api/v1/system/ai-engine` and `PUT /api/v1/system/ai-engine`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct LocalAiEngineConfigDto {
    /// Active engine preset (`splash`, `omlx`, `openai_compatible`, `ollama`, `disabled`).
    pub preset: String,
    /// Normalized local/host-gateway endpoint URL.
    pub base_url: String,
    /// Selected model identifier.
    pub model: String,
    /// Strip `<think>...</think>` blocks deterministically prior to JSON Schema parsing.
    pub strip_thinking: bool,
    /// Enforce strict JSON Schema structured outputs.
    pub strict_json_schema: bool,
    /// True when pure-Rust deterministic fallback stays permanently armed.
    pub pure_rust_fallback_active: bool,
    /// Always `false` — LLM endpoints NEVER place orders or read live broker credentials.
    pub live_order_access: bool,
    /// Rewritten container-reachable URL (`host.docker.internal`) when called from Docker.
    #[serde(default)]
    pub effective_container_url: String,
    /// Recommended shared MLX checkpoint for this host's detected memory tier.
    #[serde(default)]
    pub recommended_model: String,
    /// Configured client request ceiling per minute.
    #[serde(default)]
    pub rate_limit_rpm: u32,
    /// Configured request timeout in seconds.
    #[serde(default)]
    pub timeout_secs: u32,
    /// True when an optional local bearer key is configured (key value is never returned).
    #[serde(default)]
    pub has_local_api_key: bool,
    /// True when local AI jobs automatically pause while running on battery.
    #[serde(default)]
    pub ac_only_guardrail: bool,
    /// Timestamp of last reachability probe (RFC-3339), if any.
    #[serde(default)]
    pub last_probe_at: Option<String>,
    /// Result of the most recent reachability probe.
    #[serde(default)]
    pub last_probe_reachable: Option<bool>,
    /// Latency of the most recent probe in milliseconds.
    #[serde(default)]
    pub last_probe_latency_ms: Option<u32>,
    /// Models discovered during the most recent successful probe.
    #[serde(default)]
    pub discovered_models: Vec<String>,
    /// Hardware-tiered shared MLX checkpoint recommendations.
    pub recommended_tiers: Vec<RecommendedMlxTierDto>,
    /// Off-market guardrailed jobs consuming optional local AI.
    pub guardrailed_jobs: Vec<GuardrailedAiJobDto>,
}

/// Request payload for `POST /api/v1/system/ai-engine/probe`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct ProbeAiEngineReqDto {
    /// Optional preset override (`splash`, `omlx`, `openai_compatible`, `ollama`, `disabled`).
    pub preset: Option<String>,
    /// Optional loopback/host-gateway base URL override.
    pub base_url: Option<String>,
}

/// Response payload for `POST /api/v1/system/ai-engine/probe`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProbeAiEngineRespDto {
    /// True iff `/v1/models` (or `/api/tags`) responded HTTP 200 cleanly.
    pub reachable: bool,
    /// Normalized endpoint that was probed.
    pub probed_url: String,
    /// Measured round-trip latency (`ms`).
    pub latency_ms: u32,
    /// Model IDs returned by `/v1/models`.
    pub loaded_models: Vec<String>,
    /// Plain-English status detail.
    pub detail: String,
    /// Always true — pure-Rust deterministic fallback remains ready regardless of probe result.
    pub pure_rust_fallback_ready: bool,
}

/// Request payload for `PUT /api/v1/system/ai-engine`.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct UpdateAiEngineReqDto {
    /// Engine preset (`splash`, `omlx`, `openai_compatible`, `ollama`, `disabled`).
    pub preset: String,
    /// Loopback/host-gateway base URL (ignored when `preset == "disabled"`).
    #[serde(default)]
    pub base_url: String,
    /// Target model identifier.
    #[serde(default)]
    pub model: String,
    /// Deterministically strip `<think>...</think>` reasoning blocks before JSON parsing.
    #[serde(default = "default_true")]
    pub strip_thinking: bool,
    /// Require strict JSON Schema outputs.
    #[serde(default = "default_true")]
    pub strict_json_schema: bool,
    /// Optional local engine bearer API key (stored in memory as `SecretString`, never echoed).
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub optional_api_key: Option<SecretString>,
    /// Optional request rate limit per minute (`1..=600`).
    #[serde(default)]
    pub rate_limit_rpm: Option<u32>,
    /// Optional request timeout in seconds (`1..=120`).
    #[serde(default)]
    pub timeout_secs: Option<u32>,
    /// Pause optional local AI jobs while on battery power.
    #[serde(default)]
    pub ac_only_guardrail: Option<bool>,
}

const fn default_true() -> bool {
    true
}

const MAX_PROBE_BODY_BYTES: usize = 256 * 1024;

#[derive(Clone)]
struct RuntimeAiEngineConfig {
    preset: LlmEnginePreset,
    base_url: String,
    model: String,
    strip_thinking: bool,
    strict_json_schema: bool,
    rate_limit_rpm: u32,
    timeout_secs: u32,
    has_local_api_key: bool,
    local_api_key: Option<SecretString>,
    ac_only_guardrail: bool,
    last_probe_at: Option<String>,
    last_probe_reachable: Option<bool>,
    last_probe_latency_ms: Option<u32>,
    discovered_models: Vec<String>,
}

/// Shared state backing `/api/v1/system/ai-engine*` OpenAPI endpoints.
#[derive(Clone)]
pub struct AiEngineGatewayState {
    http: HttpClientPool,
    audit: Arc<dyn AuditStore>,
    runtime: Arc<RwLock<RuntimeAiEngineConfig>>,
}

impl AiEngineGatewayState {
    /// Initialize state from [`AppConfig`], defaulting safely to loopback host settings.
    #[must_use]
    pub fn new(config: &AppConfig, http: HttpClientPool, audit: Arc<dyn AuditStore>) -> Self {
        let preset = LlmEnginePreset::from_provider_str(&config.llm_provider)
            .unwrap_or(LlmEnginePreset::Splash);
        let base_url = if config.llm_base_url.trim().is_empty() {
            DEFAULT_HOST_OPENAI_BASE_URL.to_string()
        } else {
            config.llm_base_url.clone()
        };
        let model = if config.llm_model.trim().is_empty() {
            DEFAULT_HOST_MLX_MODEL.to_string()
        } else {
            config.llm_model.clone()
        };
        Self {
            http,
            audit,
            runtime: Arc::new(RwLock::new(RuntimeAiEngineConfig {
                preset,
                base_url,
                model,
                strip_thinking: config.llm_strip_thinking,
                strict_json_schema: config.llm_strict_json_schema,
                rate_limit_rpm: 60,
                timeout_secs: 30,
                has_local_api_key: false,
                local_api_key: None,
                ac_only_guardrail: true,
                last_probe_at: None,
                last_probe_reachable: None,
                last_probe_latency_ms: None,
                discovered_models: Vec::new(),
            })),
        }
    }

    fn effective_container_url(base_url: &str) -> String {
        base_url
            .replace("://127.0.0.1:", "://host.docker.internal:")
            .replace("://localhost:", "://host.docker.internal:")
    }

    fn recommended_model_for_host() -> String {
        let hw = tf_lakehouse::host_probe::probe_local_host();
        if hw.total_ram_gb >= 64 {
            DEFAULT_HOST_MLX_MODEL.to_string()
        } else if hw.total_ram_gb >= 36 {
            "mlx-community/Qwen3.6-35B-A3B-4bit".to_string()
        } else {
            "mlx-community/Qwen3.5-9B-Instruct-4bit".to_string()
        }
    }

    fn to_dto(cfg: &RuntimeAiEngineConfig) -> LocalAiEngineConfigDto {
        LocalAiEngineConfigDto {
            preset: cfg.preset.as_str().to_string(),
            base_url: cfg.base_url.clone(),
            model: cfg.model.clone(),
            strip_thinking: cfg.strip_thinking,
            strict_json_schema: cfg.strict_json_schema,
            pure_rust_fallback_active: true,
            live_order_access: false,
            effective_container_url: Self::effective_container_url(&cfg.base_url),
            recommended_model: Self::recommended_model_for_host(),
            rate_limit_rpm: cfg.rate_limit_rpm,
            timeout_secs: cfg.timeout_secs,
            has_local_api_key: cfg.has_local_api_key,
            ac_only_guardrail: cfg.ac_only_guardrail,
            last_probe_at: cfg.last_probe_at.clone(),
            last_probe_reachable: cfg.last_probe_reachable,
            last_probe_latency_ms: cfg.last_probe_latency_ms,
            discovered_models: cfg.discovered_models.clone(),
            recommended_tiers: vec![
                RecommendedMlxTierDto {
                    ram_tier: "64 GB+ Unified Memory".to_string(),
                    checkpoint_id: DEFAULT_HOST_MLX_MODEL.to_string(),
                    approx_ram: "~28 GB".to_string(),
                    engine_note: format!(
                        "Splash (M3+ with {DEFAULT_SPLASH_DRAFTER_MODEL}) or oMLX"
                    ),
                },
                RecommendedMlxTierDto {
                    ram_tier: "36-63 GB Unified Memory".to_string(),
                    checkpoint_id: "mlx-community/Qwen3.6-35B-A3B-4bit".to_string(),
                    approx_ram: "~20 GB".to_string(),
                    engine_note: "Splash (M3+) or oMLX (alt: Qwen3-Coder-30B-A3B-Instruct-4bit)"
                        .to_string(),
                },
                RecommendedMlxTierDto {
                    ram_tier: "16-35 GB Portable Mac".to_string(),
                    checkpoint_id: "mlx-community/Qwen3.5-9B-Instruct-4bit".to_string(),
                    approx_ram: "~5.5 GB".to_string(),
                    engine_note: "oMLX (zero Docker RAM bloat)".to_string(),
                },
            ],
            guardrailed_jobs: vec![
                GuardrailedAiJobDto {
                    job_name: "Offline Strategy Rule Co-Pilot".to_string(),
                    guardrail: "Typed rule checker + 6-stage anti-overfit scorecard".to_string(),
                    pure_rust_fallback: "Seeded genetic rule evolution runs in pure Rust"
                        .to_string(),
                },
                GuardrailedAiJobDto {
                    job_name: "Daily & Weekly Trade Review".to_string(),
                    guardrail: "Verified Facts Shield rejects any altered rupee or trade ID"
                        .to_string(),
                    pure_rust_fallback: "Deterministic Rust Markdown summary always ships on time"
                        .to_string(),
                },
                GuardrailedAiJobDto {
                    job_name: "Exchange Circular Rule Drafts".to_string(),
                    guardrail: "Draft-only review queue requiring owner sign-off".to_string(),
                    pure_rust_fallback: "Pure-Rust bounded PDF regex extractor stays active"
                        .to_string(),
                },
            ],
        }
    }
}

/// `GET /api/v1/system/ai-engine`
#[utoipa::path(
    get,
    path = "/api/v1/system/ai-engine",
    tag = "system",
    responses(
        (status = 200, description = "Current host-native Local AI Engine configuration", body = LocalAiEngineConfigDto),
    )
)]
pub async fn get_ai_engine_config(State(state): State<AiEngineGatewayState>) -> impl IntoResponse {
    match state.runtime.read() {
        Ok(cfg) => (StatusCode::OK, Json(AiEngineGatewayState::to_dto(&cfg))).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ai-engine config lock poisoned",
                "AI_ENGINE_LOCK_POISONED",
                None,
            )),
        )
            .into_response(),
    }
}

/// `POST /api/v1/system/ai-engine/probe`
#[utoipa::path(
    post,
    path = "/api/v1/system/ai-engine/probe",
    tag = "system",
    request_body = ProbeAiEngineReqDto,
    responses(
        (status = 200, description = "SSRF-safe local /v1/models reachability and latency probe", body = ProbeAiEngineRespDto),
        (status = 400, description = "Rejected non-loopback host or invalid URL", body = ErrorBody),
    )
)]
pub async fn post_probe_ai_engine(
    State(state): State<AiEngineGatewayState>,
    Json(req): Json<ProbeAiEngineReqDto>,
) -> impl IntoResponse {
    let current = match state.runtime.read() {
        Ok(g) => g.clone(),
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "ai-engine config lock poisoned",
                    "AI_ENGINE_LOCK_POISONED",
                    None,
                )),
            )
                .into_response();
        }
    };

    let preset = match req.preset.as_deref() {
        Some(raw) => match LlmEnginePreset::from_provider_str(raw) {
            Some(p) => p,
            None => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(ErrorBody::new(
                        StatusCode::BAD_REQUEST,
                        "unsupported AI engine preset",
                        "INVALID_AI_PRESET",
                        None,
                    )),
                )
                    .into_response();
            }
        },
        None => current.preset,
    };

    if preset == LlmEnginePreset::Disabled {
        return (
            StatusCode::OK,
            Json(ProbeAiEngineRespDto {
                reachable: false,
                probed_url: "disabled".to_string(),
                latency_ms: 0,
                loaded_models: Vec::new(),
                detail: "Local AI is turned off — pure-Rust engine is active.".to_string(),
                pure_rust_fallback_ready: true,
            }),
        )
            .into_response();
    }

    let candidate_url = req.base_url.as_deref().unwrap_or(&current.base_url);
    let target = match validate_local_ai_base_url(candidate_url, preset) {
        Ok(t) => t,
        Err(msg) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ErrorBody::new(
                    StatusCode::BAD_REQUEST,
                    msg,
                    "SSRF_BLOCKED_AI_HOST",
                    None,
                )),
            )
                .into_response();
        }
    };

    // Untainted URL reconstructed exclusively from closed static enum + validated u16 port.
    let probe_url = target.probe_url();
    let started = std::time::Instant::now();
    let resp = state
        .http
        .client()
        .get(&probe_url)
        .timeout(Duration::from_secs(3))
        .send()
        .await;
    let latency_ms = u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX);
    let probed_at = chrono::Utc::now().to_rfc3339();

    match resp {
        Ok(r) if r.status().is_success() => {
            let loaded_models = match r.bytes().await {
                Ok(raw_bytes) if raw_bytes.len() <= MAX_PROBE_BODY_BYTES => {
                    match serde_json::from_slice::<serde_json::Value>(&raw_bytes) {
                        Ok(val) => {
                            if target.prefix == AllowedAiPathPrefix::OllamaApi {
                                val.get("models")
                                    .and_then(serde_json::Value::as_array)
                                    .map(|arr| {
                                        arr.iter()
                                            .filter_map(|m| {
                                                m.get("name")
                                                    .and_then(serde_json::Value::as_str)
                                                    .map(ToString::to_string)
                                            })
                                            .collect()
                                    })
                                    .unwrap_or_default()
                            } else {
                                parse_openai_models_list(&val).unwrap_or_default()
                            }
                        }
                        Err(_) => Vec::new(),
                    }
                }
                _ => Vec::new(),
            };
            if let Ok(mut guard) = state.runtime.write() {
                guard.last_probe_at = Some(probed_at);
                guard.last_probe_reachable = Some(true);
                guard.last_probe_latency_ms = Some(latency_ms);
                guard.discovered_models.clone_from(&loaded_models);
            }
            (
                StatusCode::OK,
                Json(ProbeAiEngineRespDto {
                    reachable: true,
                    probed_url: probe_url,
                    latency_ms,
                    loaded_models,
                    detail: "Connected to host local AI engine.".to_string(),
                    pure_rust_fallback_ready: true,
                }),
            )
                .into_response()
        }
        Ok(r) => {
            if let Ok(mut guard) = state.runtime.write() {
                guard.last_probe_at = Some(probed_at);
                guard.last_probe_reachable = Some(false);
                guard.last_probe_latency_ms = Some(latency_ms);
                guard.discovered_models.clear();
            }
            (
                StatusCode::OK,
                Json(ProbeAiEngineRespDto {
                    reachable: false,
                    probed_url: probe_url,
                    latency_ms,
                    loaded_models: Vec::new(),
                    detail: format!(
                        "Host engine returned HTTP {} — pure-Rust fallback stays active.",
                        r.status()
                    ),
                    pure_rust_fallback_ready: true,
                }),
            )
                .into_response()
        }
        Err(_) => {
            if let Ok(mut guard) = state.runtime.write() {
                guard.last_probe_at = Some(probed_at);
                guard.last_probe_reachable = Some(false);
                guard.last_probe_latency_ms = Some(latency_ms);
                guard.discovered_models.clear();
            }
            (
                StatusCode::OK,
                Json(ProbeAiEngineRespDto {
                    reachable: false,
                    probed_url: probe_url,
                    latency_ms,
                    loaded_models: Vec::new(),
                    detail: "Host engine not running — pure-Rust fallback stays active."
                        .to_string(),
                    pure_rust_fallback_ready: true,
                }),
            )
                .into_response()
        }
    }
}

/// `PUT /api/v1/system/ai-engine`
#[utoipa::path(
    put,
    path = "/api/v1/system/ai-engine",
    tag = "system",
    request_body = UpdateAiEngineReqDto,
    responses(
        (status = 200, description = "Updated local AI engine settings (audited)", body = LocalAiEngineConfigDto),
        (status = 400, description = "Invalid preset or non-loopback endpoint rejected", body = ErrorBody),
    )
)]
pub async fn put_ai_engine_config(
    State(state): State<AiEngineGatewayState>,
    Json(req): Json<UpdateAiEngineReqDto>,
) -> impl IntoResponse {
    let Some(preset) = LlmEnginePreset::from_provider_str(&req.preset) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "preset must be splash, omlx, openai_compatible, ollama, or disabled",
                "INVALID_AI_PRESET",
                None,
            )),
        )
            .into_response();
    };

    let normalized_url = if preset == LlmEnginePreset::Disabled {
        DEFAULT_HOST_OPENAI_BASE_URL.to_string()
    } else {
        let raw_url = if req.base_url.trim().is_empty() {
            DEFAULT_HOST_OPENAI_BASE_URL
        } else {
            req.base_url.as_str()
        };
        match validate_local_ai_base_url(raw_url, preset) {
            Ok(target) => target.canonical_base_url(),
            Err(msg) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(ErrorBody::new(
                        StatusCode::BAD_REQUEST,
                        msg,
                        "SSRF_BLOCKED_AI_HOST",
                        None,
                    )),
                )
                    .into_response();
            }
        }
    };

    let normalized_model = if req.model.trim().is_empty() {
        DEFAULT_HOST_MLX_MODEL.to_string()
    } else {
        req.model.trim().to_string()
    };

    let updated = match state.runtime.write() {
        Ok(mut guard) => {
            guard.preset = preset;
            guard.base_url = normalized_url.clone();
            guard.model = normalized_model.clone();
            guard.strip_thinking = req.strip_thinking;
            guard.strict_json_schema = req.strict_json_schema;
            if let Some(rpm) = req.rate_limit_rpm {
                guard.rate_limit_rpm = rpm.clamp(1, 600);
            }
            if let Some(timeout) = req.timeout_secs {
                guard.timeout_secs = timeout.clamp(1, 120);
            }
            if let Some(ac_only) = req.ac_only_guardrail {
                guard.ac_only_guardrail = ac_only;
            }
            if let Some(ref key) = req.optional_api_key {
                if key.expose().trim().is_empty() {
                    guard.local_api_key = None;
                    guard.has_local_api_key = false;
                } else {
                    guard.local_api_key = Some(key.clone());
                    guard.has_local_api_key = true;
                }
            }
            guard.clone()
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "ai-engine config lock poisoned",
                    "AI_ENGINE_LOCK_POISONED",
                    None,
                )),
            )
                .into_response();
        }
    };

    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "system.ai_engine_updated".to_string(),
            entity_type: "local_ai_engine".to_string(),
            entity_id: preset.as_str().to_string(),
            payload: serde_json::json!({
                "preset": preset.as_str(),
                "base_url": normalized_url,
                "model": normalized_model,
                "strip_thinking": req.strip_thinking,
                "strict_json_schema": req.strict_json_schema,
            }),
        })
        .await;

    (StatusCode::OK, Json(AiEngineGatewayState::to_dto(&updated))).into_response()
}

/// Mount all Local AI Engine OpenAPI routes onto an [`OpenApiRouter`].
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AiEngineGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_ai_engine_config, put_ai_engine_config))
        .routes(routes!(post_probe_ai_engine))
}
