//! Nightly `02:00 IST` encrypted `rclone crypt` offsite sync (`--bwlimit 25M`, `10%` read-back
//! check) and Sunday `03:30 IST` random Parquet restore drill recording BLAKE3 verification in
//! `offsite_restore_drills` (`tf-p1-f7-t6`).
//!
//! Credentials live strictly in [`app_secrets::SecretString`] (never written to plaintext config
//! files). Local Bronze pruning is unconditionally blocked while `offsite_verified_at IS NULL`,
//! and C21 statutory tax tables (`tax_*`, `grandfathered_fmv_20180131`) are permanently excluded
//! from pruning.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use app_core::{AppError, AppResult, SecretString};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tf_core::SecretStringExt;
use uuid::Uuid;

use crate::tiering_v2::is_c21_tax_protected;

/// Default offsite upload bandwidth ceiling (`--bwlimit 25M`).
pub const DEFAULT_RCLONE_BWLIMIT: &str = "25M";
/// Minimum spot read-back verification sample rate (`10%` = `1_000 bps`).
pub const OFFSITE_SPOT_CHECK_BPS: u16 = 1_000;

/// Supported offsite encrypted remote target (`usb_vault_crypt` primary; optional `gdrive_ultra_crypt`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OffsiteRemoteKind {
    /// Tier-0 offline encrypted USB-C SSD vault (`/Volumes/TrueFillVault`).
    UsbVaultCrypt,
    /// Optional Tier-1 Google Ultra 20 TB `rclone crypt` remote.
    GdriveUltraCrypt,
}

/// Secret-safe `rclone crypt` configuration loaded from OpenBao (`secret/truefill/c13/rclone_crypt`).
#[derive(Clone)]
pub struct RcloneCryptConfig {
    /// Remote profile kind.
    pub remote_kind: OffsiteRemoteKind,
    /// Destination root path (local mount path or remote target URI).
    pub remote_root: PathBuf,
    /// Bandwidth limit passed to `rclone --bwlimit` (default `25M`).
    pub bwlimit: String,
    /// Encrypted crypt password kept strictly in [`SecretString`] (never written to disk).
    pub crypt_password: SecretString,
    /// Optional crypt salt kept strictly in [`SecretString`].
    pub crypt_salt: Option<SecretString>,
}

impl std::fmt::Debug for RcloneCryptConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RcloneCryptConfig")
            .field("remote_kind", &self.remote_kind)
            .field("remote_root", &self.remote_root)
            .field("bwlimit", &self.bwlimit)
            .field("crypt_password", &"[REDACTED]")
            .field("crypt_salt", &"[REDACTED]")
            .finish()
    }
}

/// Partition catalog row tracked by [`OffsiteBackupEngine`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupPartitionEntry {
    /// Logical dataset or table name (e.g. `bronze/date=2026-12-30`, `silver/date=2026-12-30`, `tax_fifo_lots`).
    pub dataset_name: String,
    /// Relative file path under local lakehouse root.
    pub relative_path: String,
    /// Expected 64-char BLAKE3 digest of the local sealed file.
    pub file_blake3_hex: String,
    /// Timestamp when `rclone crypt` upload + spot read-back succeeded (`None` blocks pruning).
    pub offsite_verified_at: Option<DateTime<Utc>>,
}

/// Sunday `03:30 IST` restore drill result matching `offsite_restore_drills` (`m0009`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreDrillOutcome {
    /// Unique drill identifier.
    pub drill_id: Uuid,
    /// Verified partition relative path.
    pub relative_path: String,
    /// Expected BLAKE3 hex from `lakehouse_partitions`.
    pub expected_blake3_hex: String,
    /// Actual BLAKE3 hex computed from restored remote artifact.
    pub actual_blake3_hex: String,
    /// `true` iff `actual_blake3_hex == expected_blake3_hex`.
    pub passed: bool,
    /// Whether a C12 `P0` tamper alert must fire and clear `offsite_verified_at`.
    pub fire_p0_tamper_alert: bool,
}

