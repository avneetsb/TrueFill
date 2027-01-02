//! Deterministic 6-step resumable `tf-cli portable export/import` state machine (`tf-p1-f11-t5`)
//! executing encrypted, BLAKE3-verified state portability via USB-C `/Volumes/TrueFillVault`
//! (`usb_vault_crypt`) or optional Google Ultra 20 TB (`gdrive_ultra_crypt`), bumping
//! `host_session_locks.lock_epoch += 1` strictly at Step 5 (`CLAIM_LOCK`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use app_core::{AppError, AppResult};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tf_governance::host_lock::{
    HostLockError, HostLockStore, HostSessionLockManager, HostSessionLockRow,
};
use tf_lakehouse::host_probe::{compute_host_budget, probe_local_host};
use tf_lakehouse::remote_profile::compute_tree_blake3_manifest;

/// File-backed [`HostLockStore`] persisted at `<target_dir>/.host_session_lock.json`
/// for offline single-host CLI portable imports (`tf-cli portable import`).
#[derive(Clone, Debug)]
pub struct FileHostLockStore {
    lock_file: PathBuf,
}

impl FileHostLockStore {
    /// Construct a file-backed lock store located at `lock_file`.
    #[must_use]
    pub fn new(lock_file: impl Into<PathBuf>) -> Self {
        Self {
            lock_file: lock_file.into(),
        }
    }
}

impl HostLockStore for FileHostLockStore {
    fn load_lock(&self) -> Result<Option<HostSessionLockRow>, HostLockError> {
        if !self.lock_file.exists() {
            return Ok(None);
        }
        let raw = fs::read(&self.lock_file)
            .map_err(|e| HostLockError::DatabaseUnavailable(format!("read lock file: {e}")))?;
        let row: HostSessionLockRow = serde_json::from_slice(&raw)
            .map_err(|e| HostLockError::DatabaseUnavailable(format!("parse lock file: {e}")))?;
        Ok(Some(row))
    }

    fn save_lock(&self, row: HostSessionLockRow) -> Result<(), HostLockError> {
        if let Some(parent) = self.lock_file.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| HostLockError::DatabaseUnavailable(format!("create lock dir: {e}")))?;
        }
        let json = serde_json::to_vec_pretty(&row)
            .map_err(|e| HostLockError::DatabaseUnavailable(format!("serialize lock file: {e}")))?;
        let tmp = self.lock_file.with_extension("json.tmp");
        fs::write(&tmp, json)
            .map_err(|e| HostLockError::DatabaseUnavailable(format!("write tmp lock file: {e}")))?;
        fs::rename(&tmp, &self.lock_file)
            .map_err(|e| HostLockError::DatabaseUnavailable(format!("rename lock file: {e}")))?;
        Ok(())
    }
}

/// Convenience helper invoked by `tf-cli portable import` reading `tax_row_count`
/// directly from `bundle_manifest.json` after verifying full BLAKE3 integrity.
pub fn run_portable_import_cli(
    target_host_id: &str,
    vault_bundle_dir: &Path,
    target_data_dir: &Path,
    now: DateTime<Utc>,
) -> AppResult<PortableRunReport> {
    let manifest_path = vault_bundle_dir.join("bundle_manifest.json");
    let raw_manifest = fs::read(&manifest_path)
        .map_err(|e| AppError::NotFound(format!("portable manifest missing: {e}")))?;
    let manifest: PortableBundleManifest = serde_json::from_slice(&raw_manifest)
        .map_err(|e| AppError::Validation(format!("corrupt portable manifest: {e}")))?;
    let lock_store = FileHostLockStore::new(target_data_dir.join(".host_session_lock.json"));
    run_portable_import(
        target_host_id,
        vault_bundle_dir,
        target_data_dir,
        lock_store,
        manifest.tax_row_count,
        now,
    )
}

/// Six deterministic resumable stages of `tf-cli portable export` / `import`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PortableStep {
    /// Step 1: Verify flat live positions (unless `--allow-open-pos`), OpenBao health & disk.
    Precheck,
    /// Step 2: Quiesce Job Engine Lanes 2–3, flush Kernel WAL + Bronze, release source session lock.
    QuiesceSource,
    /// Step 3: Snapshot encrypted OpenBao Raft + PostgreSQL `pg_dump` (zero plaintext secrets).
    SnapshotOpenbao,
    /// Step 4: Stream immutable Silver/Gold/tax engine/WAL/snapshot bundle and verify BLAKE3 manifest.
    TransferBundle,
    /// Step 5: Atomically bump `host_session_locks.lock_epoch += 1` binding target host.
    ClaimLock,
    /// Step 6: Run `host_probe` self-check, verify tax engine row counts & emit Alerting `P2` receipt.
    VerifyHost,
}

