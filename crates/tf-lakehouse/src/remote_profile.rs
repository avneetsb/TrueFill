//! Pluggable `StorageRemoteProfile` (`usb_vault_crypt` primary at `/Volumes/TrueFillVault`,
//! optional `gdrive_ultra_crypt` Google Ultra 20 TB) and zero-loss offboarding verification
//! (`tf-p1-f11-t6`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use app_core::{AppError, AppResult};
use serde::{Deserialize, Serialize};

use crate::backup::OffsiteRemoteKind;

/// Default offline Tier-0 USB-C encrypted vault mount path.
pub const DEFAULT_USB_VAULT_MOUNT: &str = "/Volumes/TrueFillVault";

/// Pluggable storage remote profile (`gdrive_ultra_crypt` is strictly optional — `enabled = false`
/// works out of the box using Tier-0 `usb_vault_crypt`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageRemoteProfile {
    /// Stable profile slug (`"usb_vault_crypt"` or `"gdrive_ultra_crypt"`).
    pub profile_name: String,
    /// Remote kind.
    pub kind: OffsiteRemoteKind,
    /// Destination root directory / remote URI.
    pub root_path: PathBuf,
    /// Whether this remote is enabled.
    pub enabled: bool,
}

impl StorageRemoteProfile {
    /// Default primary offline encrypted USB-C vault profile.
    #[must_use]
    pub fn usb_vault_default() -> Self {
        Self {
            profile_name: "usb_vault_crypt".to_string(),
            kind: OffsiteRemoteKind::UsbVaultCrypt,
            root_path: PathBuf::from(DEFAULT_USB_VAULT_MOUNT),
            enabled: true,
        }
    }

    /// Optional Google Drive Ultra 20 TB cloud remote (disabled by default).
    #[must_use]
    pub fn gdrive_ultra_optional(root: impl Into<PathBuf>, enabled: bool) -> Self {
        Self {
            profile_name: "gdrive_ultra_crypt".to_string(),
            kind: OffsiteRemoteKind::GdriveUltraCrypt,
            root_path: root.into(),
            enabled,
        }
    }
}

/// Summary emitted by [`migrate_remote_zero_loss`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteMigrationReport {
    /// Source profile name.
    pub source_profile: String,
    /// Target profile name.
    pub target_profile: String,
    /// Count of objects streamed & verified with 100% BLAKE3 equality.
    pub objects_verified: usize,
    /// Whether active catalog pointer was flipped to `target_profile`.
    pub pointer_flipped: bool,
    /// Whether source cloud copies were purged (strictly requires `confirm_purge = true`).
    pub source_purged: bool,
}

/// Stream every object listed in `expected_hashes` (`rel_path -> blake3_hex`) from `source` to
/// `target`, recompute full BLAKE3 equality on the target copy, refuse pointer flip on ANY
/// mismatch, and refuse source deletion unless `confirm_purge == true`.
pub fn migrate_remote_zero_loss(
    source: &StorageRemoteProfile,
    target: &StorageRemoteProfile,
    expected_hashes: &BTreeMap<String, String>,
    active_pointer: &mut String,
    confirm_purge: bool,
) -> AppResult<RemoteMigrationReport> {
    if !target.enabled {
        return Err(AppError::Validation(format!(
            "target remote '{}' is disabled",
            target.profile_name
        )));
    }
    if expected_hashes.is_empty() {
        return Err(AppError::Validation(
            "refusing empty remote migration (0 objects)".into(),
        ));
    }

    let mut staged_paths = Vec::with_capacity(expected_hashes.len());
    for (rel, expected_hex) in expected_hashes {
        let src_file = source.root_path.join(rel);
        let bytes = fs::read(&src_file).map_err(|e| {
            AppError::NotFound(format!(
                "source object missing '{}': {e}",
                src_file.display()
            ))
        })?;
        let actual_src = blake3::hash(&bytes).to_hex().to_string();
        if actual_src != *expected_hex {
            return Err(AppError::Conflict(format!(
                "source BLAKE3 mismatch on '{rel}' — aborting without flipping pointer"
            )));
        }

        let dst_file = target.root_path.join(rel);
        if let Some(parent) = dst_file.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| AppError::Internal(format!("create target dir failed: {e}")))?;
        }
        fs::write(&dst_file, &bytes)
            .map_err(|e| AppError::Internal(format!("write target object failed: {e}")))?;

        // Full read-back BLAKE3 check on target.
        let readback = fs::read(&dst_file)
            .map_err(|e| AppError::Internal(format!("target read-back failed: {e}")))?;
        let actual_dst = blake3::hash(&readback).to_hex().to_string();
        if actual_dst != *expected_hex {
            return Err(AppError::Conflict(format!(
                "target BLAKE3 mismatch on '{rel}' — aborting without flipping pointer"
            )));
        }
        staged_paths.push(src_file);
    }

    // 100% BLAKE3 verified -> atomically flip active remote pointer.
    *active_pointer = target.profile_name.clone();

    let mut source_purged = false;
    if confirm_purge {
        for p in &staged_paths {
            let _ = fs::remove_file(p);
        }
        source_purged = true;
    }

    Ok(RemoteMigrationReport {
        source_profile: source.profile_name.clone(),
        target_profile: target.profile_name.clone(),
        objects_verified: expected_hashes.len(),
        pointer_flipped: true,
        source_purged,
    })
}

