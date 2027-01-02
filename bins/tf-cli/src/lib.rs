#![forbid(unsafe_code)]
#![allow(clippy::print_stdout, clippy::print_stderr)]
//! TrueFill solo-operator CLI (`tf-cli`) covering:
//! - `tf-cli host detect --out infra/.env.host-auto` (`Makefile` `host-detect`)
//! - `tf-cli portable {export,import}` (`tf-p1-f11-t5`)
//! - `tf-cli archive migrate-off-gdrive` (`tf-p1-f11-t6`)
//! - `tf-cli analytics {status,coverage,gaps,readiness,scan,backfill}` (`tf-p1-f12-t7`)
//! - `tf-cli screener {status,list,explain,run,pin,unpin}` (`tf-p1-f10-t6`).

/// data analytics & 4-stage readiness CLI subcommands (`tf-p1-f12-t7`).
pub mod analytics;
/// Offsite storage remote migration & offboarding drill CLI (`tf-p1-f11-t6`).
pub mod archive;
/// zero-trust operator auth emergency CLI subcommands (`tf-p5-f1-t11`).
pub mod auth;
/// Broker Integration Hub CLI subcommands (`tf-p5-f3-t09`).
pub mod brokers;
/// Incident WAL sanitizer CLI (`tf-p2-f12-t11`, zero `tf-chaos` dep per `ARCH-03`).
pub mod chaos_sanitize;
/// Live Promotion Certificate verification CLI (`tf-cli certs verify`).
pub mod certs;
/// triple-path emergency kill latch CLI (`trip`, `status`, `rearm`, `tf-p2-f5-t7`).
pub mod kill;
/// Unified Observability & diagnostics CLI subcommands (`tf-p5-f4-t09`).
pub mod monitor;
/// Deterministic 6-step resumable portable host export/import (`tf-p1-f11-t5`).
pub mod portable;
/// Kernel deterministic WAL replay & binary-search bisect (`tf-p2-f4-t7`).
pub mod replay;
/// dynamic universe screener CLI subcommands (`tf-p1-f10-t6`).
pub mod screener;
/// Indian ITR Tax CA pack export & offline SHA-256/Ed25519 verification CLI.
pub mod tax;
/// OpenBao Secret Vault lifecycle CLI subcommands (`tf-p5-f2-t09`).
pub mod vault;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// Top-level `tf-cli` argument parser.
#[derive(Clone, Debug, Parser)]
#[command(name = "tf-cli", version, about = "TrueFill Solo-Operator CLI")]
pub struct TfCli {
    /// Emit machine-readable JSON output.
    #[arg(long, global = true)]
    pub json: bool,

    /// Subcommand to execute.
    #[command(subcommand)]
    pub command: TfCommand,
}

