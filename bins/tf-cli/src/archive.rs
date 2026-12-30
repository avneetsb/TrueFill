//! `tf-cli archive migrate-off-gdrive` command wrapper (`tf-p1-f11-t6`) delegating to
//! [`tf_lakehouse::remote_profile::migrate_remote_zero_loss`].

use std::path::Path;

use app_core::AppResult;
use tf_lakehouse::remote_profile::{
    RemoteMigrationReport, StorageRemoteProfile, compute_tree_blake3_manifest,
    migrate_remote_zero_loss,
};

/// Execute `tf-cli archive migrate-off-gdrive --target usb_vault_crypt [--confirm-purge]`.
pub fn run_migrate_off_gdrive(
    gdrive_root: &Path,
    usb_vault_root: &Path,
    active_pointer: &mut String,
    confirm_purge: bool,
) -> AppResult<RemoteMigrationReport> {
    let source = StorageRemoteProfile::gdrive_ultra_optional(gdrive_root, true);
    let target = StorageRemoteProfile {
        root_path: usb_vault_root.to_path_buf(),
        ..StorageRemoteProfile::usb_vault_default()
    };
    let expected = compute_tree_blake3_manifest(gdrive_root)?;
    migrate_remote_zero_loss(&source, &target, &expected, active_pointer, confirm_purge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use uuid::Uuid;

    #[test]
    fn migrate_off_gdrive_zero_loss() {
        let base = std::env::temp_dir().join(format!("tf-cli-archive-{}", Uuid::now_v7()));
        let gdrive = base.join("gdrive");
        let usb = base.join("usb_vault");
        fs::create_dir_all(gdrive.join("silver")).expect("mkdir");
        fs::create_dir_all(gdrive.join("tax")).expect("mkdir");
        fs::write(gdrive.join("silver/day1.parquet.crypt"), b"enc-silver-1").expect("w");
        fs::write(gdrive.join("tax/fy26.parquet.crypt"), b"enc-tax-1").expect("w");

        let mut ptr = "gdrive_ultra_crypt".to_string();
        // Without --confirm-purge: 100% BLAKE3 verified, pointer flips, cloud copy retained.
        let r1 = run_migrate_off_gdrive(&gdrive, &usb, &mut ptr, false).expect("migrate");
        assert_eq!(r1.objects_verified, 2);
        assert!(r1.pointer_flipped);
        assert!(!r1.source_purged);
        assert_eq!(ptr, "usb_vault_crypt");
        assert!(gdrive.join("silver/day1.parquet.crypt").exists());

        // With --confirm-purge: cloud copy removed only after 100% BLAKE3 parity.
        let r2 = run_migrate_off_gdrive(&gdrive, &usb, &mut ptr, true).expect("migrate purge");
        assert!(r2.source_purged);
        assert!(!gdrive.join("silver/day1.parquet.crypt").exists());
        assert_eq!(
            fs::read(usb.join("tax/fy26.parquet.crypt")).expect("read usb"),
            b"enc-tax-1"
        );

        let _ = fs::remove_dir_all(&base);
    }
}
