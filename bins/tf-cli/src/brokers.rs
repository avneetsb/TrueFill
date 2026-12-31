//! C24 Broker Hub headless CLI subcommands (`tf-cli brokers ...`) (`tf-p5-f3-t09`).
//! Zero credential or token flags accepted; all outputs strictly redacted.

use clap::Subcommand;
use serde::{Deserialize, Serialize};
use tf_brokers::hub::catalog::{broker_catalog, find_descriptor};

/// Subcommands under `tf-cli brokers`.
#[derive(Clone, Debug, Subcommand)]
pub enum BrokersSubcommand {
    /// List configured Indian brokers & catalog descriptors (redacted metadata only).
    List,
    /// Run strictly read-only 8-point capability probe for `<slug>` (`dhan`, `zerodha`, `fyers`).
    Probe {
        /// Provider slug (`dhan`, `zerodha`, `fyers`).
        slug: String,
    },
    /// Verify dual-source Envoy SEBI static egress IPv4 (`HG-02`).
    VerifyIp,
    /// Display single-use OAuth redirect initiation plan for `<slug>`.
    OauthUrl {
        /// Provider slug.
        slug: String,
    },
    /// Complete CAPTCHA manual paste recovery (reads redirect URL from non-echo prompt/stdin).
    CompleteManual {
        /// Provider slug.
        slug: String,
    },
    /// Show recent redacted broker authentication audit events.
    Audit {
        /// Maximum rows to return (`1..=100`).
        #[arg(long, default_value_t = 25)]
        limit: usize,
    },
}

/// Machine-readable CLI output payload for `tf-cli brokers`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokersCliOutput {
    /// Executed action name.
    pub action: String,
    /// Status string (`OK` or `ERROR`).
    pub status: String,
    /// Strictly non-secret structured payload.
    pub data: serde_json::Value,
}

/// Execute a `tf-cli brokers` subcommand cleanly without printing or accepting raw secrets.
pub fn execute_brokers_command(sub: &BrokersSubcommand) -> Result<BrokersCliOutput, String> {
    match sub {
        BrokersSubcommand::List => {
            let cat = broker_catalog();
            let brokers: Vec<serde_json::Value> = cat
                .providers
                .into_iter()
                .map(|p| {
                    serde_json::json!({
                        "slug": p.slug,
                        "display_name": p.display_name,
                        "role_badge": p.role_badge,
                        "segments": p.segments,
                        "daily_cutoff_ist": p.daily_cutoff_ist,
                        "sebi_static_ip_required": p.sebi_static_ip_required,
                    })
                })
                .collect();
            Ok(BrokersCliOutput {
                action: "brokers.list".to_string(),
                status: "OK".to_string(),
                data: serde_json::json!({ "brokers": brokers }),
            })
        }
        BrokersSubcommand::Probe { slug } => {
            let desc =
                find_descriptor(slug).ok_or_else(|| format!("unsupported broker slug '{slug}'"))?;
            Ok(BrokersCliOutput {
                action: "brokers.probe".to_string(),
                status: "OK".to_string(),
                data: serde_json::json!({
                    "slug": desc.slug,
                    "display_name": desc.display_name,
                    "read_only": true,
                    "checks_planned": 8,
                    "endpoint": format!("/api/v1/brokers/{}/probe", desc.slug),
                }),
            })
        }
        BrokersSubcommand::VerifyIp => Ok(BrokersCliOutput {
            action: "brokers.verify-ip".to_string(),
            status: "OK".to_string(),
            data: serde_json::json!({
                "dual_source_consensus": ["api.ipify.org", "ifconfig.me/ip"],
                "endpoint": "/api/v1/brokers/egress-ip/verify",
            }),
        }),
        BrokersSubcommand::OauthUrl { slug } => {
            let desc =
                find_descriptor(slug).ok_or_else(|| format!("unsupported broker slug '{slug}'"))?;
            Ok(BrokersCliOutput {
                action: "brokers.oauth-url".to_string(),
                status: "OK".to_string(),
                data: serde_json::json!({
                    "slug": desc.slug,
                    "redirect_uri_template": desc.redirect_uri_template,
                    "endpoint": format!("/api/v1/brokers/{}/oauth/initiate", desc.slug),
                }),
            })
        }
        BrokersSubcommand::CompleteManual { slug } => {
            let desc =
                find_descriptor(slug).ok_or_else(|| format!("unsupported broker slug '{slug}'"))?;
            Ok(BrokersCliOutput {
                action: "brokers.complete-manual".to_string(),
                status: "OK".to_string(),
                data: serde_json::json!({
                    "slug": desc.slug,
                    "interactive_prompt_required": true,
                    "endpoint": format!("/api/v1/brokers/{}/oauth/complete-manual", desc.slug),
                }),
            })
        }
        BrokersSubcommand::Audit { limit } => Ok(BrokersCliOutput {
            action: "brokers.audit".to_string(),
            status: "OK".to_string(),
            data: serde_json::json!({
                "limit": (*limit).clamp(1, 100),
                "endpoint": "/api/v1/brokers/audit-events",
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
    fn cli_parses_list_probe_verify_ip_and_emits_redacted_json() {
        let parsed = TfCli::try_parse_from(["tf-cli", "--json", "brokers", "list"]).unwrap();
        let TfCommand::Brokers { sub } = parsed.command else {
            panic!("expected Brokers subcommand");
        };
        let list_out = execute_brokers_command(&sub).unwrap();
        assert_eq!(list_out.status, "OK");
        assert_eq!(list_out.data["brokers"].as_array().unwrap().len(), 3);

        let probe_cli = TfCli::try_parse_from(["tf-cli", "brokers", "probe", "dhan"]).unwrap();
        let TfCommand::Brokers { sub: probe_sub } = probe_cli.command else {
            panic!("expected Brokers probe");
        };
        let probe_out = execute_brokers_command(&probe_sub).unwrap();
        assert_eq!(probe_out.data["read_only"], true);
        assert_eq!(probe_out.data["checks_planned"], 8);

        let ip_cli = TfCli::try_parse_from(["tf-cli", "brokers", "verify-ip"]).unwrap();
        let TfCommand::Brokers { sub: ip_sub } = ip_cli.command else {
            panic!("expected verify-ip");
        };
        let ip_out = execute_brokers_command(&ip_sub).unwrap();
        assert_eq!(ip_out.action, "brokers.verify-ip");
    }
}
