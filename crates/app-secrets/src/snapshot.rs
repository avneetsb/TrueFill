//! Vault encrypted USB Raft snapshot codec (`tf-p5-f2-t06`):
//! - Binary envelope: `TFVS01 || salt(16B) || nonce(24B) || ciphertext+tag || blake3(32B)`
//! - Compression: `zstd` level 9
//! - Encryption: Argon2id KDF + `XChaCha20-Poly1305` AEAD
//! - Atomic write (`<name>.tmp -> fsync -> rename`) preventing mid-write USB removal corruption (`RACE-32`)
//! - Strict retention pruning keeping `<= 14` `.snap.enc` files (`<= 10 MB` on USB)
//! - RAM-only USB unlock keyfile decryption into `Zeroizing` vectors (zero disk staging).

use std::fs::{self, File};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use app_core::{AppError, AppResult, SecretString};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit as _, OsRng as AeadOsRng};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use chrono::{DateTime, Utc};
use rand_core::{OsRng, RngCore as _};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroizing;

/// Magic header for encrypted TrueFill Vault Snapshots (`TFVS01`).
pub const SNAPSHOT_MAGIC: &[u8; 6] = b"TFVS01";
/// KDF salt length in bytes.
pub const SNAPSHOT_SALT_BYTES: usize = 16;
/// `XChaCha20-Poly1305` nonce length in bytes.
pub const SNAPSHOT_NONCE_BYTES: usize = 24;
/// Trailing BLAKE3 digest length in bytes.
pub const SNAPSHOT_BLAKE3_BYTES: usize = 32;
/// Maximum retained encrypted snapshots on USB (`14` files).
pub const MAX_RETAINED_SNAPSHOTS: usize = 14;
/// Maximum encrypted snapshot size (`10 MiB` envelope DoS guard).
pub const MAX_SNAPSHOT_BYTES: usize = 10 * 1024 * 1024;
/// Maximum encrypted USB unlock keyfile size (`256 KiB` DoS guard).
pub const MAX_KEYFILE_BYTES: usize = 256 * 1024;
/// Zstd compression level (`9`).
pub const SNAPSHOT_ZSTD_LEVEL: i32 = 9;
/// Canonical encrypted USB recovery kit filename.
pub const USB_RECOVERY_KIT_FILENAME: &str = "truefill-recovery-kit.key.enc";

/// USB encrypted Vault mount inspection report (`GET /api/v1/vault/usb-status`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsbVaultStatus {
    /// True if USB directory exists and is a directory.
    pub mounted: bool,
    /// True if USB directory appears writable.
    pub writable: bool,
    /// Configured mount path.
    pub mount_path: String,
    /// Count of retained `.snap.enc` files found.
    pub snapshot_count: usize,
    /// Combined byte size of `.snap.enc` files.
    pub total_bytes: u64,
    /// True if an encrypted recovery keyfile (`*.key.enc`) was detected.
    pub keyfile_detected: bool,
}

/// Metadata produced when creating or verifying an encrypted USB snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotRunRecord {
    /// Snapshot UUID.
    pub snapshot_id: Uuid,
    /// Storage target (`usb_vault` or `local_staging`).
    pub storage_target: String,
    /// File basename (`*.snap.enc`).
    pub file_name: String,
    /// Encrypted file size in bytes.
    pub size_bytes: u64,
    /// 64-char hex BLAKE3 digest of envelope payload.
    pub blake3_hex: String,
    /// Cipher algorithm tag (`xchacha20poly1305`).
    pub cipher_algo: String,
    /// Verification timestamp.
    pub verified_at: Option<DateTime<Utc>>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Number of stale/excess snapshots pruned during this run.
    pub pruned_count: usize,
}

/// Argon2id parameters for snapshot KDF (production 64 MiB default; fast override for tests).
#[derive(Debug, Clone, Copy)]
pub struct SnapshotKdfParams {
    /// Memory cost in KiB.
    pub m_cost_kib: u32,
    /// Iterations.
    pub t_cost: u32,
    /// Parallelism.
    pub p_cost: u32,
}

impl Default for SnapshotKdfParams {
    fn default() -> Self {
        Self {
            m_cost_kib: 65_536,
            t_cost: 3,
            p_cost: 4,
        }
    }
}

