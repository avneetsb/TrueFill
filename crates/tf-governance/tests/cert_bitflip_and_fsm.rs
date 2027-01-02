#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Exhaustive approval gates crypto tamper (`283 × 8 = 2,264` single-bit flips), 4-artifact hash drift,
//! expiry, `rev_epoch` revocation, `9 × 9 = 81` `DeploymentStage` FSM coverage, and `RiskReducing`
//! exemption proofs (`tf-p2-f6-t5`).

use std::collections::BTreeMap;

use ed25519_dalek::{Signer, SigningKey};
use tf_core::{BrokerId, OrderIntent, Paise};
use tf_governance::cert::{
    ArtifactHashes, CERT_CANONICAL_LEN, CERT_SCHEMA_VERSION_V1, CertError, PromotionCert,
    hash_broker_account_id, hash_utf8_field,
};
use tf_governance::cert_cache::{CertAuthDecision, CertCache, CertDenyReason};
use tf_governance::lifecycle::{ALL_DEPLOYMENT_STAGES, DeploymentStage, can_transition};
use uuid::Uuid;

fn deterministic_test_key() -> SigningKey {
    let seed: [u8; 32] = core::array::from_fn(|i| ((i as u8).wrapping_mul(43)).wrapping_add(19));
    SigningKey::from_bytes(&seed)
}

#[test]
fn exhaustive_2264_single_bit_flips_100pct_rejected_with_p0_tamper() {
    let sk = deterministic_test_key();
    let vk = sk.verifying_key();

    let strat = Uuid::from_u128(0x0194_1234_5678_7000_8000_0000_0000_0001);
    let acct_hash = hash_broker_account_id("dhan-live-01");
    let artifacts = ArtifactHashes {
        strategy_ir_hash: [0x12; 32],
        ml_model_hash: [0x34; 32],
        position_mgmt_hash: [0x56; 32],
        kernel_version_hash: [0x78; 32],
    };
    let issued = 1_798_600_000_000_000_000_i64;
    let expires = issued + 86_400_000_000_000;

    let cert = PromotionCert {
        schema_version: CERT_SCHEMA_VERSION_V1,
        cert_id: Uuid::from_u128(0x0194_abcd_ef01_7000_8000_0000_0000_0099),
        strategy_id: strat,
        broker_id: BrokerId::Dhan,
        broker_account_hash: acct_hash,
        stage: DeploymentStage::FullLive,
        artifacts,
        capital_cap_paise: Paise(100_000_000),
        max_lots: 15,
        issued_at_ns: issued,
        expires_at_ns: expires,
        approved_by_hash: hash_utf8_field(b"actor:", "owner"),
        key_version: 1,
    };
    let raw = cert.canonical_signing_bytes();
    assert_eq!(raw.len(), CERT_CANONICAL_LEN);
    let sig = sk.sign(&raw).to_bytes();

    let mut keys = BTreeMap::new();
    keys.insert(1_u32, vk);
    let mut cache = CertCache::new(keys.clone());

    // Baseline valid cert loads cleanly.
    let ok = cache.load_verified(&raw, &sig);
    assert!(ok.admitted);
    assert!(!ok.emit_p0_tamper);

    // Flip EVERY SINGLE BIT across all 283 bytes (2,264 iterations, including reserved 276..283!).
    let mut total_flips = 0_usize;
    for byte_idx in 0..CERT_CANONICAL_LEN {
        for bit_idx in 0..8_u8 {
            let mut mutated = raw;
            mutated[byte_idx] ^= 1_u8 << bit_idx;
            let mut probe_cache = CertCache::new(keys.clone());
            let outcome = probe_cache.load_verified(&mutated, &sig);
            assert!(
                !outcome.admitted,
                "tampered bit ({byte_idx}, {bit_idx}) MUST NOT be admitted"
            );
            assert!(
                outcome.emit_p0_tamper,
                "tampered bit ({byte_idx}, {bit_idx}) MUST set emit_p0_tamper=true"
            );
            // Bytes 272..276 are key_version -> UnknownVerifyingKey or InvalidEd25519Signature.
            if !(272..276).contains(&byte_idx) {
                assert_eq!(
                    outcome.error,
                    Some(CertError::InvalidEd25519Signature),
                    "expected InvalidEd25519Signature at ({byte_idx}, {bit_idx})"
                );
            }
            total_flips += 1;
        }
    }
    assert_eq!(total_flips, 2_264);

    // 1-bit drift in each of the 4 runtime artifact hashes blocks Opening while allowing RiskReducing!
    let mut drift_cases = [artifacts; 4];
    drift_cases[0].strategy_ir_hash[0] ^= 1;
    drift_cases[1].ml_model_hash[15] ^= 1;
    drift_cases[2].position_mgmt_hash[31] ^= 1;
    drift_cases[3].kernel_version_hash[7] ^= 1;
    for drifted in &drift_cases {
        assert_eq!(
            cache.authorize(
                strat,
                &acct_hash,
                drifted,
                OrderIntent::Opening,
                Paise(10_000_000),
                1,
                issued + 1_000,
            ),
            CertAuthDecision::Deny(CertDenyReason::ArtifactHashDrift)
        );
        assert_eq!(
            cache.authorize(
                strat,
                &acct_hash,
                drifted,
                OrderIntent::RiskReducing,
                Paise(10_000_000),
                1,
                issued + 1_000,
            ),
            CertAuthDecision::AllowRiskReducingOnly
        );
    }

    // Expiry boundary: expires_at_ns <= now_ns rejects Opening, allows RiskReducing.
    assert_eq!(
        cache.authorize(
            strat,
            &acct_hash,
            &artifacts,
            OrderIntent::Opening,
            Paise(10_000_000),
            1,
            expires,
        ),
        CertAuthDecision::Deny(CertDenyReason::CertificateExpired)
    );
    assert_eq!(
        cache.authorize(
            strat,
            &acct_hash,
            &artifacts,
            OrderIntent::EmergencyFlatten,
            Paise(10_000_000),
            1,
            expires + 1_000,
        ),
        CertAuthDecision::AllowRiskReducingOnly
    );

    // Revocation epoch lag & explicit revocation.
    cache.observe_cluster_rev_epoch(10);
    assert_eq!(
        cache.authorize(
            strat,
            &acct_hash,
            &artifacts,
            OrderIntent::Opening,
            Paise(10_000_000),
            1,
            issued + 1_000,
        ),
        CertAuthDecision::Deny(CertDenyReason::StaleRevocationEpoch)
    );
    cache.apply_revocation(cert.cert_id, 10);
    assert_eq!(
        cache.authorize(
            strat,
            &acct_hash,
            &artifacts,
            OrderIntent::Opening,
            Paise(10_000_000),
            1,
            issued + 1_000,
        ),
        CertAuthDecision::Deny(CertDenyReason::MissingCertificate)
    );
    assert_eq!(
        cache.authorize(
            strat,
            &acct_hash,
            &artifacts,
            OrderIntent::RiskReducing,
            Paise(10_000_000),
            1,
            issued + 1_000,
        ),
        CertAuthDecision::AllowRiskReducingOnly
    );
}

