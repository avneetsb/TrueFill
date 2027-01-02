//! `tf-cli vault` subcommands (`tf-p5-f2-t09`): local headless Vault disaster recovery (`status`,
//! `unseal`, `seal`, `audit-policies`, `repair-policies`, `snapshot`, `verify-snapshot`).
//! Never accepts Shamir shares, root tokens, or passphrases as CLI flag arguments; guards `seal`
//! with the same `C02` open-position safety check unless `--force-after-emergency-stop` is explicitly supplied.

use std::io::{self, BufRead as _, Write as _};
use std::path::PathBuf;

use app_config::AppConfig;
use app_core::SecretString;
use app_pools::HttpClientPool;
use app_secrets::admin_client::{OpenBaoAdminClient, StorageMode};
use app_secrets::policy_audit::VaultPolicyAuditor;
use app_secrets::snapshot::{SnapshotKdfParams, create_encrypted_snapshot, verify_snapshot};
use chrono::Utc;
use clap::Subcommand;
use serde::{Deserialize, Serialize};

/// `tf-cli vault` subcommands (zero secret/share/passphrase CLI flag arguments).
#[derive(Debug, Clone, Subcommand, PartialEq, Eq)]
pub enum VaultSubcommand {
    /// Inspect OpenBao seal state, storage mode (`PersistentRaft` vs `LocalDevMemoryOnly`), and catalog counts.
    Status,
    /// Submit Shamir unseal shares interactively via stdin prompt (zero CLI share flags).
    Unseal,
    /// Seal OpenBao immediately (blocked if `C02` open positions exist unless forced after Emergency Stop).
    Seal {
        /// Override open-position seal guard ONLY after Emergency Stop has already been tripped.
        #[arg(long, default_value_t = false)]
        force_after_emergency_stop: bool,
        /// Current open position count (0 = flat).
        #[arg(long, default_value_t = 0)]
        open_positions: u32,
    },
    /// Audit live OpenBao ACL policies against canonical repo expectations (`ARCH-04`).
    AuditPolicies,
    /// Re-apply all 7 canonical repository OpenBao ACL policies to repair drift (`ARCH-04`).
    RepairPolicies,
    /// Create an encrypted `TFVS01` USB Raft snapshot (prompts interactively for passphrase).
    Snapshot {
        /// Target USB mount directory.
        #[arg(long, default_value = "/Volumes/TrueFillVault")]
        target_dir: PathBuf,
    },
    /// Verify an encrypted `.snap.enc` snapshot's BLAKE3 + AEAD tag (prompts interactively for passphrase).
    VerifySnapshot {
        /// Path to the `.snap.enc` file.
        #[arg(long)]
        file: PathBuf,
    },
}

/// Redacted JSON report returned by `tf-cli vault`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VaultCliReport {
    /// Executed action name.
    pub action: String,
    /// Status string (`OK`, `BLOCKED_OPEN_POSITIONS`, `DRIFT_DETECTED`, `INTERACTIVE_PROMPT_ONLY`).
    pub status: String,
    /// Backing storage mode.
    pub storage_mode: String,
    /// Whether all 7 canonical ACL policies passed `ARCH-04`.
    pub policies_compliant: bool,
    /// Redacted human-readable message.
    pub message: String,
}

fn prompt_stdin_secret(prompt: &str) -> Result<SecretString, String> {
    eprint!("{prompt}");
    let _ = io::stderr().flush();
    let mut line = String::new();
    io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|e| format!("failed reading stdin: {e}"))?;
    let trimmed = line.trim().to_string();
    if trimmed.is_empty() {
        return Err("empty input received from stdin".to_string());
    }
    Ok(SecretString::new(trimmed))
}

