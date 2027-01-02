//! Unified Observability CLI subcommands (`tf-cli monitor ...`) (`tf-p5-f4-t09`).
//!
//! Connects directly to the configured gateway URL (`--gateway-url` / `TF_GATEWAY_URL`).
//! Authentication tokens/cookies are NEVER accepted as CLI flags (preventing shell-history
//! leakage per `CP_02`); supply `TF_API_KEY` or `TF_SESSION_COOKIE` via environment variables.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use app_config::AppConfig;
use app_pools::HttpClientPool;
use app_pools::reqwest::{Url, header};
use clap::Subcommand;
use futures::StreamExt as _;
use serde::{Deserialize, Serialize};
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;

/// Permanent combined observability storage cap (`1.28 GB` = `1_374_389_534` B).
pub const STORAGE_CAP_BYTES: u64 = 1_374_389_534;
/// Default local gateway URL.
pub const DEFAULT_GATEWAY_URL: &str = "http://127.0.0.1:8080";

/// Subcommands under `tf-cli monitor`.
#[derive(Clone, Debug, Subcommand)]
pub enum MonitorSubcommand {
    /// Display service health matrix (`GET /api/v1/monitor/health`).
    Health {
        /// Gateway base URL (defaults to `TF_GATEWAY_URL` or `http://127.0.0.1:8080`).
        #[arg(long)]
        gateway_url: Option<String>,
    },
    /// Tail live scrubbed logs over `/ws/v1/monitor/logs`.
    Tail {
        /// Optional service filter (`api-gateway`, `event-worker`, `trading-engine`, ...).
        #[arg(long)]
        service: Option<String>,
        /// Optional level filter (`ERROR`, `WARN`, `INFO`, `DEBUG`).
        #[arg(long)]
        level: Option<String>,
        /// Fetch one HTTP snapshot frame and exit cleanly.
        #[arg(long, default_value_t = false)]
        once: bool,
        /// Optional maximum WebSocket frames to read before exiting.
        #[arg(long)]
        max_frames: Option<usize>,
        /// Gateway base URL.
        #[arg(long)]
        gateway_url: Option<String>,
    },
    /// Show permanent `<= 1.28 GB` observability storage utilization (`GET /api/v1/monitor/storage`).
    Storage {
        /// Gateway base URL.
        #[arg(long)]
        gateway_url: Option<String>,
    },
    /// Trigger idempotent Zstd-19 rolling log archive trim (`POST /api/v1/monitor/storage/trim`).
    Trim {
        /// Gateway base URL.
        #[arg(long)]
        gateway_url: Option<String>,
    },
    /// Fetch normalized order/job waterfall trace (`GET /api/v1/monitor/traces/{trace_id}`).
    Trace {
        /// Distributed trace ID.
        trace_id: String,
        /// Gateway base URL.
        #[arg(long)]
        gateway_url: Option<String>,
    },
    /// Download and BLAKE3-verify a dual-scrubbed `<= 10 MiB` diagnostic support bundle.
    ExportBundle {
        /// Output JSON bundle file path.
        #[arg(long)]
        out: PathBuf,
        /// Log lookback window in minutes (`5..=180`, default `30`).
        #[arg(long, default_value_t = 30)]
        window_mins: u32,
        /// Gateway base URL.
        #[arg(long)]
        gateway_url: Option<String>,
    },
}

/// Machine-readable output for `tf-cli monitor`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorCliOutput {
    /// Action identifier.
    pub action: String,
    /// Status string.
    pub status: String,
    /// Structured JSON payload.
    pub data: serde_json::Value,
}

/// Format a human-readable storage utilization line against the permanent `1.28 GB` cap.
#[must_use]
pub fn format_storage_cap_line(used_bytes: u64, cap_bytes: u64) -> String {
    let used_mb = used_bytes as f64 / 1_048_576.0;
    let cap_mb = cap_bytes.max(1) as f64 / 1_048_576.0;
    let pct = (used_bytes as f64 / cap_bytes.max(1) as f64) * 100.0;
    format!("{used_mb:.1} MiB / {cap_mb:.1} MiB ({pct:.1}%)")
}