/// Top-level `tf-cli` subcommand tree.
#[derive(Clone, Debug, Subcommand)]
pub enum TfCommand {
    /// Single-host hardware probe & `.env.host-auto` generation (`make host-detect`).
    Host {
        /// Host subcommand.
        #[command(subcommand)]
        sub: HostSubcommand,
    },
    /// Encrypted USB-C / cloud portable state export & import (`tf-p1-f11-t5`).
    Portable {
        /// Portable subcommand.
        #[command(subcommand)]
        sub: PortableSubcommand,
    },
    /// Offsite archive management & zero-loss cloud offboarding (`tf-p1-f11-t6`).
    Archive {
        /// Archive subcommand.
        #[command(subcommand)]
        sub: ArchiveSubcommand,
    },
    /// Data readiness data coverage, gap & 4-stage readiness commands (`tf-p1-f12-t7`).
    Analytics {
        /// Analytics subcommand.
        #[command(subcommand)]
        sub: analytics::AnalyticsSubcommand,
    },
    /// dynamic universe screener commands (`tf-p1-f10-t6`).
    Screener {
        /// Screener subcommand.
        #[command(subcommand)]
        sub: screener::ScreenerSubcommand,
    },
    /// triple-path emergency kill latch commands (`tf-p2-f5-t7`).
    Kill {
        /// Kill subcommand.
        #[command(subcommand)]
        sub: kill::KillSubcommand,
    },
    /// Kernel deterministic WAL replay, counterfactual & bisect (`tf-p2-f4-t7`).
    Replay {
        /// Replay subcommand.
        #[command(subcommand)]
        sub: replay::ReplaySubcommand,
    },
    /// Chaos harness incident-to-regression WAL sanitization (`tf-p2-f12-t11`).
    Chaos {
        /// Chaos subcommand.
        #[command(subcommand)]
        sub: chaos_sanitize::ChaosSubcommand,
    },
    /// operator auth emergency recovery subcommands (`tf-p5-f1-t11`).
    Auth {
        /// Auth subcommand.
        #[command(subcommand)]
        sub: auth::AuthSubcommand,
    },
    /// OpenBao secret vault disaster recovery subcommands (`tf-p5-f2-t09`).
    Vault {
        /// Vault subcommand.
        #[command(subcommand)]
        sub: vault::VaultSubcommand,
    },
    /// Broker Integration Hub headless CLI subcommands (`tf-p5-f3-t09`).
    Brokers {
        /// Brokers subcommand.
        #[command(subcommand)]
        sub: brokers::BrokersSubcommand,
    },
    /// Unified Observability diagnostics CLI subcommands (`tf-p5-f4-t09`).
    Monitor {
        /// Monitor subcommand.
        #[command(subcommand)]
        sub: monitor::MonitorSubcommand,
    },
    /// Live Promotion Certificate verification commands (`tf-cli certs verify`).
    Certs {
        /// Certs subcommand.
        #[command(subcommand)]
        sub: certs::CertsSubcommand,
    },
    /// Indian ITR Tax CA ZIP pack export & offline verification (`tf-cli tax`).
    Tax {
        /// Tax subcommand.
        #[command(subcommand)]
        sub: tax::TaxSubcommand,
    },
}

/// Subcommands under `tf-cli host`.
#[derive(Clone, Debug, Subcommand)]
pub enum HostSubcommand {
    /// Detect RAM, free disk, CPU cores, and Metal availability and emit `.env.host-auto`.
    Detect {
        /// Output env file path (default `infra/.env.host-auto`).
        #[arg(long, default_value = "infra/.env.host-auto")]
        out: PathBuf,
    },
}

/// Subcommands under `tf-cli portable`.
#[derive(Clone, Debug, Subcommand)]
pub enum PortableSubcommand {
    /// Export encrypted, BLAKE3-verified bundle to USB-C vault or optional cloud remote.
    Export {
        /// Local data root directory.
        #[arg(long)]
        source_dir: PathBuf,
        /// Destination encrypted vault bundle directory.
        #[arg(long)]
        vault_dir: PathBuf,
        /// Allow export even when live positions are open.
        #[arg(long)]
        allow_open_pos: bool,
    },
    /// Import BLAKE3-verified bundle onto a new host and bump `host_session_locks.lock_epoch += 1`.
    Import {
        /// Source encrypted vault bundle directory.
        #[arg(long)]
        vault_dir: PathBuf,
        /// Destination local data root directory.
        #[arg(long)]
        target_dir: PathBuf,
    },
}

/// Subcommands under `tf-cli archive`.
#[derive(Clone, Debug, Subcommand)]
pub enum ArchiveSubcommand {
    /// Migrate all encrypted archives off Google Drive Ultra to Tier-0 `usb_vault_crypt` with
    /// 100% BLAKE3 verification.
    MigrateOffGdrive {
        /// Source Google Drive Ultra crypt mount/path.
        #[arg(long)]
        source: PathBuf,
        /// Target USB-C vault path (default `/Volumes/TrueFillVault`).
        #[arg(long, default_value = "/Volumes/TrueFillVault")]
        target: PathBuf,
        /// Delete source cloud objects only after 100% BLAKE3 parity passes.
        #[arg(long)]
        confirm_purge: bool,
    },
}