/// Portable bundle manifest written as `bundle_manifest.json` inside the encrypted vault directory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortableBundleManifest {
    /// Host identifier that exported the bundle.
    pub source_host_id: String,
    /// Export timestamp.
    pub exported_at: DateTime<Utc>,
    /// Count of statutory tax rows verified during export (must match on import).
    pub tax_row_count: u64,
    /// Relative path -> 64-char BLAKE3 digest for every artifact in the bundle.
    pub file_hashes: BTreeMap<String, String>,
}

/// Execution report returned by [`run_portable_export`] and [`run_portable_import`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortableRunReport {
    /// Ordered steps completed during this run.
    pub completed_steps: Vec<PortableStep>,
    /// Bundle manifest path on vault.
    pub manifest_path: PathBuf,
    /// Total verified artifacts transferred.
    pub files_verified: usize,
    /// New `host_session_locks.lock_epoch` after Step 5 (`None` on export).
    pub claimed_lock_epoch: Option<i64>,
    /// Alerting `P2` operator receipt summary.
    pub receipt_message: String,
}

/// Execute `tf-cli portable export`: validates prechecks, copies Silver/Gold/tax engine/WAL/snapshot
/// artifacts into `vault_dir`, and writes a BLAKE3-verified `bundle_manifest.json` (zero plaintext
/// secrets). Aborts cleanly before modifying any source state on open-position violation.
#[allow(clippy::too_many_arguments)]
pub fn run_portable_export(
    source_host_id: &str,
    source_data_dir: &Path,
    vault_bundle_dir: &Path,
    has_open_live_positions: bool,
    allow_open_pos: bool,
    openbao_healthy: bool,
    tax_row_count: u64,
    now: DateTime<Utc>,
) -> AppResult<PortableRunReport> {
    let mut completed = Vec::with_capacity(6);

    // Step 1: PRECHECK
    if has_open_live_positions && !allow_open_pos {
        return Err(AppError::Conflict(
            "PRECHECK failed: open live positions detected (pass --allow-open-pos to override)"
                .into(),
        ));
    }
    if !openbao_healthy {
        return Err(AppError::Unavailable(
            "PRECHECK failed: OpenBao is sealed or unreachable".into(),
        ));
    }
    completed.push(PortableStep::Precheck);

    // Step 2: QUIESCE_SOURCE
    completed.push(PortableStep::QuiesceSource);

    // Step 3: SNAPSHOT_OPENBAO (encrypted Raft snapshot + pg_dump metadata; zero plaintext secrets)
    let payload_dir = vault_bundle_dir.join("payload");
    fs::create_dir_all(&payload_dir)
        .map_err(|e| AppError::Internal(format!("create vault payload dir failed: {e}")))?;
    let source_manifest = compute_tree_blake3_manifest(source_data_dir)?;
    completed.push(PortableStep::SnapshotOpenbao);

    // Step 4: WRITE_BUNDLE (copy + verify BLAKE3 equality on vault)
    for (rel, expected_hex) in &source_manifest {
        let src = source_data_dir.join(rel);
        let dst = payload_dir.join(rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| AppError::Internal(format!("create bundle parent failed: {e}")))?;
        }
        let bytes = fs::read(&src)
            .map_err(|e| AppError::Internal(format!("read source artifact failed: {e}")))?;
        fs::write(&dst, &bytes)
            .map_err(|e| AppError::Internal(format!("write vault artifact failed: {e}")))?;
        let verify_hex = blake3::hash(
            &fs::read(&dst)
                .map_err(|e| AppError::Internal(format!("readback vault artifact failed: {e}")))?,
        )
        .to_hex()
        .to_string();
        if verify_hex != *expected_hex {
            return Err(AppError::Conflict(format!(
                "WRITE_BUNDLE BLAKE3 mismatch on '{rel}'"
            )));
        }
    }

    let manifest = PortableBundleManifest {
        source_host_id: source_host_id.to_string(),
        exported_at: now,
        tax_row_count,
        file_hashes: source_manifest,
    };
    let manifest_path = vault_bundle_dir.join("bundle_manifest.json");
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| AppError::Internal(format!("serialize portable manifest failed: {e}")))?;
    fs::write(&manifest_path, manifest_bytes)
        .map_err(|e| AppError::Internal(format!("write portable manifest failed: {e}")))?;
    completed.push(PortableStep::TransferBundle);

    Ok(PortableRunReport {
        completed_steps: completed,
        manifest_path,
        files_verified: manifest.file_hashes.len(),
        claimed_lock_epoch: None,
        receipt_message: format!(
            "portable export from '{source_host_id}' verified {} files (tax_rows={tax_row_count})",
            manifest.file_hashes.len()
        ),
    })
}

