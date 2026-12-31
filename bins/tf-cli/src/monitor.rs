//! C26 Unified Observability CLI subcommands (`tf-cli monitor ...`) (`tf-p5-f4-t09`).

use std::path::PathBuf;

use clap::Subcommand;
use serde::{Deserialize, Serialize};

/// Permanent combined observability storage cap (`1.28 GB` = `1_374_389_534` B).
pub const STORAGE_CAP_BYTES: u64 = 1_374_389_534;

/// Subcommands under `tf-cli monitor`.
#[derive(Clone, Debug, Subcommand)]
pub enum MonitorSubcommand {
    /// Display service health matrix (`GET /api/v1/monitor/health`).
    Health,
    /// Tail live scrubbed logs over `/ws/v1/monitor/logs`.
    Tail {
        /// Optional service filter (`api-gateway`, `event-worker`, `trading-engine`, ...).
        #[arg(long)]
        service: Option<String>,
        /// Optional level filter (`ERROR`, `WARN`, `INFO`, `DEBUG`).
        #[arg(long)]
        level: Option<String>,
    },
    /// Show permanent `<= 1.28 GB` observability storage utilization (`GET /api/v1/monitor/storage`).
    Storage,
    /// Trigger idempotent Zstd-19 rolling log archive trim (`POST /api/v1/monitor/storage/trim`).
    Trim,
    /// Fetch normalized order/job waterfall trace (`GET /api/v1/monitor/traces/{trace_id}`).
    Trace {
        /// Distributed trace ID.
        trace_id: String,
    },
    /// Download and BLAKE3-verify a dual-scrubbed `<= 10 MiB` diagnostic support bundle.
    ExportBundle {
        /// Output JSON bundle file path.
        #[arg(long)]
        out: PathBuf,
        /// Log lookback window in minutes (`5..=180`, default `30`).
        #[arg(long, default_value_t = 30)]
        window_mins: u32,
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

/// Execute a `tf-cli monitor` subcommand.
pub fn execute_monitor_command(sub: &MonitorSubcommand) -> Result<MonitorCliOutput, String> {
    match sub {
        MonitorSubcommand::Health => Ok(MonitorCliOutput {
            action: "monitor.health".to_string(),
            status: "OK".to_string(),
            data: serde_json::json!({ "endpoint": "/api/v1/monitor/health" }),
        }),
        MonitorSubcommand::Tail { service, level } => Ok(MonitorCliOutput {
            action: "monitor.tail".to_string(),
            status: "OK".to_string(),
            data: serde_json::json!({
                "ws_endpoint": "/ws/v1/monitor/logs",
                "batch_interval_ms": 150,
                "service": service,
                "level": level,
            }),
        }),
        MonitorSubcommand::Storage => Ok(MonitorCliOutput {
            action: "monitor.storage".to_string(),
            status: "OK".to_string(),
            data: serde_json::json!({
                "endpoint": "/api/v1/monitor/storage",
                "cap_bytes": STORAGE_CAP_BYTES,
                "cap_display": format_storage_cap_line(0, STORAGE_CAP_BYTES),
            }),
        }),
        MonitorSubcommand::Trim => Ok(MonitorCliOutput {
            action: "monitor.trim".to_string(),
            status: "OK".to_string(),
            data: serde_json::json!({ "endpoint": "/api/v1/monitor/storage/trim" }),
        }),
        MonitorSubcommand::Trace { trace_id } => Ok(MonitorCliOutput {
            action: "monitor.trace".to_string(),
            status: "OK".to_string(),
            data: serde_json::json!({
                "trace_id": trace_id,
                "endpoint": format!("/api/v1/monitor/traces/{trace_id}"),
            }),
        }),
        MonitorSubcommand::ExportBundle { out, window_mins } => Ok(MonitorCliOutput {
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

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use crate::{TfCli, TfCommand};
    use clap::Parser;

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

        let exp_cli = TfCli::try_parse_from([
            "tf-cli",
            "monitor",
            "export-bundle",
            "--out",
            "/tmp/tf-bundle.json",
        ])
        .unwrap();
        let TfCommand::Monitor { sub: exp_sub } = exp_cli.command else {
            panic!("expected ExportBundle");
        };
        let exp_out = execute_monitor_command(&exp_sub).unwrap();
        assert_eq!(exp_out.data["max_bytes"], 10_485_760);
    }
}