impl SnapshotKdfParams {
    /// Fast KDF parameters for unit/integration tests.
    #[must_use]
    pub const fn fast_for_tests() -> Self {
        Self {
            m_cost_kib: 4_096,
            t_cost: 1,
            p_cost: 1,
        }
    }

    fn derive_key(
        self,
        passphrase: &SecretString,
        kdf_nonce: &[u8; 16],
    ) -> AppResult<Zeroizing<[u8; 32]>> {
        let params = Params::new(self.m_cost_kib, self.t_cost, self.p_cost, Some(32))
            .map_err(|e| AppError::Internal(format!("argon2 snapshot params invalid: {e}")))?;
        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut key = Zeroizing::new([0_u8; 32]);
        argon2
            .hash_password_into(passphrase.expose().as_bytes(), kdf_nonce, key.as_mut())
            .map_err(|e| AppError::Internal(format!("argon2 snapshot kdf failed: {e}")))?;
        Ok(key)
    }
}

/// Encrypt arbitrary bytes into the `TFVS01 || salt(16B) || nonce(24B) || ct+tag || blake3(32B)` envelope in RAM.
pub fn encrypt_envelope_in_ram(
    plaintext: &[u8],
    passphrase: &SecretString,
    kdf: SnapshotKdfParams,
) -> AppResult<(Vec<u8>, String)> {
    let compressed = zstd::bulk::compress(plaintext, SNAPSHOT_ZSTD_LEVEL)
        .map_err(|e| AppError::Internal(format!("zstd compress failed: {e}")))?;
    let kdf_nonce: [u8; SNAPSHOT_SALT_BYTES] =
        std::array::from_fn(|_| (OsRng.next_u32() & 0xff) as u8);
    let aead_nonce = XChaCha20Poly1305::generate_nonce(&mut AeadOsRng);

    let key = kdf.derive_key(passphrase, &kdf_nonce)?;
    let cipher = XChaCha20Poly1305::new(key.as_ref().into());
    let ciphertext = cipher
        .encrypt(&aead_nonce, compressed.as_slice())
        .map_err(|_| AppError::Internal("snapshot AEAD encryption failed".to_string()))?;

    let mut body = Vec::with_capacity(
        SNAPSHOT_MAGIC.len()
            + SNAPSHOT_SALT_BYTES
            + SNAPSHOT_NONCE_BYTES
            + ciphertext.len()
            + SNAPSHOT_BLAKE3_BYTES,
    );
    body.extend_from_slice(SNAPSHOT_MAGIC);
    body.extend_from_slice(&kdf_nonce);
    body.extend_from_slice(aead_nonce.as_slice());
    body.extend_from_slice(&ciphertext);

    let digest = blake3::hash(&body);
    let blake3_hex = digest.to_hex().to_string();
    body.extend_from_slice(digest.as_bytes());
    Ok((body, blake3_hex))
}

