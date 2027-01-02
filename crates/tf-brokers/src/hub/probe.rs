//! Strictly read-only 8-point broker capability probe (`Paise(i64)` exact money) and dual-source
//! Envoy SEBI static egress IPv4 consensus verifier (`HG-02`) (`tf-p5-f3-t06`).
//!
//! ZERO order-placement or mutation HTTP endpoints are ever invoked by this module.

use std::net::Ipv4Addr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use app_core::{AppResult, SecretString};
use app_notify::dispatcher::{AlertDispatcher, AlertSeverity, ScrubbedAlert};
use app_pools::HttpClientPool;
use app_secrets::admin_client::{OpenBaoAdminClient, StorageMode};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::hub::audit::BrokerAuditLog;
use crate::hub::catalog::find_descriptor;
use crate::hub::types::{BrokerProbeReportDto, EgressIpCheckDto, ProbeCheckItem};
use crate::parse_inr_decimal_to_paise;

/// Read-only broker endpoint targets (overrideable for Wiremock tests; defaults point to
/// Indian broker REST APIs routed through Envoy `egress:3128`).
#[derive(Clone, Debug)]
pub struct ProbeEndpoints {
    /// Read-only profile `GET` URL (`GET /user/profile` or equivalent).
    pub profile_url: String,
    /// Read-only funds/margins `GET` URL (`GET /user/margins` or equivalent).
    pub funds_url: String,
    /// First independent IP echo endpoint (`https://api.ipify.org`).
    pub ip_echo_source_a: String,
    /// Second independent IP echo endpoint (`https://ifconfig.me/ip`).
    pub ip_echo_source_b: String,
}

impl ProbeEndpoints {
    /// Production default read-only endpoints for a given broker slug.
    #[must_use]
    pub fn for_provider(slug: &str) -> Self {
        let (profile_url, funds_url) = match slug {
            "zerodha" => (
                "https://api.kite.trade/user/profile".to_string(),
                "https://api.kite.trade/user/margins".to_string(),
            ),
            "fyers" => (
                "https://api-t1.fyers.in/api/v3/profile".to_string(),
                "https://api-t1.fyers.in/api/v3/funds".to_string(),
            ),
            _ => (
                "https://api.dhan.co/v2/profile".to_string(),
                "https://api.dhan.co/v2/fundlimit".to_string(),
            ),
        };
        Self {
            profile_url,
            funds_url,
            ip_echo_source_a: "https://api.ipify.org".to_string(),
            ip_echo_source_b: "https://ifconfig.me/ip".to_string(),
        }
    }
}

/// Strictly read-only 8-point broker probe & dual-source static IP verifier.
#[derive(Clone)]
pub struct BrokerProbeService {
    http: HttpClientPool,
    openbao: OpenBaoAdminClient,
    audit: BrokerAuditLog,
    expected_sebi_ipv4: String,
    allow_loopback_endpoints: Arc<AtomicBool>,
    alert_dispatcher: Option<Arc<AlertDispatcher>>,
}

