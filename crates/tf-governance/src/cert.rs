//! C18 exact 283-byte big-endian `TRUEFILL-CERT-V1` canonical encoding and Ed25519 verification
//! (`tf-p2-f6-t2`, `FR-C18-04`, `PRE-C18-04`).
//!
//! Exact byte layout (`283` bytes total):
//! - `0..16`:   domain separator `b"TRUEFILL-CERT-V1"`
//! - `16..18`:  `schema_version: u16` (`1`)
//! - `18..34`:  `cert_id: [u8; 16]` (UUID)
//! - `34..50`:  `strategy_id: [u8; 16]` (UUID)
//! - `50`:      `broker_id: u8` (`1=Dhan`, `2=Zerodha`, `3=Fyers`, `255=Sim`)
//! - `51..83`:  `broker_account_hash: [u8; 32]` (`BLAKE3(broker_account_id)`)
//! - `83`:      `stage: u8` (`DeploymentStage as u8`)
//! - `84..116`: `strategy_ir_hash: [u8; 32]`
//! - `116..148`:`ml_model_hash: [u8; 32]`
//! - `148..180`:`position_mgmt_hash: [u8; 32]`
//! - `180..212`:`kernel_version_hash: [u8; 32]`
//! - `212..220`:`capital_cap_paise: i64`
//! - `220..224`:`max_lots: u32`
//! - `224..232`:`issued_at_ns: i64`
//! - `232..240`:`expires_at_ns: i64`
//! - `240..272`:`approved_by_hash: [u8; 32]`
//! - `272..276`:`key_version: u32`
//! - `276..283`:`reserved: [u8; 7]` (strictly zeroed)

use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, Paise};
use thiserror::Error;
use uuid::Uuid;

use crate::lifecycle::DeploymentStage;

/// Exact frozen canonical payload byte length (`283 B`).
pub const CERT_CANONICAL_LEN: usize = 283;
/// Exact Ed25519 signature byte length (`64 B`).
pub const CERT_SIGNATURE_LEN: usize = 64;
/// Frozen 16-byte domain separator prefix (`0..16`).
pub const CERT_DOMAIN_PREFIX: &[u8; 16] = b"TRUEFILL-CERT-V1";
/// Frozen canonical schema version (`1`).
pub const CERT_SCHEMA_VERSION_V1: u16 = 1;

/// Four cryptographic artifact hashes bound into every live [`PromotionCert`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ArtifactHashes {
    /// BLAKE3 digest of canonical strategy IR / AST.
    pub strategy_ir_hash: [u8; 32],
    /// BLAKE3 digest of compiled ML model weights (or zeroed if rules-only).
    pub ml_model_hash: [u8; 32],
    /// BLAKE3 digest of C07 position management configuration.
    pub position_mgmt_hash: [u8; 32],
    /// BLAKE3 digest of deterministic C09 kernel build version.
    pub kernel_version_hash: [u8; 32],
}

/// Unsigned canonical C18 promotion certificate payload (`283 B`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotionCert {
    /// Canonical schema version (`1`).
    pub schema_version: u16,
    /// Unique certificate UUIDv7.
    pub cert_id: Uuid,
    /// Target strategy UUID.
    pub strategy_id: Uuid,
    /// Segment-locked broker venue.
    pub broker_id: BrokerId,
    /// `BLAKE3(broker_account_id)` binding the permit to one account.
    pub broker_account_hash: [u8; 32],
    /// Authorized live deployment stage.
    pub stage: DeploymentStage,
    /// Four pinned runtime artifact hashes.
    pub artifacts: ArtifactHashes,
    /// Maximum authorized capital allocation in paise.
    pub capital_cap_paise: Paise,
    /// Maximum authorized contract lots per order/position.
    pub max_lots: u32,
    /// Issuance UTC timestamp in nanoseconds.
    pub issued_at_ns: i64,
    /// Expiry UTC timestamp in nanoseconds (`must be > issued_at_ns`).
    pub expires_at_ns: i64,
    /// `BLAKE3(approved_by_actor)` digest.
    pub approved_by_hash: [u8; 32],
    /// OpenBao Transit Ed25519 signing key version (`>= 1`).
    pub key_version: u32,
}

/// Signed C18 certificate pairing [`PromotionCert`] with its `64 B` Ed25519 signature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedPromotionCert {
    /// Canonical payload.
    pub cert: PromotionCert,
    /// Exact 283-byte canonical wire payload signed by OpenBao Transit.
    pub canonical_payload: [u8; CERT_CANONICAL_LEN],
    /// Non-malleable 64-byte Ed25519 signature.
    pub ed25519_sig: [u8; CERT_SIGNATURE_LEN],
}