/// Verify BLAKE3 + AEAD tag and decrypt a `TFVS01` envelope strictly in RAM (`Zeroizing<Vec<u8>>`).
pub fn decrypt_envelope_in_ram(
    envelope: &[u8],
    passphrase: &SecretString,
    kdf: SnapshotKdfParams,
) -> AppResult<(Zeroizing<Vec<u8>>, String)> {
    if envelope.len() > MAX_SNAPSHOT_BYTES {
        return Err(AppError::Validation(format!(
            "TFVS01 envelope exceeds maximum allowed size ({MAX_SNAPSHOT_BYTES} bytes)"
        )));
    }
    let min_len = SNAPSHOT_MAGIC.len()
        + SNAPSHOT_SALT_BYTES
        + SNAPSHOT_NONCE_BYTES
        + 16
        + SNAPSHOT_BLAKE3_BYTES;
    if envelope.len() < min_len || &envelope[..6] != SNAPSHOT_MAGIC {
        return Err(AppError::Validation(
            "invalid TFVS01 snapshot header".to_string(),
        ));
    }
    let payload_end = envelope.len() - SNAPSHOT_BLAKE3_BYTES;
    let payload = &envelope[..payload_end];
    let expected_hash = &envelope[payload_end..];
    let computed_hash = blake3::hash(payload);
    if computed_hash.as_bytes() != expected_hash {
        return Err(AppError::Validation(
            "snapshot BLAKE3 integrity digest mismatch (corrupt or tampered file)".to_string(),
        ));
    }

    let mut kdf_nonce = [0_u8; SNAPSHOT_SALT_BYTES];
    kdf_nonce.copy_from_slice(&payload[6..6 + SNAPSHOT_SALT_BYTES]);
    let nonce_start = 6 + SNAPSHOT_SALT_BYTES;
    let aead_nonce = &payload[nonce_start..nonce_start + SNAPSHOT_NONCE_BYTES];
    let ciphertext = &payload[nonce_start + SNAPSHOT_NONCE_BYTES..];

    let key = kdf.derive_key(passphrase, &kdf_nonce)?;
    let cipher = XChaCha20Poly1305::new(key.as_ref().into());
    let compressed = cipher
        .decrypt(XNonce::from_slice(aead_nonce), ciphertext)
        .map_err(|_| {
            AppError::Unauthorized(
                "snapshot AEAD authentication failed (wrong passphrase or tampered ciphertext)"
                    .to_string(),
            )
        })?;
    let plain = zstd::stream::decode_all(compressed.as_slice())
        .map_err(|e| AppError::Validation(format!("zstd decompress failed: {e}")))?;
    Ok((Zeroizing::new(plain), computed_hash.to_hex().to_string()))
}

/// Atomically write an encrypted `.snap.enc` snapshot (`<name>.tmp -> fsync -> rename`), clean any
/// stale `.tmp` files left by abrupt USB removal (`RACE-32`), verify roundtrip integrity, and prune
/// oldest `.snap.enc` files strictly keeping `<= 14`.
pub fn create_encrypted_snapshot(
    raft_bytes: &[u8],
    passphrase: &SecretString,
    target_dir: &Path,
    storage_target: &str,
    kdf: SnapshotKdfParams,
    now: DateTime<Utc>,
) -> AppResult<SnapshotRunRecord> {
    fs::create_dir_all(target_dir)
        .map_err(|e| AppError::Internal(format!("create snapshot dir failed: {e}")))?;
    cleanup_stale_tmp_files(target_dir)?;

    let (envelope, blake3_hex) = encrypt_envelope_in_ram(raft_bytes, passphrase, kdf)?;
    let snapshot_id = Uuid::now_v7();
    let file_name = format!(
        "vault-{}-{}.snap.enc",
        now.format("%Y%m%dT%H%M%SZ"),
        &snapshot_id.simple().to_string()[..8]
    );
    let tmp_path = target_dir.join(format!("{file_name}.tmp"));
    let final_path = target_dir.join(&file_name);

    {
        let mut f = File::create(&tmp_path)
            .map_err(|e| AppError::Internal(format!("create snapshot tmp failed: {e}")))?;
        f.write_all(&envelope)
            .map_err(|e| AppError::Internal(format!("write snapshot tmp failed: {e}")))?;
        f.sync_all()
            .map_err(|e| AppError::Internal(format!("fsync snapshot tmp failed: {e}")))?;
    }
    fs::rename(&tmp_path, &final_path)
        .map_err(|e| AppError::Internal(format!("atomic rename snapshot failed: {e}")))?;

    // Verify immediately without writing plaintext to disk
    let verified_hex = verify_snapshot(&final_path, passphrase, kdf)?;
    if verified_hex != blake3_hex {
        return Err(AppError::Internal(
            "post-write snapshot BLAKE3 verification mismatch".to_string(),
        ));
    }

    let pruned_count = prune_excess_snapshots(target_dir, MAX_RETAINED_SNAPSHOTS)?;

    Ok(SnapshotRunRecord {
        snapshot_id,
        storage_target: storage_target.to_string(),
        file_name,
        size_bytes: envelope.len() as u64,
        blake3_hex,
        cipher_algo: "xchacha20poly1305".to_string(),
        verified_at: Some(now),
        created_at: now,
        pruned_count,
    })
}

/// Strictly validate a `.snap.enc` basename preventing path traversal attacks.
pub fn validate_snapshot_filename(name: &str) -> AppResult<&str> {
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || !name.starts_with("vault-")
        || !name.ends_with(".snap.enc")
    {
        return Err(AppError::Validation(
            "invalid snapshot file name".to_string(),
        ));
    }
    Ok(name)
}