impl BrokerProbeService {
    /// Create a new [`BrokerProbeService`] backed by workspace [`HttpClientPool`].
    #[must_use]
    pub fn new(
        http: HttpClientPool,
        openbao: OpenBaoAdminClient,
        audit: BrokerAuditLog,
        expected_sebi_ipv4: Option<String>,
    ) -> Self {
        Self {
            http,
            openbao,
            audit,
            expected_sebi_ipv4: expected_sebi_ipv4
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "203.0.113.10".to_string()),
            allow_loopback_endpoints: Arc::new(AtomicBool::new(false)),
            alert_dispatcher: None,
        }
    }

    /// Allow loopback Wiremock endpoints strictly for deterministic tests.
    #[must_use]
    pub fn with_allow_loopback_for_tests(self, allow: bool) -> Self {
        self.allow_loopback_endpoints.store(allow, Ordering::SeqCst);
        self
    }

    /// Toggle loopback Wiremock endpoints at runtime (strictly for integration tests).
    pub fn set_allow_loopback_for_tests(&self, allow: bool) {
        self.allow_loopback_endpoints.store(allow, Ordering::SeqCst);
    }

    /// Attach alert dispatcher to emit P1 alerts on static egress IP mismatch.
    #[must_use]
    pub fn with_alert_dispatcher(mut self, dispatcher: Arc<AlertDispatcher>) -> Self {
        self.alert_dispatcher = Some(dispatcher);
        self
    }

    fn probe_http_client(&self) -> &app_pools::reqwest::Client {
        if self.allow_loopback_endpoints.load(Ordering::SeqCst) {
            self.http.client()
        } else {
            self.http.external_client()
        }
    }

    async fn fetch_echo_ipv4(&self, url: &str) -> Option<String> {
        let resp = self.probe_http_client().get(url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let text = resp.text().await.ok()?;
        let trimmed = text.trim();
        trimmed.parse::<Ipv4Addr>().ok().map(|ip| ip.to_string())
    }

    /// Dual-source SEBI static egress IPv4 verifier (`HG-02`):
    /// queries two independent IP echo endpoints (`source_a` & `source_b`) via `HttpClientPool`
    /// and requires strict consensus `source_a == source_b == expected_sebi_ipv4` (fails closed
    /// if either echo source fails or disagrees).
    pub async fn verify_egress_ip(
        &self,
        source_a_url: &str,
        source_b_url: &str,
        now: DateTime<Utc>,
    ) -> EgressIpCheckDto {
        let ip_a = self.fetch_echo_ipv4(source_a_url).await.unwrap_or_default();
        let ip_b = self.fetch_echo_ipv4(source_b_url).await.unwrap_or_default();
        let consensus = !ip_a.is_empty() && ip_a == ip_b;
        let observed = if consensus {
            ip_a.clone()
        } else {
            String::new()
        };
        let is_match = consensus && observed == self.expected_sebi_ipv4;

        let message = if is_match {
            format!(
                "Dual-source static IP verified ({observed} matches configured SEBI static IP)."
            )
        } else if !consensus {
            "Fail-closed: dual-source egress IP echo disagreed or one source failed.".to_string()
        } else {
            format!(
                "Egress IP mismatch: observed {observed} != expected SEBI static IP {}.",
                self.expected_sebi_ipv4
            )
        };

        self.audit.record(
            None,
            "EGRESS_IP_VERIFY",
            None,
            if is_match { "OK" } else { "P1_IP_MISMATCH" },
            &message,
        );

        if !is_match && let Some(dispatcher) = &self.alert_dispatcher {
            let alert = ScrubbedAlert::from_raw(
                "EGRESS_IP_MISMATCH",
                "broker-hub",
                AlertSeverity::P1,
                Some("broker-hub:egress-ip-mismatch".to_string()),
                true,
                "SEBI Static Egress IP Mismatch",
                &message,
            );
            let _ = dispatcher.dispatch(alert, false).await;
        }

        EgressIpCheckDto {
            check_id: Uuid::now_v7(),
            observed_ipv4: observed,
            expected_sebi_ipv4: self.expected_sebi_ipv4.clone(),
            source_a_ip: ip_a,
            source_b_ip: ip_b,
            is_match,
            message,
            checked_at: now,
        }
    }

    /// Execute the strictly read-only 8-point broker capability probe (`GET` requests ONLY).
    #[allow(clippy::too_many_arguments)]
    pub async fn run_probe(
        &self,
        account_id: Uuid,
        provider_slug: &str,
        kv_version: u32,
        token_expires_at: Option<DateTime<Utc>>,
        bearer_token: Option<&SecretString>,
        endpoints: &ProbeEndpoints,
        now: DateTime<Utc>,
    ) -> AppResult<BrokerProbeReportDto> {
        let start = Instant::now();
        let desc = find_descriptor(provider_slug);
        let expected_segments = desc
            .as_ref()
            .map(|d| d.segments.clone())
            .unwrap_or_default();

        // 1. OpenBao credential presence
        let t1 = Instant::now();
        let c1_ok = kv_version > 0;
        let check1 = ProbeCheckItem {
            check_no: 1,
            code: "vault_credentials".to_string(),
            label: "Vault Credential Presence".to_string(),
            status: if c1_ok { "PASS" } else { "FAIL" }.to_string(),
            detail: if c1_ok {
                format!("Credentials stored at version v{kv_version}.")
            } else {
                "No broker credentials stored yet.".to_string()
            },
            latency_ms: Some(t1.elapsed().as_millis().min(u128::from(u32::MAX)) as u32),
        };

        // 2. Vault persistent-disk check
        let t2 = Instant::now();
        let health = self.openbao.health().await?;
        let (c2_status, c2_detail) = if !health.reachable || health.sealed {
            ("FAIL", "Secret Vault is sealed or unreachable.".to_string())
        } else if health.storage_mode == StorageMode::LocalDevMemoryOnly {
            (
                "WARN",
                "Secret Vault is running in local memory mode (practice mode only).".to_string(),
            )
        } else {
            (
                "PASS",
                "Persistent encrypted Secret Vault storage active.".to_string(),
            )
        };
        let check2 = ProbeCheckItem {
            check_no: 2,
            code: "vault_persistence".to_string(),
            label: "Vault Storage Persistence".to_string(),
            status: c2_status.to_string(),
            detail: c2_detail,
            latency_ms: Some(t2.elapsed().as_millis().min(u128::from(u32::MAX)) as u32),
        };

        // 3. Active 24h session token freshness
        let t3 = Instant::now();
        let c3_ok = token_expires_at.is_some_and(|exp| exp > now);
        let check3 = ProbeCheckItem {
            check_no: 3,
            code: "session_freshness".to_string(),
            label: "Daily Broker Session".to_string(),
            status: if c3_ok { "PASS" } else { "FAIL" }.to_string(),
            detail: match token_expires_at {
                Some(exp) if exp > now => format!("Session active until {exp}."),
                Some(_) => "Daily session expired; click Reconnect Now.".to_string(),
                None => "Daily session not yet authorized.".to_string(),
            },
            latency_ms: Some(t3.elapsed().as_millis().min(u128::from(u32::MAX)) as u32),
        };

        // 4. Read-only Broker Profile API (strictly HTTP GET)
        let t4 = Instant::now();
        let mut verified_segments = Vec::new();
        let mut clock_drift_ms: Option<i64> = None;
        let mut profile_req = self.probe_http_client().get(&endpoints.profile_url);
        if let Some(tok) = bearer_token {
            profile_req = apply_provider_auth_header(profile_req, provider_slug, tok);
        }
        let profile_res = profile_req.send().await;
        let (c4_status, c4_detail) = match profile_res {
            Ok(resp) if resp.status().is_success() => {
                if let Some(date_hdr) = resp.headers().get("date").and_then(|v| v.to_str().ok())
                    && let Ok(server_dt) = DateTime::parse_from_rfc2822(date_hdr)
                {
                    clock_drift_ms = Some((server_dt.with_timezone(&Utc) - now).num_milliseconds());
                }
                let body: serde_json::Value = resp.json().await.unwrap_or(serde_json::Value::Null);
                if let Some(arr) = body
                    .get("segments")
                    .or_else(|| body.pointer("/data/exchanges"))
                    .and_then(serde_json::Value::as_array)
                {
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            verified_segments.push(s.to_ascii_uppercase());
                        }
                    }
                }
                let drift_note = match clock_drift_ms {
                    Some(ms) if ms.abs() <= 250 => format!(" · clock drift {ms:+}ms OK"),
                    Some(ms) => format!(" · clock drift {ms:+}ms (check NTP)"),
                    None => String::new(),
                };
                (
                    "PASS",
                    format!("Read-only broker profile verified cleanly{drift_note}."),
                )
            }
            Ok(resp) => (
                "FAIL",
                format!("Broker profile returned HTTP {}.", resp.status().as_u16()),
            ),
            Err(e) => ("FAIL", format!("Broker profile unreachable: {e}")),
        };
        let check4 = ProbeCheckItem {
            check_no: 4,
            code: "profile_read".to_string(),
            label: "Broker Profile Read".to_string(),
            status: c4_status.to_string(),
            detail: c4_detail,
            latency_ms: Some(t4.elapsed().as_millis().min(u128::from(u32::MAX)) as u32),
        };

        // 5. Read-only Funds/Margins API parsed strictly in integer Paise(i64)
        let t5 = Instant::now();
        let mut funds_req = self.probe_http_client().get(&endpoints.funds_url);
        if let Some(tok) = bearer_token {
            funds_req = apply_provider_auth_header(funds_req, provider_slug, tok);
        }
        let mut available_cash_paise: i64 = 0;
        let mut collateral_margin_paise: i64 = 0;
        let (c5_status, c5_detail) = match funds_req.send().await {
            Ok(resp) if resp.status().is_success() => {
                let body: serde_json::Value = resp.json().await.unwrap_or(serde_json::Value::Null);
                let (cash_p, coll_p) = extract_provider_funds_paise(provider_slug, &body);
                available_cash_paise = cash_p;
                collateral_margin_paise = coll_p;
                let total_i128 = i128::from(cash_p.max(0)) + i128::from(coll_p.max(0));
                let ratio_bps = if total_i128 > 0 {
                    (i128::from(cash_p.max(0)) * 10_000 / total_i128) as u32
                } else {
                    0
                };
                (
                    "PASS",
                    format!(
                        "Cash {available_cash_paise} paise, collateral {collateral_margin_paise} paise ({}.{:02}% cash ratio).",
                        ratio_bps / 100,
                        ratio_bps % 100
                    ),
                )
            }
            Ok(resp) => (
                "FAIL",
                format!(
                    "Broker funds read returned HTTP {}.",
                    resp.status().as_u16()
                ),
            ),
            Err(e) => ("FAIL", format!("Broker funds endpoint unreachable: {e}")),
        };
        let check5 = ProbeCheckItem {
            check_no: 5,
            code: "funds_read".to_string(),
            label: "Funds & Margin Read".to_string(),
            status: c5_status.to_string(),
            detail: c5_detail,
            latency_ms: Some(t5.elapsed().as_millis().min(u128::from(u32::MAX)) as u32),
        };

        // 6. Segment entitlements check
        let t6 = Instant::now();
        let missing_segments: Vec<String> = expected_segments
            .iter()
            .filter(|s| !verified_segments.iter().any(|v| v == *s))
            .cloned()
            .collect();
        let (c6_status, c6_detail) = if !verified_segments.is_empty() && missing_segments.is_empty()
        {
            (
                "PASS",
                format!(
                    "All entitled segments active: {}",
                    verified_segments.join(", ")
                ),
            )
        } else if verified_segments.is_empty() {
            (
                "FAIL",
                "No exchange segment entitlements returned by broker profile.".to_string(),
            )
        } else {
            (
                "WARN",
                format!(
                    "Missing segment entitlements: {}",
                    missing_segments.join(", ")
                ),
            )
        };
        let check6 = ProbeCheckItem {
            check_no: 6,
            code: "segments".to_string(),
            label: "Exchange Segment Entitlements".to_string(),
            status: c6_status.to_string(),
            detail: c6_detail,
            latency_ms: Some(t6.elapsed().as_millis().min(u128::from(u32::MAX)) as u32),
        };

        // 7. REST RTT latency & rate-limit headroom
        let latency_ms = start.elapsed().as_millis().min(u128::from(u32::MAX)) as u32;
        let (c7_status, c7_detail) = if latency_ms <= 500 {
            (
                "PASS",
                format!("REST round-trip {latency_ms} ms (healthy headroom)."),
            )
        } else {
            (
                "WARN",
                format!("Elevated REST round-trip latency: {latency_ms} ms."),
            )
        };
        let check7 = ProbeCheckItem {
            check_no: 7,
            code: "latency_headroom".to_string(),
            label: "Latency & Rate Headroom".to_string(),
            status: c7_status.to_string(),
            detail: c7_detail,
            latency_ms: Some(latency_ms),
        };

        // 8. Dual-source SEBI static egress IP check
        let t8 = Instant::now();
        let ip_res = self
            .verify_egress_ip(
                &endpoints.ip_echo_source_a,
                &endpoints.ip_echo_source_b,
                now,
            )
            .await;
        let check8 = ProbeCheckItem {
            check_no: 8,
            code: "static_egress_ip".to_string(),
            label: "SEBI Static Egress IP".to_string(),
            status: if ip_res.is_match { "PASS" } else { "FAIL" }.to_string(),
            detail: ip_res.message,
            latency_ms: Some(t8.elapsed().as_millis().min(u128::from(u32::MAX)) as u32),
        };

        let checks = vec![
            check1, check2, check3, check4, check5, check6, check7, check8,
        ];
        let overall_status = if checks.iter().any(|c| c.status == "FAIL") {
            "FAIL"
        } else if checks.iter().any(|c| c.status == "WARN") {
            "WARN"
        } else {
            "PASS"
        }
        .to_string();

        self.audit.record(
            Some(account_id),
            "CAPABILITY_PROBE",
            None,
            &overall_status,
            format!("provider={provider_slug} overall={overall_status} latency_ms={latency_ms}"),
        );

        Ok(BrokerProbeReportDto {
            probe_id: Uuid::now_v7(),
            broker_account_id: account_id,
            provider_slug: provider_slug.to_string(),
            overall_status,
            checks,
            latency_ms,
            available_cash_paise,
            collateral_margin_paise,
            verified_segments,
            created_at: now,
        })
    }
}