/// Verify downloaded support bundle bytes match the server's `X-Bundle-Blake3` header digest.
pub fn verify_bundle_blake3(bundle_bytes: &[u8], expected_hex: &str) -> Result<String, String> {
    let actual = blake3::hash(bundle_bytes).to_hex().to_string();
    if actual.eq_ignore_ascii_case(expected_hex.trim()) {
        Ok(actual)
    } else {
        Err(format!(
            "BLAKE3 mismatch: expected {}, got {actual}",
            expected_hex.trim()
        ))
    }
}

/// Validate a trace ID before appending it to a URL path.
pub fn validate_cli_trace_id(raw: &str) -> Result<&str, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 64
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("trace_id must be 1..=64 ASCII [A-Za-z0-9_-] characters".to_string());
    }
    Ok(trimmed)
}

fn resolve_gateway_url(explicit: Option<&str>) -> String {
    explicit
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| {
            std::env::var("TF_GATEWAY_URL")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
        .unwrap_or_else(|| DEFAULT_GATEWAY_URL.to_string())
        .trim_end_matches('/')
        .to_string()
}

fn env_auth_headers() -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Ok(key) = std::env::var("TF_API_KEY")
        && !key.trim().is_empty()
    {
        out.push((
            "authorization".to_string(),
            format!("Bearer {}", key.trim()),
        ));
    }
    if let Ok(cookie) = std::env::var("TF_SESSION_COOKIE")
        && !cookie.trim().is_empty()
    {
        out.push(("cookie".to_string(), cookie.trim().to_string()));
    }
    out
}

fn write_atomic_private(path: &PathBuf, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| format!("create output dir failed: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    {
        let mut opts = OpenOptions::new();
        opts.create(true).truncate(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            opts.mode(0o600);
        }
        let mut f = opts
            .open(&tmp)
            .map_err(|e| format!("open temp bundle file failed: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write temp bundle file failed: {e}"))?;
        f.sync_all()
            .map_err(|e| format!("sync temp bundle file failed: {e}"))?;
    }
    fs::rename(&tmp, path).map_err(|e| format!("rename bundle file failed: {e}"))?;
    Ok(())
}

/// Offline command descriptor (kept for unit tests & dry-run tooling).
pub fn execute_monitor_command(sub: &MonitorSubcommand) -> Result<MonitorCliOutput, String> {
    match sub {
        MonitorSubcommand::Health { .. } => Ok(MonitorCliOutput {
            action: "monitor.health".to_string(),
            status: "OK".to_string(),
            data: serde_json::json!({ "endpoint": "/api/v1/monitor/health" }),
        }),
        MonitorSubcommand::Tail { service, level, .. } => Ok(MonitorCliOutput {
            action: "monitor.tail".to_string(),
            status: "OK".to_string(),
            data: serde_json::json!({
                "ws_endpoint": "/ws/v1/monitor/logs",
                "batch_interval_ms": 150,
                "service": service,
                "level": level,
            }),
        }),
        MonitorSubcommand::Storage { .. } => Ok(MonitorCliOutput {
            action: "monitor.storage".to_string(),
            status: "OK".to_string(),
            data: serde_json::json!({
                "endpoint": "/api/v1/monitor/storage",
                "cap_bytes": STORAGE_CAP_BYTES,
                "cap_display": format_storage_cap_line(0, STORAGE_CAP_BYTES),
            }),
        }),
        MonitorSubcommand::Trim { .. } => Ok(MonitorCliOutput {
            action: "monitor.trim".to_string(),
            status: "OK".to_string(),
            data: serde_json::json!({ "endpoint": "/api/v1/monitor/storage/trim" }),
        }),
        MonitorSubcommand::Trace { trace_id, .. } => {
            let clean = validate_cli_trace_id(trace_id)?;
            Ok(MonitorCliOutput {
                action: "monitor.trace".to_string(),
                status: "OK".to_string(),
                data: serde_json::json!({
                    "trace_id": clean,
                    "endpoint": format!("/api/v1/monitor/traces/{clean}"),
                }),
            })
        }
        MonitorSubcommand::ExportBundle {
            out, window_mins, ..
        } => Ok(MonitorCliOutput {
            action: "monitor.export-bundle".to_string(),
            status: "OK".to_string(),
            data: serde_json::json!({
                "endpoint": "/api/v1/monitor/export-bundle",
                "out": out.display().to_string(),
                "window_mins": (*window_mins).clamp(5, 180),
                "max_bytes": 10_485_760,
            }),
        }),
    }
}