/// Verify an on-disk `.snap.enc` snapshot inside `target_dir` enforcing canonical `Path::ancestors()`
/// root containment against symlinks or traversal.
pub fn verify_snapshot_in_dir(
    target_dir: &Path,
    file_name: &str,
    passphrase: &SecretString,
    kdf: SnapshotKdfParams,
) -> AppResult<String> {
    let clean = validate_snapshot_filename(file_name)?;
    let root_canon = fs::canonicalize(target_dir).map_err(|e| {
        AppError::NotFound(format!(
            "snapshot directory unavailable {}: {e}",
            target_dir.display()
        ))
    })?;
    let candidate = target_dir.join(clean);
    let cand_canon = fs::canonicalize(&candidate)
        .map_err(|e| AppError::NotFound(format!("unable to resolve snapshot {clean}: {e}")))?;
    if !cand_canon.ancestors().any(|a| a == root_canon) {
        return Err(AppError::Validation(
            "snapshot path escapes configured snapshot directory".to_string(),
        ));
    }
    verify_snapshot(&cand_canon, passphrase, kdf)
}

/// Verify an on-disk `.snap.enc` snapshot's BLAKE3 + AEAD tag without staging any plaintext on disk.
pub fn verify_snapshot(
    path: &Path,
    passphrase: &SecretString,
    kdf: SnapshotKdfParams,
) -> AppResult<String> {
    let bytes = fs::read(path).map_err(|e| {
        AppError::NotFound(format!("unable to read snapshot {}: {e}", path.display()))
    })?;
    let (_plain_zeroizing, hex) = decrypt_envelope_in_ram(&bytes, passphrase, kdf)?;
    Ok(hex)
}

/// Encrypt one-time recovery shares (and optional root token as a comment) into a `TFVS01`
/// USB unlock keyfile compatible with [`decrypt_usb_unlock_keyfile`].
pub fn create_encrypted_recovery_kit_in_ram(
    shares: &[SecretString],
    root_token: &SecretString,
    passphrase: &SecretString,
    kdf: SnapshotKdfParams,
) -> AppResult<(Vec<u8>, String)> {
    if shares.len() < 2 {
        return Err(AppError::Validation(
            "at least 2 recovery shares are required to create a recovery kit".to_string(),
        ));
    }
    if passphrase.expose().trim().len() < 8 {
        return Err(AppError::Validation(
            "recovery kit passphrase must be at least 8 characters".to_string(),
        ));
    }
    let mut text = Zeroizing::new(String::new());
    text.push_str("# TrueFill Encrypted Vault Recovery Kit (TFVS01)\n");
    if !root_token.expose().trim().is_empty() {
        text.push_str("# root_token=");
        text.push_str(root_token.expose().trim());
        text.push('\n');
    }
    for share in shares {
        let trimmed = share.expose().trim();
        if !trimmed.is_empty() {
            text.push_str(trimmed);
            text.push('\n');
        }
    }
    encrypt_envelope_in_ram(text.as_bytes(), passphrase, kdf)
}

/// Atomically write an encrypted recovery kit to `usb_dir/truefill-recovery-kit.key.enc` (`RACE-32`).
pub fn write_recovery_kit_to_usb(usb_dir: &Path, kit_bytes: &[u8]) -> AppResult<PathBuf> {
    if !usb_dir.exists() || !usb_dir.is_dir() {
        return Err(AppError::Unavailable(format!(
            "USB Vault directory is not mounted: {}",
            usb_dir.display()
        )));
    }
    let tmp_path = usb_dir.join(format!("{USB_RECOVERY_KIT_FILENAME}.tmp"));
    let final_path = usb_dir.join(USB_RECOVERY_KIT_FILENAME);
    {
        let mut f = File::create(&tmp_path)
            .map_err(|e| AppError::Internal(format!("create recovery kit tmp failed: {e}")))?;
        f.write_all(kit_bytes)
            .map_err(|e| AppError::Internal(format!("write recovery kit tmp failed: {e}")))?;
        f.sync_all()
            .map_err(|e| AppError::Internal(format!("fsync recovery kit tmp failed: {e}")))?;
    }
    fs::rename(&tmp_path, &final_path)
        .map_err(|e| AppError::Internal(format!("atomic rename recovery kit failed: {e}")))?;
    Ok(final_path)
}