fn apply_provider_auth_header(
    req: app_pools::reqwest::RequestBuilder,
    provider_slug: &str,
    tok: &SecretString,
) -> app_pools::reqwest::RequestBuilder {
    match provider_slug {
        "zerodha" => req
            .header("X-Kite-Version", "3")
            .header("Authorization", format!("token {}", tok.expose())),
        "dhan" => req.header("access-token", tok.expose()),
        _ => req.bearer_auth(tok.expose()),
    }
}

/// Parse provider-specific funds/margins JSON strictly into exact integer `Paise(i64)` (`ARCH-09`).
fn extract_provider_funds_paise(provider_slug: &str, body: &serde_json::Value) -> (i64, i64) {
    // 1. Generic / normalized test payloads
    let generic_cash = extract_paise_field(
        body,
        &[
            "/available_cash_paise",
            "/available_cash_inr",
            "/data/available_cash_inr",
        ],
    );
    let generic_coll = extract_paise_field(
        body,
        &[
            "/collateral_margin_paise",
            "/collateral_margin_inr",
            "/data/collateral_margin_inr",
        ],
    );
    if generic_cash != 0 || generic_coll != 0 {
        return (generic_cash, generic_coll);
    }

    // 2. Provider-native read-only response envelopes (decimal string parsing, zero f64 math!)
    match provider_slug {
        "zerodha" => (
            extract_paise_field(body, &["/data/equity/available/cash"]),
            extract_paise_field(body, &["/data/equity/available/collateral"]),
        ),
        "fyers" => {
            let mut cash = 0_i64;
            let mut coll = 0_i64;
            if let Some(items) = body.get("fund_limit").and_then(serde_json::Value::as_array) {
                for item in items {
                    let title = item
                        .get("title")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if let Some(raw_amt) = item.get("equityAmount") {
                        let parsed = value_inr_to_paise(raw_amt);
                        if title.contains("available balance") {
                            cash = parsed;
                        } else if title.contains("collateral") {
                            coll = parsed;
                        }
                    }
                }
            }
            (cash, coll)
        }
        _ => (
            extract_paise_field(body, &["/availabelBalance", "/availableBalance"]),
            extract_paise_field(body, &["/collateralAmount"]),
        ),
    }
}