/// Recursively scan a remote directory into `(relative_path -> blake3_hex)` manifest.
pub fn compute_tree_blake3_manifest(root: &Path) -> AppResult<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir)
            .map_err(|e| AppError::Internal(format!("read_dir {} failed: {e}", dir.display())))?;
        for entry in entries {
            let entry = entry.map_err(|e| AppError::Internal(e.to_string()))?;
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file() {
                let rel = path
                    .strip_prefix(root)
                    .map_err(|e| AppError::Internal(e.to_string()))?
                    .to_string_lossy()
                    .replace('\\', "/");
                let bytes = fs::read(&path).map_err(|e| {
                    AppError::Internal(format!("read {} failed: {e}", path.display()))
                })?;
                out.insert(rel, blake3::hash(&bytes).to_hex().to_string());
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn optional_gdrive_zero_loss_offboard_to_usb_vault_and_mismatch_abort() {
        let base = std::env::temp_dir().join(format!("tf-remote-offboard-{}", Uuid::now_v7()));
        let gdrive_dir = base.join("gdrive_ultra_crypt");
        let usb_dir = base.join("usb_vault_crypt");
        fs::create_dir_all(gdrive_dir.join("silver")).expect("mkdir");
        fs::create_dir_all(gdrive_dir.join("tax")).expect("mkdir");

        fs::write(
            gdrive_dir.join("silver/2026-12-30.parquet.crypt"),
            b"silver-blob-1",
        )
        .expect("w");
        fs::write(gdrive_dir.join("tax/c21_fy26.parquet.crypt"), b"tax-blob-1").expect("w");

        let gdrive = StorageRemoteProfile::gdrive_ultra_optional(&gdrive_dir, true);
        let usb = StorageRemoteProfile {
            root_path: usb_dir.clone(),
            ..StorageRemoteProfile::usb_vault_default()
        };
        let manifest = compute_tree_blake3_manifest(&gdrive_dir).expect("manifest");
        assert_eq!(manifest.len(), 2);

        // 1. Mismatch MUST abort without flipping active_pointer!
        let mut bad_manifest = manifest.clone();
        bad_manifest.insert(
            "silver/2026-12-30.parquet.crypt".to_string(),
            "0".repeat(64),
        );
        let mut active_ptr = "gdrive_ultra_crypt".to_string();
        assert!(
            migrate_remote_zero_loss(&gdrive, &usb, &bad_manifest, &mut active_ptr, false).is_err()
        );
        assert_eq!(active_ptr, "gdrive_ultra_crypt");

        // 2. Clean migration without --confirm-purge flips pointer and preserves cloud source.
        let r1 = migrate_remote_zero_loss(&gdrive, &usb, &manifest, &mut active_ptr, false)
            .expect("migrate ok");
        assert!(r1.pointer_flipped);
        assert!(!r1.source_purged);
        assert_eq!(active_ptr, "usb_vault_crypt");
        assert!(gdrive_dir.join("silver/2026-12-30.parquet.crypt").exists());
        assert_eq!(
            compute_tree_blake3_manifest(&usb_dir).expect("usb manifest"),
            manifest
        );

        // 3. Explicit confirm_purge=true removes cloud source only after full BLAKE3 verification.
        let r2 = migrate_remote_zero_loss(&gdrive, &usb, &manifest, &mut active_ptr, true)
            .expect("migrate + purge");
        assert!(r2.source_purged);
        assert!(!gdrive_dir.join("silver/2026-12-30.parquet.crypt").exists());

        let _ = fs::remove_dir_all(&base);
    }
}