/// Inspect USB encrypted Vault mount readiness, snapshot counts, and presence of a keyfile.
#[must_use]
pub fn inspect_usb_mount(usb_dir: &Path) -> UsbVaultStatus {
    let mount_path = usb_dir.display().to_string();
    if !usb_dir.exists() || !usb_dir.is_dir() {
        return UsbVaultStatus {
            mounted: false,
            writable: false,
            mount_path,
            snapshot_count: 0,
            total_bytes: 0,
            keyfile_detected: false,
        };
    }
    let writable = fs::metadata(usb_dir)
        .map(|m| !m.permissions().readonly())
        .unwrap_or(false);
    let mut snapshot_count = 0_usize;
    let mut total_bytes = 0_u64;
    let mut keyfile_detected = false;
    if let Ok(entries) = fs::read_dir(usb_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".snap.enc") {
                snapshot_count += 1;
                if let Ok(meta) = entry.metadata() {
                    total_bytes = total_bytes.saturating_add(meta.len());
                }
            } else if name.ends_with(".key.enc") {
                keyfile_detected = true;
            }
        }
    }
    UsbVaultStatus {
        mounted: true,
        writable,
        mount_path,
        snapshot_count,
        total_bytes,
        keyfile_detected,
    }
}

/// Decrypt an encrypted USB unlock keyfile strictly in RAM returning `Zeroizing` Shamir shares.
pub fn decrypt_usb_unlock_keyfile(
    bytes: &[u8],
    passphrase: &SecretString,
    kdf: SnapshotKdfParams,
) -> AppResult<Vec<SecretString>> {
    if bytes.len() > MAX_KEYFILE_BYTES {
        return Err(AppError::Validation(format!(
            "USB unlock keyfile exceeds maximum allowed size ({MAX_KEYFILE_BYTES} bytes)"
        )));
    }
    let (plain, _hex) = decrypt_envelope_in_ram(bytes, passphrase, kdf)?;
    let text = std::str::from_utf8(&plain)
        .map_err(|_| AppError::Validation("USB unlock keyfile is not valid UTF-8".to_string()))?;
    let shares: Vec<SecretString> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(SecretString::new)
        .collect();
    if shares.len() < 2 {
        return Err(AppError::Validation(
            "USB unlock keyfile must contain at least 2 Shamir shares".to_string(),
        ));
    }
    Ok(shares)
}

/// Remove stale `.snap.enc.tmp` artifacts left behind by an interrupted USB write (`RACE-32`).
pub fn cleanup_stale_tmp_files(target_dir: &Path) -> AppResult<usize> {
    let mut removed = 0;
    let entries = fs::read_dir(target_dir)
        .map_err(|e| AppError::Internal(format!("read snapshot dir failed: {e}")))?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".snap.enc.tmp"))
        {
            let _ = fs::remove_file(&p);
            removed += 1;
        }
    }
    Ok(removed)
}

