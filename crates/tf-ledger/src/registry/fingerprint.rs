//! Nine-dimension length-prefixed BLAKE3 `CompositeFingerprintInput` (`"truefill:c14:fp:v1"`,
//! `tf-p3-f3-t3`, `PRE-C14-02` fail-closed on zero snapshot hashes).

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Domain-separation prefix for 9-dimension C14 composite trial fingerprints.
pub const C14_FP_DOMAIN: &[u8] = b"truefill:c14:fp:v1";

/// Errors emitted when computing a C14 9-dimension composite fingerprint.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum FingerprintError {
    /// Fail-closed (`PRE-C14-02`): `dataset_snapshot_hash` was all zeroes.
    #[error("PRE-C14-02 fail-closed: zero dataset_snapshot_hash rejected")]
    ZeroDatasetSnapshotHash,
    /// Fail-closed (`PRE-C14-02`): `rules_snapshot_hash` was all zeroes.
    #[error("PRE-C14-02 fail-closed: zero rules_snapshot_hash rejected")]
    ZeroRulesSnapshotHash,
    /// Empty `kernel_version` string.
    #[error("kernel_version must be non-empty")]
    EmptyKernelVersion,
}

/// All 9 orthogonal dimensions composing a unique C14 trial fingerprint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompositeFingerprintInput {
    /// 1. 7-pass canonical AST hash (`"truefill:c14:ast:v1"`).
    pub canonical_ast_hash: [u8; 32],
    /// 2. RFC 8949 deterministic CBOR bytes of normalized strategy parameters.
    pub normalized_params_cbor: Vec<u8>,
    /// 3. C05 ML model spec digest.
    pub ml_spec_hash: [u8; 32],
    /// 4. C06 Regime profile digest.
    pub regime_spec_hash: [u8; 32],
    /// 5. C07 Position management policy digest.
    pub pos_mgmt_hash: [u8; 32],
    /// 6. C03 RMS & statutory fee schedule digest.
    pub rms_fee_spec_hash: [u8; 32],
    /// 7. C13 Merkle lakehouse dataset snapshot hash (MUST be non-zero).
    pub dataset_snapshot_hash: [u8; 32],
    /// 8. C10 bi-temporal rules snapshot hash (MUST be non-zero).
    pub rules_snapshot_hash: [u8; 32],
    /// 9. C09 kernel semantic/compiled version identifier.
    pub kernel_version: String,
}

fn write_len_prefixed(h: &mut blake3::Hasher, field: &[u8]) {
    let len = u32::try_from(field.len()).unwrap_or(u32::MAX);
    h.update(&len.to_le_bytes());
    h.update(field);
}

/// Compute the deterministic 32-byte BLAKE3 composite fingerprint across all 9 dimensions.
pub fn compute_composite_fingerprint(
    input: &CompositeFingerprintInput,
) -> Result<[u8; 32], FingerprintError> {
    if input.dataset_snapshot_hash == [0u8; 32] {
        return Err(FingerprintError::ZeroDatasetSnapshotHash);
    }
    if input.rules_snapshot_hash == [0u8; 32] {
        return Err(FingerprintError::ZeroRulesSnapshotHash);
    }
    if input.kernel_version.trim().is_empty() {
        return Err(FingerprintError::EmptyKernelVersion);
    }

    let mut h = blake3::Hasher::new();
    h.update(C14_FP_DOMAIN);
    write_len_prefixed(&mut h, &input.canonical_ast_hash);
    write_len_prefixed(&mut h, &input.normalized_params_cbor);
    write_len_prefixed(&mut h, &input.ml_spec_hash);
    write_len_prefixed(&mut h, &input.regime_spec_hash);
    write_len_prefixed(&mut h, &input.pos_mgmt_hash);
    write_len_prefixed(&mut h, &input.rms_fee_spec_hash);
    write_len_prefixed(&mut h, &input.dataset_snapshot_hash);
    write_len_prefixed(&mut h, &input.rules_snapshot_hash);
    write_len_prefixed(&mut h, input.kernel_version.as_bytes());
    Ok(*h.finalize().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input() -> CompositeFingerprintInput {
        CompositeFingerprintInput {
            canonical_ast_hash: [1u8; 32],
            normalized_params_cbor: vec![0xA1, 0x61, 0x77, 0x14],
            ml_spec_hash: [2u8; 32],
            regime_spec_hash: [3u8; 32],
            pos_mgmt_hash: [4u8; 32],
            rms_fee_spec_hash: [5u8; 32],
            dataset_snapshot_hash: [6u8; 32],
            rules_snapshot_hash: [7u8; 32],
            kernel_version: "tf-kernel-0.1.0".to_string(),
        }
    }

    #[test]
    fn nine_dimension_fingerprint_is_deterministic_sensitive_and_fails_closed_on_zero_hashes() {
        let base = sample_input();
        let fp1 = compute_composite_fingerprint(&base).expect("fp1");
        let fp2 = compute_composite_fingerprint(&base).expect("fp2");
        assert_eq!(fp1, fp2);

        let mut mod_kernel = base.clone();
        mod_kernel.kernel_version = "tf-kernel-0.1.1".to_string();
        assert_ne!(
            fp1,
            compute_composite_fingerprint(&mod_kernel).expect("fp3")
        );

        let mut zero_ds = base.clone();
        zero_ds.dataset_snapshot_hash = [0u8; 32];
        assert_eq!(
            compute_composite_fingerprint(&zero_ds),
            Err(FingerprintError::ZeroDatasetSnapshotHash)
        );

        let mut zero_rules = base;
        zero_rules.rules_snapshot_hash = [0u8; 32];
        assert_eq!(
            compute_composite_fingerprint(&zero_rules),
            Err(FingerprintError::ZeroRulesSnapshotHash)
        );
    }
}