#[test]
fn exhaustive_9x9_deployment_stage_fsm_matrix() {
    let mut evaluated = 0_usize;
    for from in ALL_DEPLOYMENT_STAGES {
        for to in ALL_DEPLOYMENT_STAGES {
            evaluated += 1;
            let allowed = can_transition(from, to);
            // Retired is strictly absorbing.
            if from == DeploymentStage::Retired {
                assert!(!allowed, "Retired must never transition to {to:?}");
            }
            // No self-loops.
            if from == to {
                assert!(!allowed, "Self-transition {from:?} -> {to:?} forbidden");
            }
            // Never skip PaperShadow directly to live execution.
            if from == DeploymentStage::PaperShadow
                && matches!(
                    to,
                    DeploymentStage::MicroLive
                        | DeploymentStage::ScaledLive
                        | DeploymentStage::FullLive
                )
            {
                assert!(
                    !allowed,
                    "PaperShadow must go through PendingGate before {to:?}"
                );
            }
            // Every non-retired stage can always emergency-retire.
            if from != DeploymentStage::Retired && to == DeploymentStage::Retired {
                assert!(allowed, "{from:?} must be able to retire");
            }
            // Roundtrip SQL & u8 encoding.
            assert_eq!(DeploymentStage::parse_sql(from.as_sql()), Some(from));
            assert_eq!(DeploymentStage::try_from(from as u8), Ok(from));
        }
    }
    assert_eq!(evaluated, 81);
}