/// Live HTTP/WebSocket execution for `tf-cli monitor`.
pub async fn execute_monitor_command_live(
    sub: &MonitorSubcommand,
    base_url_override: Option<&str>,
) -> Result<MonitorCliOutput, String> {
    let pool = HttpClientPool::build(&AppConfig::for_tests())
        .map_err(|e| format!("failed to build HTTP client pool: {e}"))?;
    let client = pool.client();
    let auth_hdrs = env_auth_headers();

    let apply_auth = |mut req: app_pools::reqwest::RequestBuilder| {
        for (k, v) in &auth_hdrs {
            req = req.header(k.as_str(), v.as_str());
        }
        req
    };

    match sub {
        MonitorSubcommand::Health { gateway_url } => {
            let base = resolve_gateway_url(base_url_override.or(gateway_url.as_deref()));
            let resp = apply_auth(client.get(format!("{base}/api/v1/monitor/health")))
                .timeout(Duration::from_secs(5))
                .send()
                .await
                .map_err(|e| format!("monitor health request failed: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("monitor health returned HTTP {}", resp.status()));
            }
            let data: serde_json::Value = resp
                .json()
                .await
                .map_err(|e| format!("invalid health JSON: {e}"))?;
            Ok(MonitorCliOutput {
                action: "monitor.health".to_string(),
                status: "OK".to_string(),
                data,
            })
        }
        MonitorSubcommand::Storage { gateway_url } => {
            let base = resolve_gateway_url(base_url_override.or(gateway_url.as_deref()));
            let resp = apply_auth(client.get(format!("{base}/api/v1/monitor/storage")))
                .timeout(Duration::from_secs(5))
                .send()
                .await
                .map_err(|e| format!("monitor storage request failed: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("monitor storage returned HTTP {}", resp.status()));
            }
            let mut data: serde_json::Value = resp
                .json()
                .await
                .map_err(|e| format!("invalid storage JSON: {e}"))?;
            let total = data
                .get("total_bytes")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let cap = data
                .get("cap_bytes")
                .and_then(|v| v.as_u64())
                .unwrap_or(STORAGE_CAP_BYTES);
            if let Some(obj) = data.as_object_mut() {
                obj.insert(
                    "cap_display".to_string(),
                    serde_json::Value::String(format_storage_cap_line(total, cap)),
                );
            }
            Ok(MonitorCliOutput {
                action: "monitor.storage".to_string(),
                status: "OK".to_string(),
                data,
            })
        }
        MonitorSubcommand::Trim { gateway_url } => {
            let base = resolve_gateway_url(base_url_override.or(gateway_url.as_deref()));
            let resp = apply_auth(client.post(format!("{base}/api/v1/monitor/storage/trim")))
                .timeout(Duration::from_secs(15))
                .send()
                .await
                .map_err(|e| format!("monitor trim request failed: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("monitor trim returned HTTP {}", resp.status()));
            }
            let data: serde_json::Value = resp
                .json()
                .await
                .map_err(|e| format!("invalid trim JSON: {e}"))?;
            Ok(MonitorCliOutput {
                action: "monitor.trim".to_string(),
                status: "OK".to_string(),
                data,
            })
        }
        MonitorSubcommand::Trace {
            trace_id,
            gateway_url,
        } => {
            let clean = validate_cli_trace_id(trace_id)?;
            let base = resolve_gateway_url(base_url_override.or(gateway_url.as_deref()));
            let resp = apply_auth(client.get(format!("{base}/api/v1/monitor/traces/{clean}")))
                .timeout(Duration::from_secs(5))
                .send()
                .await
                .map_err(|e| format!("monitor trace request failed: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("monitor trace returned HTTP {}", resp.status()));
            }
            let data: serde_json::Value = resp
                .json()
                .await
                .map_err(|e| format!("invalid trace JSON: {e}"))?;
            Ok(MonitorCliOutput {
                action: "monitor.trace".to_string(),
                status: "OK".to_string(),
                data,
            })
        }
        MonitorSubcommand::ExportBundle {
            out,
            window_mins,
            gateway_url,
        } => {
            let base = resolve_gateway_url(base_url_override.or(gateway_url.as_deref()));
            let clamped = (*window_mins).clamp(5, 180);
            let resp = apply_auth(
                client
                    .post(format!("{base}/api/v1/monitor/export-bundle"))
                    .json(&serde_json::json!({ "window_mins": clamped })),
            )
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .map_err(|e| format!("export-bundle request failed: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("export-bundle returned HTTP {}", resp.status()));
            }
            let expected_b3 = resp
                .headers()
                .get("x-bundle-blake3")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| "server response missing X-Bundle-Blake3 header".to_string())?
                .to_string();
            let bytes = resp
                .bytes()
                .await
                .map_err(|e| format!("read bundle body failed: {e}"))?;
            if bytes.len() > 10 * 1024 * 1024 {
                return Err("bundle exceeded 10 MiB safety ceiling".to_string());
            }
            let verified_b3 = verify_bundle_blake3(&bytes, &expected_b3)?;
            write_atomic_private(out, &bytes)?;
            Ok(MonitorCliOutput {
                action: "monitor.export-bundle".to_string(),
                status: "OK".to_string(),
                data: serde_json::json!({
                    "out": out.display().to_string(),
                    "bytes": bytes.len(),
                    "blake3": verified_b3,
                    "window_mins": clamped,
                }),
            })
        }
        MonitorSubcommand::Tail {
            service,
            level,
            once,
            max_frames,
            gateway_url,
        } => {
            let base = resolve_gateway_url(base_url_override.or(gateway_url.as_deref()));
            let mut params = Vec::new();
            if let Some(s) = service.as_deref() {
                params.push(("service", s));
            }
            if let Some(l) = level.as_deref() {
                params.push(("level", l));
            }
            let http_url = Url::parse_with_params(&format!("{base}/ws/v1/monitor/logs"), &params)
                .map_err(|e| format!("invalid tail URL: {e}"))?;

            if *once {
                let resp = apply_auth(client.get(http_url))
                    .timeout(Duration::from_secs(5))
                    .send()
                    .await
                    .map_err(|e| format!("monitor tail snapshot failed: {e}"))?;
                if !resp.status().is_success() {
                    return Err(format!("monitor tail returned HTTP {}", resp.status()));
                }
                let data: serde_json::Value = resp
                    .json()
                    .await
                    .map_err(|e| format!("invalid tail JSON: {e}"))?;
                return Ok(MonitorCliOutput {
                    action: "monitor.tail".to_string(),
                    status: "OK".to_string(),
                    data,
                });
            }

            let ws_scheme = if http_url.scheme() == "https" {
                "wss"
            } else {
                "ws"
            };
            let mut ws_url = http_url;
            let _ = ws_url.set_scheme(ws_scheme);
            let mut req = ws_url
                .as_str()
                .into_client_request()
                .map_err(|e| format!("build WS request failed: {e}"))?;
            for (k, v) in &auth_hdrs {
                if let (Ok(name), Ok(val)) = (
                    header::HeaderName::from_bytes(k.as_bytes()),
                    header::HeaderValue::from_str(v),
                ) {
                    req.headers_mut().insert(name, val);
                }
            }
            let (mut ws_stream, _) = tokio_tungstenite::connect_async(req)
                .await
                .map_err(|e| format!("WebSocket tail connect failed: {e}"))?;
            let frame_limit = max_frames.unwrap_or(usize::MAX);
            let mut frames = Vec::new();
            while frames.len() < frame_limit {
                match ws_stream.next().await {
                    Some(Ok(WsMessage::Text(txt))) => {
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&txt) {
                            frames.push(val);
                        }
                    }
                    Some(Ok(WsMessage::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
            Ok(MonitorCliOutput {
                action: "monitor.tail".to_string(),
                status: "OK".to_string(),
                data: serde_json::json!({
                    "frames_received": frames.len(),
                    "frames": frames,
                }),
            })
        }
    }
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use crate::{TfCli, TfCommand};
    use clap::Parser;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn cli_parses_monitor_subcommands_formats_storage_and_verifies_blake3() {
        let cli = TfCli::try_parse_from([
            "tf-cli",
            "--json",
            "monitor",
            "tail",
            "--service",
            "api-gateway",
            "--level",
            "WARN",
        ])
        .unwrap();
        let TfCommand::Monitor { sub } = cli.command else {
            panic!("expected Monitor subcommand");
        };
        let out = execute_monitor_command(&sub).unwrap();
        assert_eq!(out.action, "monitor.tail");
        assert_eq!(out.data["service"], "api-gateway");

        let cap_line = format_storage_cap_line(687_194_767, STORAGE_CAP_BYTES);
        assert!(cap_line.contains("50.0%"));

        let sample = br#"{"schema_version":"truefill.support_bundle.v1"}"#;
        let expected = blake3::hash(sample).to_hex().to_string();
        assert_eq!(verify_bundle_blake3(sample, &expected).unwrap(), expected);
        assert!(verify_bundle_blake3(sample, "0000badhash").is_err());
        assert!(validate_cli_trace_id("../../etc/passwd").is_err());
    }

    #[tokio::test]
    async fn cli_monitor_live_http_roundtrip_and_blake3_verification() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v1/monitor/health"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "status": "healthy",
                "healthy_count": 8
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/monitor/storage"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "total_bytes": 687_194_767,
                "cap_bytes": STORAGE_CAP_BYTES,
                "within_cap": true
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/v1/monitor/storage/trim"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "trimmed": true,
                "files_pruned": 2
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/v1/monitor/traces/trace-123"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "trace_id": "trace-123",
                "spans": []
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/ws/v1/monitor/logs"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "batch_interval_ms": 150,
                "lines": []
            })))
            .mount(&server)
            .await;

        let bundle_bytes = br#"{"schema_version":"truefill.support_bundle.v1","logs":[]}"#;
        let bundle_b3 = blake3::hash(bundle_bytes).to_hex().to_string();
        Mock::given(method("POST"))
            .and(path("/api/v1/monitor/export-bundle"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("x-bundle-blake3", bundle_b3.as_str())
                    .set_body_bytes(bundle_bytes.to_vec()),
            )
            .mount(&server)
            .await;

        let base = server.uri();
        let h = execute_monitor_command_live(
            &MonitorSubcommand::Health { gateway_url: None },
            Some(&base),
        )
        .await
        .unwrap();
        assert_eq!(h.data["status"], "healthy");

        let s = execute_monitor_command_live(
            &MonitorSubcommand::Storage { gateway_url: None },
            Some(&base),
        )
        .await
        .unwrap();
        assert!(s.data["cap_display"].as_str().unwrap().contains("50.0%"));

        let tr = execute_monitor_command_live(
            &MonitorSubcommand::Trim { gateway_url: None },
            Some(&base),
        )
        .await
        .unwrap();
        assert_eq!(tr.data["files_pruned"], 2);

        let wf = execute_monitor_command_live(
            &MonitorSubcommand::Trace {
                trace_id: "trace-123".to_string(),
                gateway_url: None,
            },
            Some(&base),
        )
        .await
        .unwrap();
        assert_eq!(wf.data["trace_id"], "trace-123");

        let snap = execute_monitor_command_live(
            &MonitorSubcommand::Tail {
                service: None,
                level: Some("WARN".to_string()),
                once: true,
                max_frames: None,
                gateway_url: None,
            },
            Some(&base),
        )
        .await
        .unwrap();
        assert_eq!(snap.data["batch_interval_ms"], 150);

        let out_file =
            std::env::temp_dir().join(format!("tf_cli_bundle_{}.json", uuid::Uuid::now_v7()));
        let exp = execute_monitor_command_live(
            &MonitorSubcommand::ExportBundle {
                out: out_file.clone(),
                window_mins: 30,
                gateway_url: None,
            },
            Some(&base),
        )
        .await
        .unwrap();
        assert_eq!(exp.data["blake3"], bundle_b3);
        assert_eq!(fs::read(&out_file).unwrap(), bundle_bytes);
        let _ = fs::remove_file(&out_file);
    }
}