/// Keep strictly the newest `max_files` `.snap.enc` snapshots in `target_dir`.
pub fn prune_excess_snapshots(target_dir: &Path, max_files: usize) -> AppResult<usize> {
    let mut files: Vec<PathBuf> = fs::read_dir(target_dir)
        .map_err(|e| AppError::Internal(format!("read snapshot dir failed: {e}")))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with(".snap.enc"))
        })
        .collect();
    files.sort();
    let mut pruned = 0;
    while files.len() > max_files {
        let oldest = files.remove(0);
        fs::remove_file(&oldest)
            .map_err(|e| AppError::Internal(format!("prune snapshot failed: {e}")))?;
        pruned += 1;
    }
    Ok(pruned)
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn roundtrip_tamper_wrong_pass_race32_tmp_cleanup_prune_15_to_14_and_usb_keyfile() {
        let dir = std::env::temp_dir().join(format!("tf_snap_test_{}", Uuid::now_v7()));
        fs::create_dir_all(&dir).unwrap();
        let pass = SecretString::new("USB-Vault-Passphrase#2026");
        let wrong = SecretString::new("Wrong-Passphrase#2026");
        let kdf = SnapshotKdfParams::fast_for_tests();
        let payload = b"synthetic-openbao-raft-snapshot-state-payload-000111222333".repeat(64);
        let t0 = Utc::now();

        // 1. Encrypt -> verify -> decrypt byte-exact roundtrip
        let rec = create_encrypted_snapshot(&payload, &pass, &dir, "usb_vault", kdf, t0).unwrap();
        let snap_path = dir.join(&rec.file_name);
        let raw = fs::read(&snap_path).unwrap();
        let (plain, hex) = decrypt_envelope_in_ram(&raw, &pass, kdf).unwrap();
        assert_eq!(plain.as_slice(), payload.as_slice());
        assert_eq!(hex, rec.blake3_hex);

        // 2. Wrong passphrase rejected
        assert!(verify_snapshot(&snap_path, &wrong, kdf).is_err());

        // 3. 1-bit tamper rejected (both BLAKE3 and AEAD)
        let mut tampered = raw.clone();
        tampered[50] ^= 0x01;
        assert!(decrypt_envelope_in_ram(&tampered, &pass, kdf).is_err());

        // 4. RACE-32: interrupted .tmp file is cleaned without touching prior valid snapshot
        let stale_tmp = dir.join("vault-interrupted.snap.enc.tmp");
        fs::write(&stale_tmp, b"partial-usb-pull").unwrap();
        let rec2 = create_encrypted_snapshot(
            &payload,
            &pass,
            &dir,
            "usb_vault",
            kdf,
            t0 + Duration::seconds(1),
        )
        .unwrap();
        assert!(!stale_tmp.exists());
        assert!(snap_path.exists());
        assert!(dir.join(&rec2.file_name).exists());

        // 5. Create 14 more snapshots (total 16 attempts) -> auto-prunes strictly to 14 files!
        for i in 2..16_i64 {
            let _ = create_encrypted_snapshot(
                &payload,
                &pass,
                &dir,
                "usb_vault",
                kdf,
                t0 + Duration::seconds(i),
            )
            .unwrap();
        }
        let remaining: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".snap.enc"))
            .collect();
        assert_eq!(remaining.len(), MAX_RETAINED_SNAPSHOTS);

        // 6. USB unlock keyfile RAM-only decryption + recovery kit roundtrip
        let keyfile_plain = b"share-alpha-11111111\nshare-beta-22222222\n";
        let (kf_env, _) = encrypt_envelope_in_ram(keyfile_plain, &pass, kdf).unwrap();
        let shares = decrypt_usb_unlock_keyfile(&kf_env, &pass, kdf).unwrap();
        assert_eq!(shares.len(), 2);
        assert_eq!(shares[0].expose(), "share-alpha-11111111");
        assert_eq!(shares[1].expose(), "share-beta-22222222");

        // 7. Recovery kit encrypt -> atomic write -> inspect_usb_mount -> decrypt roundtrip
        let (kit_env, _) = create_encrypted_recovery_kit_in_ram(
            &shares,
            &SecretString::new("hvs.root-test"),
            &pass,
            kdf,
        )
        .unwrap();
        write_recovery_kit_to_usb(&dir, &kit_env).unwrap();
        let usb = inspect_usb_mount(&dir);
        assert!(usb.mounted && usb.keyfile_detected);
        assert_eq!(usb.snapshot_count, MAX_RETAINED_SNAPSHOTS);
        let decoded = decrypt_usb_unlock_keyfile(&kit_env, &pass, kdf).unwrap();
        assert_eq!(decoded.len(), 2);
        assert_eq!(decoded[0].expose(), "share-alpha-11111111");

        // 8. Path traversal & oversized payload rejected
        assert!(validate_snapshot_filename("../evil.snap.enc").is_err());
        assert!(validate_snapshot_filename("vault-ok.snap.enc").is_ok());
        assert!(verify_snapshot_in_dir(&dir, "../evil.snap.enc", &pass, kdf).is_err());
        let huge = vec![0_u8; MAX_KEYFILE_BYTES + 1];
        assert!(decrypt_usb_unlock_keyfile(&huge, &pass, kdf).is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