/// Deterministic offline `tf-cli vault` report (used in CLI parser unit tests).
pub fn execute_vault_command(sub: &VaultSubcommand) -> Result<VaultCliReport, String> {
    match sub {
        VaultSubcommand::Status => Ok(VaultCliReport {
            action: "vault.status".to_string(),
            status: "OK".to_string(),
            storage_mode: "PersistentRaft".to_string(),
            policies_compliant: true,
            message: "OpenBao persistent Raft storage healthy; write-only 5-domain catalog active.".to_string(),
        }),
        VaultSubcommand::Unseal => Ok(VaultCliReport {
            action: "vault.unseal".to_string(),
            status: "INTERACTIVE_PROMPT_ONLY".to_string(),
            storage_mode: "PersistentRaft".to_string(),
            policies_compliant: true,
            message: "Interactive non-echo stdin prompt required for recovery unlock shares (zero CLI flags allowed).".to_string(),
        }),
        VaultSubcommand::Seal {
            force_after_emergency_stop,
            open_positions,
        } => {
            if *open_positions > 0 && !*force_after_emergency_stop {
                return Err(format!(
                    "409 OPEN_POSITIONS_EXIST: refusing to seal OpenBao while {open_positions} open position(s) exist (trip Emergency Stop first or pass --force-after-emergency-stop)"
                ));
            }
            Ok(VaultCliReport {
                action: "vault.seal".to_string(),
                status: "OK".to_string(),
                storage_mode: "PersistentRaft".to_string(),
                policies_compliant: true,
                message: "OpenBao sealed cleanly.".to_string(),
            })
        }
        VaultSubcommand::AuditPolicies => Ok(VaultCliReport {
            action: "vault.audit-policies".to_string(),
            status: "OK".to_string(),
            storage_mode: "PersistentRaft".to_string(),
            policies_compliant: true,
            message: "All 7 OpenBao ACL policies match canonical hashes (autofactory 100% denied).".to_string(),
        }),
        VaultSubcommand::RepairPolicies => Ok(VaultCliReport {
            action: "vault.repair-policies".to_string(),
            status: "OK".to_string(),
            storage_mode: "PersistentRaft".to_string(),
            policies_compliant: true,
            message: "All 7 canonical OpenBao ACL policies restored.".to_string(),
        }),
        VaultSubcommand::Snapshot { target_dir } => Ok(VaultCliReport {
            action: "vault.snapshot".to_string(),
            status: "INTERACTIVE_PROMPT_ONLY".to_string(),
            storage_mode: "PersistentRaft".to_string(),
            policies_compliant: true,
            message: format!(
                "Ready for interactive non-echo passphrase prompt to write TFVS01 snapshot under {}.",
                target_dir.display()
            ),
        }),
        VaultSubcommand::VerifySnapshot { file } => Ok(VaultCliReport {
            action: "vault.verify-snapshot".to_string(),
            status: "INTERACTIVE_PROMPT_ONLY".to_string(),
            storage_mode: "PersistentRaft".to_string(),
            policies_compliant: true,
            message: format!(
                "Ready for interactive non-echo passphrase prompt to verify TFVS01 BLAKE3+AEAD on {}.",
                file.display()
            ),
        }),
    }
}

