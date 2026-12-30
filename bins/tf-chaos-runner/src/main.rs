#![forbid(unsafe_code)]
#![allow(clippy::print_stdout, clippy::print_stderr)]
//! `tf-chaos-runner`: C20 loopback-only chaos exam CLI executing drills `D01..D20`,
//! persisting atomic `scorecard.json`/`scorecard.md`, writing failure bundles under
//! `artifacts/chaos/<run_id>/<drill_id>/` on any failure, and returning exact CI exit codes `0..=5`
//! (`tf-p2-f8-t3`, `ARCH-03`).

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::Parser;
use tf_chaos::drills::{TOTAL_CHAOS_DRILLS, run_all_drills, run_drill};
use tf_chaos::scorecard::{ChaosExitCode, ChaosScorecard, write_failure_bundle};
use uuid::Uuid;

/// TrueFill C20 loopback-only chaos verification runner (`D01..D20`).
#[derive(Parser, Debug)]
#[command(
    name = "tf-chaos-runner",
    version,
    about = "TrueFill C20 Chaos Exam Runner"
)]
struct Cli {
    /// Execute a single drill (`1..=20`) or `"all"`.
    #[arg(long)]
    drill: Option<String>,
    /// Execute all 20 chaos drills (`D01..D20`).
    #[arg(long, default_value_t = false)]
    all_drills: bool,
    /// Master deterministic seed (`default = 20261229`).
    #[arg(long, default_value_t = 20_261_229)]
    seed: u64,
    /// Maximum allowed wall-clock runtime in seconds (`default = 180`).
    #[arg(long, default_value_t = 180)]
    max_runtime_secs: u64,
    /// Output directory for atomic `scorecard.json` & `scorecard.md`.
    #[arg(long)]
    out_dir: Option<PathBuf>,
    /// Keep forensic artifact bundles even for passing drills (`default = false`).
    #[arg(long, default_value_t = false)]
    keep_passing_artifacts: bool,
}

async fn execute_runner(cli: &Cli) -> (ChaosScorecard, ChaosExitCode) {
    let run_id = Uuid::now_v7();
    let started = Instant::now();
    let timeout = Duration::from_secs(cli.max_runtime_secs.max(1));

    let run_fut = async {
        if cli.all_drills || cli.drill.as_deref() == Some("all") || cli.drill.is_none() {
            Ok::<_, String>(run_all_drills(cli.seed).await)
        } else if let Some(ref spec) = cli.drill {
            let num: u8 = spec.parse().map_err(|_| {
                format!("invalid --drill '{spec}'; expected 1..={TOTAL_CHAOS_DRILLS} or 'all'")
            })?;
            let out = run_drill(num, cli.seed).await?;
            Ok(vec![out])
        } else {
            Ok(run_all_drills(cli.seed).await)
        }
    };

    let (mut drills, override_exit) = match tokio::time::timeout(timeout, run_fut).await {
        Ok(Ok(d)) => (d, None),
        Ok(Err(err)) => {
            eprintln!("tf-chaos-runner infra error: {err}");
            (Vec::new(), Some(ChaosExitCode::InfraFail))
        }
        Err(_) => {
            eprintln!(
                "tf-chaos-runner timeout exceeded ({} s)",
                cli.max_runtime_secs
            );
            (Vec::new(), Some(ChaosExitCode::Timeout))
        }
    };

    let artifacts_root = cli
        .out_dir
        .clone()
        .unwrap_or_else(|| PathBuf::from("artifacts"));
    for d in &mut drills {
        if (!d.passed || cli.keep_passing_artifacts)
            && let Ok(bundle_dir) = write_failure_bundle(&artifacts_root, run_id, d)
        {
            d.failure_bundle_dir = Some(bundle_dir.display().to_string());
        }
    }

    let elapsed_ms = started.elapsed().as_millis() as u64;
    let sc = ChaosScorecard::build(
        run_id,
        cli.seed,
        "workspace-head",
        elapsed_ms,
        drills,
        override_exit,
    );
    let code = match sc.ci_exit_code {
        0 => ChaosExitCode::Pass,
        1 => ChaosExitCode::DrillFail,
        2 => ChaosExitCode::DeterminismParityFail,
        3 => ChaosExitCode::InfraFail,
        4 => ChaosExitCode::LoopbackViolation,
        _ => ChaosExitCode::Timeout,
    };
    if let Some(ref dir) = cli.out_dir {
        let _ = sc.write_atomic(dir);
    }
    (sc, code)
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let (sc, code) = execute_runner(&cli).await;
    if let Ok(json) = serde_json::to_string_pretty(&sc) {
        println!("{json}");
    }
    ExitCode::from(code as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn runner_executes_single_and_all_20_drills_and_writes_scorecard() {
        let out_dir = std::env::temp_dir().join(format!("tf-cr-{}", Uuid::now_v7().simple()));
        let cli_single = Cli {
            drill: Some("1".to_string()),
            all_drills: false,
            seed: 1001,
            max_runtime_secs: 15,
            out_dir: None,
            keep_passing_artifacts: false,
        };
        let (sc1, code1) = execute_runner(&cli_single).await;
        assert_eq!(code1, ChaosExitCode::Pass);
        assert_eq!(sc1.drills_passed, 1);
        assert_eq!(sc1.drills_total, 1);

        let cli_all = Cli {
            drill: None,
            all_drills: true,
            seed: 20_261_229,
            max_runtime_secs: 60,
            out_dir: Some(out_dir.clone()),
            keep_passing_artifacts: false,
        };
        let (sc_all, code_all) = execute_runner(&cli_all).await;
        assert_eq!(code_all, ChaosExitCode::Pass);
        assert_eq!(sc_all.drills_passed, 20);
        assert_eq!(sc_all.drills_total, 20);
        assert!(out_dir.join("scorecard.json").exists());
        assert!(out_dir.join("scorecard.md").exists());
        let _ = std::fs::remove_dir_all(&out_dir);
    }
}
