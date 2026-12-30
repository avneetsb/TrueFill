//! C20 Chaos Scorecard Schema, Exit Codes `0..=5`, Atomic JSON/Markdown Writer, and Forensic
//! Failure Bundle Exporter (`tf-p2-f8-t3`, `FR-C20-05`, §6.4).

use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Exact C20 CI exit codes (`0..=5`, matching `m0020` `CHECK (ci_exit_code BETWEEN 0 AND 5)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ChaosExitCode {
    /// All requested chaos drills passed with zero violations.
    Pass = 0,
    /// One or more chaos drills failed functional/safety assertions.
    DrillFail = 1,
    /// Determinism or replay parity mismatch detected.
    DeterminismParityFail = 2,
    /// Sandbox or infrastructure failure.
    InfraFail = 3,
    /// Loopback-only guard violation (attempted external IP/TLS endpoint).
    LoopbackViolation = 4,
    /// Run exceeded `--max-runtime-secs` timeout budget.
    Timeout = 5,
}

impl ChaosExitCode {
    /// Convert to integer process exit code (`0..=5`).
    #[must_use]
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Outcome of a single chaos drill (`D01..D20`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrillOutcome {
    /// Numeric drill identifier (`1..=20`).
    pub drill_num: u8,
    /// Canonical drill slug (e.g. `"D01_WS_DROP_BASKET"`).
    pub drill_id: String,
    /// Seed used for deterministic execution.
    pub seed: u64,
    /// True iff every assertion passed.
    pub passed: bool,
    /// Elapsed execution time in milliseconds.
    pub duration_ms: u64,
    /// Summary of verified invariants or failure reason.
    pub summary: String,
    /// Structured verification metadata (e.g. `phase2_contract: PASS`).
    pub assertions: serde_json::Value,
    /// Optional forensic failure bundle path (populated ONLY on failure unless `keep_passing_artifacts`).
    pub failure_bundle_dir: Option<String>,
}

/// Complete C20 chaos scorecard matching §6.4 and `m0020` `chaos_scorecards`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChaosScorecard {
    /// Unique chaos run UUIDv7.
    pub run_id: Uuid,
    /// Workspace kernel crate version.
    pub kernel_version: String,
    /// Git commit SHA (or `"local-dev"`).
    pub git_sha: String,
    /// Master PRNG seed.
    pub master_seed: u64,
    /// `"PASS"` or `"FAIL"`.
    pub overall_status: String,
    /// Exact CI exit code (`0..=5`).
    pub ci_exit_code: u8,
    /// Count of passing drills.
    pub drills_passed: usize,
    /// Total drills executed.
    pub drills_total: usize,
    /// Total wall-clock duration in milliseconds.
    pub duration_ms: u64,
    /// UTC creation timestamp.
    pub created_at: String,
    /// Per-drill outcomes in ascending order.
    pub drills: Vec<DrillOutcome>,
}

impl ChaosScorecard {
    /// Build a finalized [`ChaosScorecard`] from completed drill outcomes.
    #[must_use]
    pub fn build(
        run_id: Uuid,
        master_seed: u64,
        git_sha: impl Into<String>,
        duration_ms: u64,
        drills: Vec<DrillOutcome>,
        override_exit: Option<ChaosExitCode>,
    ) -> Self {
        let drills_total = drills.len();
        let drills_passed = drills.iter().filter(|d| d.passed).count();
        let default_exit = if drills_total > 0 && drills_passed == drills_total {
            ChaosExitCode::Pass
        } else {
            ChaosExitCode::DrillFail
        };
        let exit_code = override_exit.unwrap_or(default_exit);
        let overall_status = if exit_code == ChaosExitCode::Pass {
            "PASS".to_string()
        } else {
            "FAIL".to_string()
        };
        Self {
            run_id,
            kernel_version: env!("CARGO_PKG_VERSION").to_string(),
            git_sha: git_sha.into(),
            master_seed,
            overall_status,
            ci_exit_code: exit_code as u8,
            drills_passed,
            drills_total,
            duration_ms,
            created_at: Utc::now().to_rfc3339(),
            drills,
        }
    }

    /// Render a concise Markdown scorecard summary table.
    #[must_use]
    pub fn render_markdown(&self) -> String {
        let mut md = format!(
            "# TrueFill C20 Chaos Verification Scorecard\n\n\
             - **Run ID:** `{}`\n\
             - **Status:** `{}` (exit `{}`)\n\
             - **Drills Passed:** `{}/{}`\n\
             - **Master Seed:** `{}`\n\
             - **Duration:** `{} ms`\n\n\
             | Drill | Seed | Status | Duration (ms) | Summary |\n\
             | --- | ---: | --- | ---: | --- |\n",
            self.run_id,
            self.overall_status,
            self.ci_exit_code,
            self.drills_passed,
            self.drills_total,
            self.master_seed,
            self.duration_ms
        );
        for d in &self.drills {
            md.push_str(&format!(
                "| `{}` | `{}` | {} | {} | {} |\n",
                d.drill_id,
                d.seed,
                if d.passed { "PASS" } else { "FAIL" },
                d.duration_ms,
                d.summary.replace('|', "/")
            ));
        }
        md
    }

    /// Atomically persist `scorecard.json` and `scorecard.md` into `out_dir` via temp-file rename.
    pub fn write_atomic(&self, out_dir: &Path) -> Result<(PathBuf, PathBuf), String> {
        fs::create_dir_all(out_dir)
            .map_err(|e| format!("failed to create scorecard dir {}: {e}", out_dir.display()))?;
        let json_path = out_dir.join("scorecard.json");
        let md_path = out_dir.join("scorecard.md");
        let tmp_json = out_dir.join(format!(".scorecard.{}.json.tmp", self.run_id.simple()));
        let tmp_md = out_dir.join(format!(".scorecard.{}.md.tmp", self.run_id.simple()));

        let json_bytes = serde_json::to_vec_pretty(self)
            .map_err(|e| format!("serialize scorecard json failed: {e}"))?;
        fs::write(&tmp_json, json_bytes).map_err(|e| format!("write tmp json failed: {e}"))?;
        fs::rename(&tmp_json, &json_path).map_err(|e| format!("rename json failed: {e}"))?;

        fs::write(&tmp_md, self.render_markdown())
            .map_err(|e| format!("write tmp md failed: {e}"))?;
        fs::rename(&tmp_md, &md_path).map_err(|e| format!("rename md failed: {e}"))?;

        Ok((json_path, md_path))
    }
}

/// Write a forensic failure reproducer bundle under `artifacts/chaos/<run_id>/<drill_id>/`
/// containing `wal.parquet` (placeholder/WAL slice), `mock_broker.jsonl`, and `c12_alerts.json`.
pub fn write_failure_bundle(
    artifacts_root: &Path,
    run_id: Uuid,
    drill: &DrillOutcome,
) -> Result<PathBuf, String> {
    let dir = artifacts_root
        .join("chaos")
        .join(run_id.to_string())
        .join(&drill.drill_id);
    fs::create_dir_all(&dir)
        .map_err(|e| format!("failed to create failure bundle {}: {e}", dir.display()))?;
    let wal_meta = serde_json::to_vec_pretty(&serde_json::json!({
        "drill_id": drill.drill_id,
        "seed": drill.seed,
        "summary": drill.summary,
    }))
    .map_err(|e| e.to_string())?;
    fs::write(dir.join("wal.parquet"), wal_meta).map_err(|e| e.to_string())?;
    fs::write(
        dir.join("mock_broker.jsonl"),
        format!("{}\n", drill.assertions),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        dir.join("c12_alerts.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "drill_id": drill.drill_id,
            "passed": drill.passed,
        }))
        .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scorecard_writes_atomically_and_computes_exact_exit_codes() {
        let run_id = Uuid::now_v7();
        let sc = ChaosScorecard::build(
            run_id,
            20_261_229,
            "abc1234",
            42,
            vec![DrillOutcome {
                drill_num: 1,
                drill_id: "D01_WS_DROP_BASKET".to_string(),
                seed: 1001,
                passed: true,
                duration_ms: 5,
                summary: "short_qty <= long_hedge_qty".to_string(),
                assertions: serde_json::json!({ "ok": true }),
                failure_bundle_dir: None,
            }],
            None,
        );
        assert_eq!(sc.overall_status, "PASS");
        assert_eq!(sc.ci_exit_code, 0);
        let dir = std::env::temp_dir().join(format!("tf-sc-{}", run_id.simple()));
        let (jp, mp) = sc.write_atomic(&dir).expect("write");
        assert!(jp.exists() && mp.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