/// Errors produced when decoding or verifying a [`PromotionCert`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum CertError {
    /// Prefix bytes `0..16` did not equal `TRUEFILL-CERT-V1`.
    #[error("invalid cert domain prefix")]
    InvalidDomainPrefix,
    /// Unsupported schema version (`!= 1`).
    #[error("unsupported cert schema version {0}")]
    UnsupportedSchemaVersion(u16),
    /// Invalid broker wire byte.
    #[error("invalid broker_id byte {0}")]
    InvalidBrokerId(u8),
    /// Invalid deployment stage wire byte.
    #[error("invalid deployment stage byte {0}")]
    InvalidStage(u8),
    /// Non-zero reserved trailing bytes (`276..283`).
    #[error("reserved cert bytes 276..283 must be zero")]
    NonZeroReservedBytes,
    /// Public verifying key bytes invalid or unknown `key_version`.
    #[error("unknown or invalid verifying key for key_version {0}")]
    UnknownVerifyingKey(u32),
    /// Strict Ed25519 signature verification failed (tampered payload or sig).
    #[error("Ed25519 verify_strict failed (possible tampering)")]
    InvalidEd25519Signature,
}

/// Hash a broker account ID or operator actor ID into a canonical 32-byte BLAKE3 digest.
#[must_use]
pub fn hash_utf8_field(domain: &[u8], value: &str) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(domain);
    h.update(value.as_bytes());
    *h.finalize().as_bytes()
}

/// Canonical `BLAKE3(broker_account_id)` helper matching C18 byte offsets `51..83`.
#[must_use]
pub fn hash_broker_account_id(broker_account_id: &str) -> [u8; 32] {
    *blake3::hash(broker_account_id.as_bytes()).as_bytes()
}

impl PromotionCert {
    /// Encode this certificate into the exact frozen `283`-byte big-endian signing payload.
    #[must_use]
    pub fn canonical_signing_bytes(&self) -> [u8; CERT_CANONICAL_LEN] {
        let mut buf = [0u8; CERT_CANONICAL_LEN];
        buf[0..16].copy_from_slice(CERT_DOMAIN_PREFIX);
        buf[16..18].copy_from_slice(&self.schema_version.to_be_bytes());
        buf[18..34].copy_from_slice(self.cert_id.as_bytes());
        buf[34..50].copy_from_slice(self.strategy_id.as_bytes());
        buf[50] = self.broker_id as u8;
        buf[51..83].copy_from_slice(&self.broker_account_hash);
        buf[83] = self.stage as u8;
        buf[84..116].copy_from_slice(&self.artifacts.strategy_ir_hash);
        buf[116..148].copy_from_slice(&self.artifacts.ml_model_hash);
        buf[148..180].copy_from_slice(&self.artifacts.position_mgmt_hash);
        buf[180..212].copy_from_slice(&self.artifacts.kernel_version_hash);
        buf[212..220].copy_from_slice(&self.capital_cap_paise.0.to_be_bytes());
        buf[220..224].copy_from_slice(&self.max_lots.to_be_bytes());
        buf[224..232].copy_from_slice(&self.issued_at_ns.to_be_bytes());
        buf[232..240].copy_from_slice(&self.expires_at_ns.to_be_bytes());
        buf[240..272].copy_from_slice(&self.approved_by_hash);
        buf[272..276].copy_from_slice(&self.key_version.to_be_bytes());
        // Bytes 276..283 remain strictly zeroed.
        buf
    }