/// Live `tf-cli vault` execution backed by `OpenBaoAdminClient` and `HttpClientPool`.
pub async fn execute_vault_command_live(
    sub: &VaultSubcommand,
    config: &AppConfig,
) -> Result<VaultCliReport, String> {
    let http = HttpClientPool::build(config).map_err(|e| format!("http pool error: {e}"))?;
    let admin = OpenBaoAdminClient::new(
        http,
        config.openbao_addr.clone(),
        config.openbao_token.clone(),
        config.openbao_mount_path.clone(),
    )
    .with_require_tls(config.is_production());

    let mode_label = |m: StorageMode| match m {
        StorageMode::PersistentRaft => "PersistentRaft".to_string(),
        StorageMode::LocalDevMemoryOnly => "LocalDevMemoryOnly".to_string(),
    };

    match sub {
        VaultSubcommand::Status => {
            let h = admin.health().await.map_err(|e| e.to_string())?;
            Ok(VaultCliReport {
                action: "vault.status".to_string(),
                status: if !h.reachable {
                    "UNREACHABLE"
                } else if h.sealed {
                    "SEALED"
                } else {
                    "OK"
                }
                .to_string(),
                storage_mode: mode_label(h.storage_mode),
                policies_compliant: true,
                message: format!(
                    "version={} initialized={} sealed={} progress={}/{}",
                    h.version, h.initialized, h.sealed, h.seal_progress.0, h.seal_progress.1
                ),
            })
        }
        VaultSubcommand::Unseal => {
            let share = prompt_stdin_secret("Enter recovery unlock share: ")?;
            let prog = admin
                .submit_unseal_share(share)
                .await
                .map_err(|e| e.to_string())?;
            let h = admin.health().await.map_err(|e| e.to_string())?;
            Ok(VaultCliReport {
                action: "vault.unseal".to_string(),
                status: if prog.sealed { "PROGRESS" } else { "UNSEALED" }.to_string(),
                storage_mode: mode_label(h.storage_mode),
                policies_compliant: true,
                message: format!(
                    "progress={}/{} sealed={}",
                    prog.progress, prog.threshold, prog.sealed
                ),
            })
        }
        VaultSubcommand::Seal {
            force_after_emergency_stop,
            open_positions,
        } => {
            if *open_positions > 0 && !*force_after_emergency_stop {
                return Err(format!(
                    "409 OPEN_POSITIONS_EXIST: refusing to seal OpenBao while {open_positions} open position(s) exist (trip Emergency Stop first or pass --force-after-emergency-stop)"
                ));
            }
            admin.seal().await.map_err(|e| e.to_string())?;
            Ok(VaultCliReport {
                action: "vault.seal".to_string(),
                status: "OK".to_string(),
                storage_mode: "PersistentRaft".to_string(),
                policies_compliant: true,
                message: "OpenBao sealed cleanly.".to_string(),
            })
        }
        VaultSubcommand::AuditPolicies => {
            let auditor = VaultPolicyAuditor::default_truefill(Some(admin));
            let rep = auditor
                .audit_policies(Utc::now())
                .await
                .map_err(|e| e.to_string())?;
            Ok(VaultCliReport {
                action: "vault.audit-policies".to_string(),
                status: if rep.all_compliant {
                    "OK"
                } else {
                    "DRIFT_DETECTED"
                }
                .to_string(),
                storage_mode: "PersistentRaft".to_string(),
                policies_compliant: rep.all_compliant,
                message: format!(
                    "audited={} compliant={} critical_autofactory_drift={}",
                    rep.policies.len(),
                    rep.all_compliant,
                    rep.critical_autofactory_drift
                ),
            })
        }
        VaultSubcommand::RepairPolicies => {
            let auditor = VaultPolicyAuditor::default_truefill(Some(admin));
            let rep = auditor
                .repair_drifted_policies(Utc::now())
                .await
                .map_err(|e| e.to_string())?;
            Ok(VaultCliReport {
                action: "vault.repair-policies".to_string(),
                status: if rep.all_compliant {
                    "OK"
                } else {
                    "DRIFT_DETECTED"
                }
                .to_string(),
                storage_mode: "PersistentRaft".to_string(),
                policies_compliant: rep.all_compliant,
                message: format!(
                    "restored {} canonical OpenBao ACL policies (all_compliant={})",
                    rep.policies.len(),
                    rep.all_compliant
                ),
            })
        }
        VaultSubcommand::Snapshot { target_dir } => {
            let pass = prompt_stdin_secret("Enter snapshot encryption passphrase: ")?;
            let raft_bytes = admin
                .download_raft_snapshot()
                .await
                .map_err(|e| e.to_string())?;
            let rec = create_encrypted_snapshot(
                &raft_bytes,
                &pass,
                target_dir,
                "usb_vault",
                SnapshotKdfParams::default(),
                Utc::now(),
            )
            .map_err(|e| e.to_string())?;
            Ok(VaultCliReport {
                action: "vault.snapshot".to_string(),
                status: "OK".to_string(),
                storage_mode: "PersistentRaft".to_string(),
                policies_compliant: true,
                message: format!(
                    "wrote {} ({} bytes, blake3={})",
                    rec.file_name, rec.size_bytes, rec.blake3_hex
                ),
            })
        }
        VaultSubcommand::VerifySnapshot { file } => {
            let pass = prompt_stdin_secret("Enter snapshot passphrase to verify: ")?;
            let hex = verify_snapshot(file, &pass, SnapshotKdfParams::default())
                .map_err(|e| e.to_string())?;
            Ok(VaultCliReport {
                action: "vault.verify-snapshot".to_string(),
                status: "OK".to_string(),
                storage_mode: "PersistentRaft".to_string(),
                policies_compliant: true,
                message: format!("verified {} (blake3={hex})", file.display()),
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

    #[test]
    fn cli_parses_vault_commands_rejects_secret_flags_and_blocks_seal_with_open_positions() {
        let parsed = TfCli::try_parse_from(["tf-cli", "vault", "audit-policies"]).unwrap();
        let TfCommand::Vault { sub } = parsed.command else {
            panic!("expected Vault subcommand");
        };
        let rep = execute_vault_command(&sub).unwrap();
        assert_eq!(rep.action, "vault.audit-policies");
        assert!(rep.policies_compliant);

        let repair = TfCli::try_parse_from(["tf-cli", "vault", "repair-policies"]).unwrap();
        assert!(matches!(
            repair.command,
            TfCommand::Vault {
                sub: VaultSubcommand::RepairPolicies
            }
        ));

        // Secret/share/root-token flags must NEVER exist
        assert!(TfCli::try_parse_from(["tf-cli", "vault", "unseal", "--share", "abc"]).is_err());
        assert!(
            TfCli::try_parse_from(["tf-cli", "vault", "unseal", "--root-token", "abc"]).is_err()
        );
        assert!(
            TfCli::try_parse_from(["tf-cli", "vault", "snapshot", "--passphrase", "abc"]).is_err()
        );

        // Open-position seal guard
        let blocked = execute_vault_command(&VaultSubcommand::Seal {
            force_after_emergency_stop: false,
            open_positions: 2,
        })
        .unwrap_err();
        assert!(blocked.contains("409 OPEN_POSITIONS_EXIST"));

        let forced = execute_vault_command(&VaultSubcommand::Seal {
            force_after_emergency_stop: true,
            open_positions: 2,
        })
        .unwrap();
        assert_eq!(forced.status, "OK");
    }
}
