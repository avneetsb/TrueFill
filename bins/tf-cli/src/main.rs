#![forbid(unsafe_code)]
#![allow(clippy::print_stdout, clippy::print_stderr)]
//! `tf-cli` executable entrypoint.

use chrono::Utc;
use clap::Parser;
use tf_cli::{
    ArchiveSubcommand, HostSubcommand, PortableSubcommand, TfCli, TfCommand,
    analytics::execute_analytics_command,
    archive::run_migrate_off_gdrive,
    auth::execute_auth_command_live,
    brokers::execute_brokers_command,
    certs::execute_certs_command,
    chaos_sanitize::execute_chaos_command,
    kill::execute_kill_command,
    monitor::execute_monitor_command_live,
    portable::{run_portable_export, run_portable_import_cli},
    replay::execute_replay_command,
    screener::execute_screener_command,
    tax::run as execute_tax_command,
    vault::execute_vault_command_live,
};
use tf_lakehouse::host_probe::{compute_host_budget, probe_local_host, write_host_auto_env};

fn main() -> anyhow::Result<()> {
    let cli = TfCli::parse();
    match cli.command {
        TfCommand::Host {
            sub: HostSubcommand::Detect { out },
        } => {
            let hw = probe_local_host();
            let budget = compute_host_budget(&hw);
            write_host_auto_env(&out, &budget)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&budget)?);
            } else {
                println!(
                    "Detected {} ({}) -> wrote {} (docker_ram={}GB, backend={:?}, registry_memo={}GiB)",
                    hw.os,
                    hw.arch,
                    out.display(),
                    budget.docker_ram_gb,
                    budget.compute_backend,
                    budget.registry_memo_gib
                );
            }
        }
        TfCommand::Portable { sub } => match sub {
            PortableSubcommand::Export {
                source_dir,
                vault_dir,
                allow_open_pos,
            } => {
                let report = run_portable_export(
                    "local-host",
                    &source_dir,
                    &vault_dir,
                    false,
                    allow_open_pos,
                    true,
                    0,
                    Utc::now(),
                )?;
                println!("{}", serde_json::to_string_pretty(&report)?);
            }
            PortableSubcommand::Import {
                vault_dir,
                target_dir,
            } => {
                let report =
                    run_portable_import_cli("local-host", &vault_dir, &target_dir, Utc::now())?;
                println!("{}", serde_json::to_string_pretty(&report)?);
            }
        },
        TfCommand::Archive {
            sub:
                ArchiveSubcommand::MigrateOffGdrive {
                    source,
                    target,
                    confirm_purge,
                },
        } => {
            let mut active = "gdrive_ultra_crypt".to_string();
            let report = run_migrate_off_gdrive(&source, &target, &mut active, confirm_purge)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        TfCommand::Analytics { sub } => {
            let out = execute_analytics_command(&sub);
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        TfCommand::Screener { sub } => {
            let out = execute_screener_command(&sub);
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        TfCommand::Kill { sub } => {
            let out = execute_kill_command(&sub).map_err(anyhow::Error::msg)?;
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        TfCommand::Replay { sub } => {
            let out = execute_replay_command(&sub).map_err(anyhow::Error::msg)?;
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        TfCommand::Chaos { sub } => {
            let out = execute_chaos_command(&sub).map_err(anyhow::Error::msg)?;
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        TfCommand::Auth { sub } => {
            let cfg = app_config::AppConfig::from_env()
                .map_err(|e| anyhow::anyhow!("failed loading config for tf-cli auth: {e}"))?;
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let out = rt
                .block_on(execute_auth_command_live(&sub, &cfg))
                .map_err(anyhow::Error::msg)?;
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        TfCommand::Vault { sub } => {
            let cfg = app_config::AppConfig::from_env_raw()?;
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let out = rt
                .block_on(execute_vault_command_live(&sub, &cfg))
                .map_err(anyhow::Error::msg)?;
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        TfCommand::Brokers { sub } => {
            let out = execute_brokers_command(&sub).map_err(anyhow::Error::msg)?;
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        TfCommand::Monitor { sub } => {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let out = rt
                .block_on(execute_monitor_command_live(&sub, None))
                .map_err(anyhow::Error::msg)?;
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        TfCommand::Certs { sub } => {
            let out = execute_certs_command(&sub).map_err(anyhow::Error::msg)?;
            println!("{}", serde_json::to_string_pretty(&out)?);
            if out.exit_code != 0 {
                std::process::exit(out.exit_code);
            }
        }
        TfCommand::Tax { sub } => {
            execute_tax_command(sub, cli.json)?;
        }
    }
    Ok(())
}