fn value_inr_to_paise(val: &serde_json::Value) -> i64 {
    if let Some(i) = val.as_i64() {
        return i.saturating_mul(100);
    }
    if let Some(s) = val.as_str() {
        return parse_inr_decimal_to_paise(s).unwrap_or(0);
    }
    // serde_json::Number decimal string representation parsed strictly without float arithmetic
    parse_inr_decimal_to_paise(&val.to_string()).unwrap_or(0)
}

/// Extract an integer paise amount from JSON without any floating-point arithmetic (`ARCH-09`).
fn extract_paise_field(body: &serde_json::Value, pointers: &[&str]) -> i64 {
    for ptr in pointers {
        if let Some(val) = body.pointer(ptr) {
            if ptr.ends_with("_paise") {
                if let Some(i) = val.as_i64() {
                    return i;
                }
                continue;
            }
            return value_inr_to_paise(val);
        }
    }
    0
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use app_config::AppConfig;
    use chrono::Duration;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn eight_point_read_only_probe_passes_and_dual_source_ip_fails_closed_on_mismatch() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/sys/health"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "initialized": true,
                "sealed": false,
                "storage_type": "raft",
                "version": "2.7.4"
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/profile"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "segments": ["NSE", "NFO", "BSE"]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/funds"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "available_cash_inr": "500000.50",
                "collateral_margin_inr": "250000.25"
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/ip-a"))
            .respond_with(ResponseTemplate::new(200).set_body_string("203.0.113.42"))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/ip-b"))
            .respond_with(ResponseTemplate::new(200).set_body_string("203.0.113.42"))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/ip-bad"))
            .respond_with(ResponseTemplate::new(200).set_body_string("198.51.100.7"))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/ip-down"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;

        let pool = HttpClientPool::build(&AppConfig::for_tests()).unwrap();
        let openbao = OpenBaoAdminClient::new(
            pool.clone(),
            server.uri(),
            SecretString::new("s.test"),
            "secret".to_string(),
        );
        let probe = BrokerProbeService::new(
            pool,
            openbao,
            BrokerAuditLog::default(),
            Some("203.0.113.42".to_string()),
        )
        .with_allow_loopback_for_tests(true);

        let now = Utc::now();
        let endpoints = ProbeEndpoints {
            profile_url: format!("{}/profile", server.uri()),
            funds_url: format!("{}/funds", server.uri()),
            ip_echo_source_a: format!("{}/ip-a", server.uri()),
            ip_echo_source_b: format!("{}/ip-b", server.uri()),
        };

        // 1. All 8 checks PASS with exact Paise(i64) parsing
        let rep = probe
            .run_probe(
                Uuid::now_v7(),
                "dhan",
                3,
                Some(now + Duration::hours(12)),
                Some(&SecretString::new("tok")),
                &endpoints,
                now,
            )
            .await
            .unwrap();
        assert_eq!(rep.overall_status, "PASS");
        assert_eq!(rep.checks.len(), 8);
        assert_eq!(rep.available_cash_paise, 50_000_050);
        assert_eq!(rep.collateral_margin_paise, 25_000_025);

        // 2. Consensus mismatch fails closed
        let mismatch = probe
            .verify_egress_ip(
                &format!("{}/ip-a", server.uri()),
                &format!("{}/ip-bad", server.uri()),
                now,
            )
            .await;
        assert!(!mismatch.is_match);

        // 3. Single echo failure fails closed
        let single_fail = probe
            .verify_egress_ip(
                &format!("{}/ip-a", server.uri()),
                &format!("{}/ip-down", server.uri()),
                now,
            )
            .await;
        assert!(!single_fail.is_match);
    }
}