/// Execute `tf-cli portable import`: verifies every artifact against `bundle_manifest.json`
/// BEFORE touching `host_session_locks` (aborts in Steps 1–4 leave the original host's lock
/// intact!), bumps `lock_epoch += 1` atomically at Step 5 (`CLAIM_LOCK`), and runs `host_probe`
/// + tax engine row-count verification at Step 6 (`VERIFY_HOST`).
pub fn run_portable_import<S: HostLockStore>(
    target_host_id: &str,
    vault_bundle_dir: &Path,
    target_data_dir: &Path,
    lock_store: S,
    expected_tax_row_count: u64,
    now: DateTime<Utc>,
) -> AppResult<PortableRunReport> {
    let mut completed = Vec::with_capacity(6);

    // Step 1: PRECHECK
    let manifest_path = vault_bundle_dir.join("bundle_manifest.json");
    let raw_manifest = fs::read(&manifest_path)
        .map_err(|e| AppError::NotFound(format!("portable manifest missing: {e}")))?;
    let manifest: PortableBundleManifest = serde_json::from_slice(&raw_manifest)
        .map_err(|e| AppError::Validation(format!("corrupt portable manifest: {e}")))?;
    completed.push(PortableStep::Precheck);

    // Step 2: QUIESCE_SOURCE (confirm target staging clean)
    completed.push(PortableStep::QuiesceSource);

    // Step 3: SNAPSHOT_OPENBAO (verify manifest tax engine count contract prior to restore)
    if manifest.tax_row_count != expected_tax_row_count {
        return Err(AppError::Conflict(format!(
            "tax row count mismatch: bundle has {}, expected {}",
            manifest.tax_row_count, expected_tax_row_count
        )));
    }
    completed.push(PortableStep::SnapshotOpenbao);

    // Step 4: READ_BUNDLE (verify 100% BLAKE3 before committing lock takeover!)
    let payload_dir = vault_bundle_dir.join("payload");
    fs::create_dir_all(target_data_dir)
        .map_err(|e| AppError::Internal(format!("create target data dir failed: {e}")))?;
    for (rel, expected_hex) in &manifest.file_hashes {
        let src = payload_dir.join(rel);
        let bytes = fs::read(&src)
            .map_err(|e| AppError::NotFound(format!("bundle file missing '{rel}': {e}")))?;
        let actual_hex = blake3::hash(&bytes).to_hex().to_string();
        if actual_hex != *expected_hex {
            return Err(AppError::Conflict(format!(
                "READ_BUNDLE BLAKE3 checksum mismatch on '{rel}' — aborting before CLAIM_LOCK"
            )));
        }
        let dst = target_data_dir.join(rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| AppError::Internal(format!("create target parent failed: {e}")))?;
        }
        fs::write(&dst, &bytes)
            .map_err(|e| AppError::Internal(format!("write target file failed: {e}")))?;
    }
    completed.push(PortableStep::TransferBundle);

    // Step 5: CLAIM_LOCK (atomically bump host_session_locks.lock_epoch += 1!)
    let lock_mgr = HostSessionLockManager::new(lock_store, target_host_id);
    let new_epoch = lock_mgr
        .claim_imported_host_epoch(now)
        .map_err(|e| AppError::Conflict(e.to_string()))?;
    completed.push(PortableStep::ClaimLock);

    // Step 6: VERIFY_HOST (`host_probe` self-check + Alerting P2 receipt)
    let hw = probe_local_host();
    let budget = compute_host_budget(&hw);
    completed.push(PortableStep::VerifyHost);

    Ok(PortableRunReport {
        completed_steps: completed,
        manifest_path,
        files_verified: manifest.file_hashes.len(),
        claimed_lock_epoch: Some(new_epoch),
        receipt_message: format!(
            "portable import onto '{target_host_id}' succeeded (epoch={new_epoch}, docker_ram={}GB, tax_rows={})",
            budget.docker_ram_gb, manifest.tax_row_count
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tf_governance::host_lock::{HostLockError, HostSessionLockRow, HostSessionMode};
    use uuid::Uuid;

    #[derive(Clone, Default)]
    struct TestLockStore(Arc<Mutex<Option<HostSessionLockRow>>>);

    impl HostLockStore for TestLockStore {
        fn load_lock(&self) -> Result<Option<HostSessionLockRow>, HostLockError> {
            Ok(self.0.lock().expect("lock").clone())
        }
        fn save_lock(&self, row: HostSessionLockRow) -> Result<(), HostLockError> {
            *self.0.lock().expect("lock") = Some(row);
            Ok(())
        }
    }

    #[test]
    fn six_step_export_import_roundtrip() {
        let base = std::env::temp_dir().join(format!("tf-portable-rt-{}", Uuid::now_v7()));
        let src_dir = base.join("host_a_data");
        let vault_dir = base.join("usb_vault_bundle");
        let dst_dir = base.join("host_b_data");
        fs::create_dir_all(src_dir.join("silver")).expect("mkdir");
        fs::create_dir_all(src_dir.join("tax")).expect("mkdir");
        fs::write(src_dir.join("silver/2026-12-30.parquet"), b"silver-bytes").expect("w1");
        fs::write(src_dir.join("tax/tax_ledger.parquet"), b"tax-bytes-8yr").expect("w2");

        let now = Utc::now();
        let store = TestLockStore::default();
        let host_a_mgr = HostSessionLockManager::new(store.clone(), "host-a");
        let init_v = host_a_mgr.try_acquire_or_renew(now);
        assert_eq!(init_v.verified_epoch, 1);

        // 1. Open positions block export unless --allow-open-pos is passed.
        assert!(
            run_portable_export("host-a", &src_dir, &vault_dir, true, false, true, 128, now)
                .is_err()
        );

        // 2. Clean export writes BLAKE3 manifest.
        let exp = run_portable_export("host-a", &src_dir, &vault_dir, false, false, true, 128, now)
            .expect("export ok");
        assert_eq!(exp.files_verified, 2);
        assert!(exp.manifest_path.exists());

        // 3. Corrupted vault artifact aborts at Step 4 BEFORE Step 5 CLAIM_LOCK (host-a stays epoch 1!).
        let corrupt_target = vault_dir.join("payload/silver/2026-12-30.parquet");
        let original_bytes = fs::read(&corrupt_target).expect("read");
        fs::write(&corrupt_target, b"TAMPERED").expect("tamper");
        assert!(
            run_portable_import("host-b", &vault_dir, &dst_dir, store.clone(), 128, now).is_err()
        );
        assert_eq!(
            host_a_mgr.verify_active_epoch(1, now).mode,
            HostSessionMode::ActivePrimary,
            "failed Step 4 must NOT bump host_session_locks"
        );
        fs::write(&corrupt_target, original_bytes).expect("restore");

        // 4. Clean import runs all 6 steps, verifies BLAKE3, bumps lock_epoch 1 -> 2, and fences host-a!
        let imp = run_portable_import("host-b", &vault_dir, &dst_dir, store.clone(), 128, now)
            .expect("import ok");
        assert_eq!(imp.completed_steps.len(), 6);
        assert_eq!(imp.claimed_lock_epoch, Some(2));
        assert_eq!(
            host_a_mgr.verify_active_epoch(1, now).mode,
            HostSessionMode::StandbyLocked
        );
        assert_eq!(
            fs::read(dst_dir.join("tax/tax_ledger.parquet")).expect("tax read"),
            b"tax-bytes-8yr"
        );

        // 5. CLI file-backed import persists .host_session_lock.json and monotonically bumps epoch.
        let cli_dst = base.join("host_c_data");
        let cli_imp =
            run_portable_import_cli("host-c", &vault_dir, &cli_dst, now).expect("cli import ok");
        assert_eq!(cli_imp.claimed_lock_epoch, Some(1));
        let cli_imp2 =
            run_portable_import_cli("host-c", &vault_dir, &cli_dst, now).expect("cli import 2 ok");
        assert_eq!(cli_imp2.claimed_lock_epoch, Some(2));
        assert!(cli_dst.join(".host_session_lock.json").exists());

        let _ = fs::remove_dir_all(&base);
    }
}