    /// Decode a `283`-byte canonical big-endian payload back into [`PromotionCert`].
    pub fn from_canonical_bytes(buf: &[u8; CERT_CANONICAL_LEN]) -> Result<Self, CertError> {
        if &buf[0..16] != CERT_DOMAIN_PREFIX {
            return Err(CertError::InvalidDomainPrefix);
        }
        let schema_version = u16::from_be_bytes([buf[16], buf[17]]);
        if schema_version != CERT_SCHEMA_VERSION_V1 {
            return Err(CertError::UnsupportedSchemaVersion(schema_version));
        }
        if buf[276..283].iter().any(|&b| b != 0) {
            return Err(CertError::NonZeroReservedBytes);
        }

        let mut cert_id_b = [0u8; 16];
        cert_id_b.copy_from_slice(&buf[18..34]);
        let mut strat_id_b = [0u8; 16];
        strat_id_b.copy_from_slice(&buf[34..50]);

        let broker_id =
            BrokerId::try_from(buf[50]).map_err(|_| CertError::InvalidBrokerId(buf[50]))?;
        let stage =
            DeploymentStage::try_from(buf[83]).map_err(|_| CertError::InvalidStage(buf[83]))?;

        let mut broker_account_hash = [0u8; 32];
        broker_account_hash.copy_from_slice(&buf[51..83]);
        let mut strategy_ir_hash = [0u8; 32];
        strategy_ir_hash.copy_from_slice(&buf[84..116]);
        let mut ml_model_hash = [0u8; 32];
        ml_model_hash.copy_from_slice(&buf[116..148]);
        let mut position_mgmt_hash = [0u8; 32];
        position_mgmt_hash.copy_from_slice(&buf[148..180]);
        let mut kernel_version_hash = [0u8; 32];
        kernel_version_hash.copy_from_slice(&buf[180..212]);

        let capital_cap_paise = Paise(i64::from_be_bytes([
            buf[212], buf[213], buf[214], buf[215], buf[216], buf[217], buf[218], buf[219],
        ]));
        let max_lots = u32::from_be_bytes([buf[220], buf[221], buf[222], buf[223]]);
        let issued_at_ns = i64::from_be_bytes([
            buf[224], buf[225], buf[226], buf[227], buf[228], buf[229], buf[230], buf[231],
        ]);
        let expires_at_ns = i64::from_be_bytes([
            buf[232], buf[233], buf[234], buf[235], buf[236], buf[237], buf[238], buf[239],
        ]);

        let mut approved_by_hash = [0u8; 32];
        approved_by_hash.copy_from_slice(&buf[240..272]);
        let key_version = u32::from_be_bytes([buf[272], buf[273], buf[274], buf[275]]);

        Ok(Self {
            schema_version,
            cert_id: Uuid::from_bytes(cert_id_b),
            strategy_id: Uuid::from_bytes(strat_id_b),
            broker_id,
            broker_account_hash,
            stage,
            artifacts: ArtifactHashes {
                strategy_ir_hash,
                ml_model_hash,
                position_mgmt_hash,
                kernel_version_hash,
            },
            capital_cap_paise,
            max_lots,
            issued_at_ns,
            expires_at_ns,
            approved_by_hash,
            key_version,
        })
    }
}

/// Verify an Ed25519 signature strictly (`verify_strict`, non-malleable) over the exact 283-byte
/// canonical payload.
pub fn verify_canonical_cert_strict(
    verifying_key: &VerifyingKey,
    canonical_payload: &[u8; CERT_CANONICAL_LEN],
    ed25519_sig: &[u8; CERT_SIGNATURE_LEN],
) -> Result<PromotionCert, CertError> {
    let sig = Signature::from_bytes(ed25519_sig);
    verifying_key
        .verify_strict(canonical_payload, &sig)
        .map_err(|_| CertError::InvalidEd25519Signature)?;
    PromotionCert::from_canonical_bytes(canonical_payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn canonical_283_byte_layout_roundtrips_and_verifies_strict() {
        let cert = PromotionCert {
            schema_version: CERT_SCHEMA_VERSION_V1,
            cert_id: Uuid::from_u128(0x0194_1111_2222_7333_8444_5555_6666_7777),
            strategy_id: Uuid::from_u128(0x0194_aaaa_bbbb_7ccc_8ddd_eeee_ffff_0001),
            broker_id: BrokerId::Dhan,
            broker_account_hash: hash_broker_account_id("dhan-live-01"),
            stage: DeploymentStage::MicroLive,
            artifacts: ArtifactHashes {
                strategy_ir_hash: [0x11; 32],
                ml_model_hash: [0x22; 32],
                position_mgmt_hash: [0x33; 32],
                kernel_version_hash: [0x44; 32],
            },
            capital_cap_paise: Paise(50_000_000),
            max_lots: 10,
            issued_at_ns: 1_798_600_000_000_000_000,
            expires_at_ns: 1_801_192_000_000_000_000,
            approved_by_hash: hash_utf8_field(b"actor:", "owner"),
            key_version: 1,
        };

        let bytes = cert.canonical_signing_bytes();
        assert_eq!(bytes.len(), 283);
        assert_eq!(&bytes[0..16], b"TRUEFILL-CERT-V1");
        assert_eq!(bytes[50], 1);
        assert_eq!(&bytes[276..283], &[0u8; 7]);

        let decoded = PromotionCert::from_canonical_bytes(&bytes).expect("decode 283B");
        assert_eq!(decoded, cert);

        // Dynamically derived deterministic test signing key.
        let seed: [u8; 32] = core::array::from_fn(|i| ((i as u8).wrapping_mul(17)).wrapping_add(5));
        let sk = SigningKey::from_bytes(&seed);
        let vk = sk.verifying_key();
        let sig = sk.sign(&bytes).to_bytes();

        let verified = verify_canonical_cert_strict(&vk, &bytes, &sig).expect("verify_strict");
        assert_eq!(verified, cert);

        // Tampering byte 282 (reserved byte) fails verify_strict immediately.
        let mut tampered = bytes;
        tampered[282] ^= 1;
        assert_eq!(
            verify_canonical_cert_strict(&vk, &tampered, &sig),
            Err(CertError::InvalidEd25519Signature)
        );
    }
}