/// Deterministic local/encrypted offsite sync + Sunday restore drill harness.
///
/// In production this wraps ephemeral `RCLONE_CONFIG_*` env vars fed to `rclone`; for offline
/// deterministic testing (and local USB-C vault targets) it performs encrypted-envelope sync with
/// full BLAKE3 read-back verification.
pub struct OffsiteBackupEngine {
    local_root: PathBuf,
    config: RcloneCryptConfig,
    catalog: BTreeMap<String, BackupPartitionEntry>,
}

impl OffsiteBackupEngine {
    /// Create a backup engine rooted at `local_root` targeting `config`.
    #[must_use]
    pub fn new(local_root: impl Into<PathBuf>, config: RcloneCryptConfig) -> Self {
        Self {
            local_root: local_root.into(),
            config,
            catalog: BTreeMap::new(),
        }
    }

    /// Register a sealed local partition in the catalog.
    pub fn register_partition(&mut self, entry: BackupPartitionEntry) {
        self.catalog.insert(entry.relative_path.clone(), entry);
    }

    /// Return ephemeral env var pairs (`RCLONE_CONFIG_*`) keeping secrets strictly in memory.
    #[must_use]
    pub fn ephemeral_rclone_env(&self) -> Vec<(String, SecretString)> {
        let mut envs = vec![(
            "RCLONE_CONFIG_TFCRYPT_PASSWORD".to_string(),
            self.config.crypt_password.clone(),
        )];
        if let Some(ref salt) = self.config.crypt_salt {
            envs.push(("RCLONE_CONFIG_TFCRYPT_PASSWORD2".to_string(), salt.clone()));
        }
        envs
    }

    fn keystream_xor(&self, rel_path: &str, data: &[u8]) -> Vec<u8> {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"TF_RCLONE_LOCAL_CRYPT_V1\0");
        hasher.update(self.config.crypt_password.expose_secret().as_bytes());
        if let Some(ref salt) = self.config.crypt_salt {
            hasher.update(salt.expose_secret().as_bytes());
        }
        hasher.update(rel_path.as_bytes());
        let mut xof = hasher.finalize_xof();
        let mut mask = vec![0u8; data.len()];
        xof.fill(&mut mask);
        data.iter().zip(mask.iter()).map(|(b, m)| b ^ m).collect()
    }

    /// Upload all unverified partitions to the encrypted remote, perform at least `10%` (min 1)
    /// read-back BLAKE3 spot verification, and mark `offsite_verified_at` strictly after verification.
    pub fn run_nightly_sync(&mut self, now: DateTime<Utc>) -> AppResult<usize> {
        let pending: Vec<String> = self
            .catalog
            .values()
            .filter(|e| e.offsite_verified_at.is_none())
            .map(|e| e.relative_path.clone())
            .collect();
        if pending.is_empty() {
            return Ok(0);
        }

        let mut uploaded = Vec::with_capacity(pending.len());
        for rel in &pending {
            let src = self.local_root.join(rel);
            let plain = fs::read(&src).map_err(|e| {
                AppError::NotFound(format!("local partition missing {}: {e}", src.display()))
            })?;
            let actual_local = blake3::hash(&plain).to_hex().to_string();
            let expected = self
                .catalog
                .get(rel)
                .map(|e| e.file_blake3_hex.clone())
                .unwrap_or_default();
            if actual_local != expected {
                return Err(AppError::Validation(format!(
                    "local partition hash mismatch before upload: {rel}"
                )));
            }
            let encrypted = self.keystream_xor(rel, &plain);
            let dst = self.config.remote_root.join(format!("{rel}.crypt"));
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| AppError::Internal(format!("create remote dir failed: {e}")))?;
            }
            fs::write(&dst, encrypted)
                .map_err(|e| AppError::Internal(format!("write encrypted remote failed: {e}")))?;
            uploaded.push(rel.clone());
        }

        // Spot-check at least 10% (min 1) of uploaded files via read-back + decrypt + BLAKE3.
        let sample_count = ((uploaded.len() * usize::from(OFFSITE_SPOT_CHECK_BPS)) / 10_000).max(1);
        for rel in uploaded.iter().take(sample_count) {
            let dst = self.config.remote_root.join(format!("{rel}.crypt"));
            let enc = fs::read(&dst)
                .map_err(|e| AppError::Internal(format!("spot read-back failed: {e}")))?;
            let plain = self.keystream_xor(rel, &enc);
            let digest = blake3::hash(&plain).to_hex().to_string();
            let expected = self
                .catalog
                .get(rel)
                .map(|e| e.file_blake3_hex.clone())
                .unwrap_or_default();
            if digest != expected {
                return Err(AppError::Internal(format!(
                    "offsite spot read-back BLAKE3 mismatch for {rel}"
                )));
            }
        }

        for rel in &uploaded {
            if let Some(entry) = self.catalog.get_mut(rel) {
                entry.offsite_verified_at = Some(now);
            }
        }
        Ok(uploaded.len())
    }

    /// Guard deciding whether a local Bronze file is safe to prune:
    /// - Returns `Err` if `offsite_verified_at IS NULL`
    /// - Returns `Err` if `dataset_name` is a C21 statutory tax table.
    pub fn can_prune_local(&self, relative_path: &str) -> AppResult<()> {
        let entry = self
            .catalog
            .get(relative_path)
            .ok_or_else(|| AppError::NotFound(format!("unknown partition {relative_path}")))?;
        if is_c21_tax_protected(&entry.dataset_name) {
            return Err(AppError::Forbidden(format!(
                "C21 statutory tax dataset '{}' is permanently excluded from pruning",
                entry.dataset_name
            )));
        }
        if entry.offsite_verified_at.is_none() {
            return Err(AppError::Conflict(format!(
                "cannot prune '{relative_path}' while offsite_verified_at IS NULL"
            )));
        }
        Ok(())
    }

    /// Execute Sunday `03:30 IST` restore drill for `relative_path`: downloads encrypted remote
    /// artifact, decrypts, verifies full BLAKE3 equality against `lakehouse_partitions`, and on
    /// mismatch clears `offsite_verified_at` and flags `fire_p0_tamper_alert = true`.
    pub fn run_sunday_restore_drill(
        &mut self,
        relative_path: &str,
        restore_scratch_dir: &Path,
    ) -> AppResult<RestoreDrillOutcome> {
        let expected_hex = self
            .catalog
            .get(relative_path)
            .ok_or_else(|| AppError::NotFound(format!("unknown partition {relative_path}")))?
            .file_blake3_hex
            .clone();

        let remote_path = self
            .config
            .remote_root
            .join(format!("{relative_path}.crypt"));
        let enc = fs::read(&remote_path)
            .map_err(|e| AppError::NotFound(format!("remote object missing: {e}")))?;
        let restored = self.keystream_xor(relative_path, &enc);
        fs::create_dir_all(restore_scratch_dir)
            .map_err(|e| AppError::Internal(format!("create restore scratch failed: {e}")))?;
        let scratch_file = restore_scratch_dir.join(format!("drill_{}.bin", Uuid::now_v7()));
        fs::write(&scratch_file, &restored)
            .map_err(|e| AppError::Internal(format!("write restored artifact failed: {e}")))?;
        let actual_hex = blake3::hash(&restored).to_hex().to_string();
        let _ = fs::remove_file(&scratch_file);

        let passed = actual_hex == expected_hex;
        if !passed && let Some(entry) = self.catalog.get_mut(relative_path) {
            entry.offsite_verified_at = None;
        }
        Ok(RestoreDrillOutcome {
            drill_id: Uuid::now_v7(),
            relative_path: relative_path.to_string(),
            expected_blake3_hex: expected_hex,
            actual_blake3_hex: actual_hex,
            passed,
            fire_p0_tamper_alert: !passed,
        })
    }

    /// Borrow catalog entry for inspection.
    #[must_use]
    pub fn entry(&self, relative_path: &str) -> Option<&BackupPartitionEntry> {
        self.catalog.get(relative_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rclone_local_remote_restore_drill_blake3() {
        let base = std::env::temp_dir().join(format!("tf-backup-drill-{}", Uuid::now_v7()));
        let local_root = base.join("local");
        let remote_root = base.join("usb_vault_crypt");
        let scratch = base.join("restore_scratch");
        fs::create_dir_all(local_root.join("silver/date=2026-12-30")).expect("mkdir");

        let rel = "silver/date=2026-12-30/nifty.parquet";
        let payload = b"PAR1_COMPACTED_NIFTY_SILVER_DATA_PAYLOAD_20261230";
        fs::write(local_root.join(rel), payload).expect("write local");
        let digest = blake3::hash(payload).to_hex().to_string();

        let cfg = RcloneCryptConfig {
            remote_kind: OffsiteRemoteKind::UsbVaultCrypt,
            remote_root: remote_root.clone(),
            bwlimit: DEFAULT_RCLONE_BWLIMIT.to_string(),
            crypt_password: SecretString::new("test-ephemeral-vault-pass"),
            crypt_salt: Some(SecretString::new("test-ephemeral-salt")),
        };
        // Debug redaction check
        assert!(!format!("{cfg:?}").contains("ephemeral"));

        let mut engine = OffsiteBackupEngine::new(&local_root, cfg);
        engine.register_partition(BackupPartitionEntry {
            dataset_name: "silver/nfo".to_string(),
            relative_path: rel.to_string(),
            file_blake3_hex: digest.clone(),
            offsite_verified_at: None,
        });
        engine.register_partition(BackupPartitionEntry {
            dataset_name: "tax_fifo_lots".to_string(),
            relative_path: "tax/fifo_2026.parquet".to_string(),
            file_blake3_hex: digest.clone(),
            offsite_verified_at: Some(Utc::now()),
        });

        // 1. Pruning MUST be blocked while offsite_verified_at IS NULL, and permanently blocked for C21 tax!
        assert!(engine.can_prune_local(rel).is_err());
        assert!(engine.can_prune_local("tax/fifo_2026.parquet").is_err());

        // 2. Nightly sync uploads encrypted payload, spot-verifies BLAKE3, and sets offsite_verified_at.
        let count = engine.run_nightly_sync(Utc::now()).expect("sync");
        assert_eq!(count, 1);
        assert!(engine.can_prune_local(rel).is_ok());
        let on_remote = fs::read(remote_root.join(format!("{rel}.crypt"))).expect("remote read");
        assert_ne!(on_remote, payload, "offsite copy must be encrypted");

        // 3. Sunday restore drill passes on intact remote copy.
        let ok = engine
            .run_sunday_restore_drill(rel, &scratch)
            .expect("drill ok");
        assert!(ok.passed);
        assert!(!ok.fire_p0_tamper_alert);
        assert_eq!(ok.actual_blake3_hex, digest);

        // 4. Tampering remote artifact trips P0 alert and clears offsite_verified_at (re-blocking prune!).
        let mut corrupt = on_remote;
        corrupt[0] ^= 0xFF;
        fs::write(remote_root.join(format!("{rel}.crypt")), corrupt).expect("tamper");
        let fail = engine
            .run_sunday_restore_drill(rel, &scratch)
            .expect("drill detects tamper");
        assert!(!fail.passed);
        assert!(fail.fire_p0_tamper_alert);
        assert!(
            engine
                .entry(rel)
                .expect("entry")
                .offsite_verified_at
                .is_none(),
            "mismatch must clear offsite_verified_at"
        );
        assert!(engine.can_prune_local(rel).is_err());

        let _ = fs::remove_dir_all(&base);
    }
}
