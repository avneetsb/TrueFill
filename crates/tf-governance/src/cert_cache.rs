//! Approval gates `< 200 ns` zero-allocation in-memory `CertCache` with `verify_strict()` on load/reload
//! and monotonic `tf:governance:rev_epoch` revocation synchronization (`tf-p2-f6-t3`).

use std::collections::{BTreeMap, BTreeSet};

use ed25519_dalek::VerifyingKey;
use serde::{Deserialize, Serialize};
use tf_core::{OrderIntent, Paise};
use uuid::Uuid;

use crate::cert::{
    ArtifactHashes, CERT_CANONICAL_LEN, CERT_SIGNATURE_LEN, CertError, PromotionCert,
    verify_canonical_cert_strict,
};
use crate::lifecycle::DeploymentStage;

/// Outcome of loading/validating a signed certificate into [`CertCache`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertLoadOutcome {
    /// True if certificate passed `verify_strict()` and was admitted into the cache.
    pub admitted: bool,
    /// True if signature or structural verification failed (must emit `P0` tamper alert).
    pub emit_p0_tamper: bool,
    /// Optional rejection error.
    pub error: Option<CertError>,
}

/// Reason a live `Opening` or `ScaleIn` order was denied at Kernel Stage 10a (`CertCache::authorize`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CertDenyReason {
    /// No verified certificate exists for `(strategy_id, broker_account_hash)`.
    MissingCertificate,
    /// Certificate was explicitly revoked (`cert_id` in revocation set).
    RevokedCertificate,
    /// Local `CertCache` revocation epoch lags behind Valkey `tf:governance:rev_epoch`.
    StaleRevocationEpoch,
    /// Certificate expired (`expires_at_ns <= now_ns`).
    CertificateExpired,
    /// Certificate stage does not permit opening new live exposure (e.g. `DrainOnly`/`Retired`).
    StageDisallowsOpening,
    /// Live runtime artifact hashes drifted from cryptographically signed certificate hashes.
    ArtifactHashDrift,
    /// Requested capital exceeds certificate's `capital_cap_paise`.
    CapitalCapExceeded,
    /// Requested lots exceed certificate's `max_lots`.
    MaxLotsExceeded,
    /// Dynamic migration headroom (`dynamic_capital_cap_paise`) is zero (`Broker_New` awaiting `Broker_Old` release).
    MigrationHeadroomZero,
}

/// Zero-allocation authorization decision returned by [`CertCache::authorize`] in `< 200 ns`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CertAuthDecision {
    /// Fully authorized for `Opening`/`ScaleIn` under active verified certificate.
    Allow {
        /// Authorized certificate UUID.
        cert_id: Uuid,
        /// Active deployment stage.
        stage: DeploymentStage,
    },
    /// `OrderIntent::RiskReducing` or `OrderIntent::EmergencyFlatten` is ALWAYS permitted
    /// regardless of cert expiry, revocation, or hash drift (never trap open risk).
    AllowRiskReducingOnly,
    /// `Opening`/`ScaleIn` blocked fail-closed.
    Deny(CertDenyReason),
}

/// Flat verified entry stored in a contiguous sorted vector for `< 200 ns` cache-warm lookup.
#[derive(Clone, Debug)]
struct VerifiedCertEntry {
    key: (Uuid, [u8; 32]),
    cert: PromotionCert,
    dynamic_capital_cap_paise: Paise,
}

/// Pre-verified `< 200 ns` zero-alloc Ed25519 certificate cache pinned to OpenBao verifying keys.
#[derive(Clone, Debug, Default)]
pub struct CertCache {
    verifying_keys: BTreeMap<u32, VerifyingKey>,
    entries: Vec<VerifiedCertEntry>,
    revoked_cert_ids: BTreeSet<Uuid>,
    local_rev_epoch: u64,
    observed_cluster_rev_epoch: u64,
}

impl CertCache {
    /// Create a new empty cache with pinned OpenBao versioned Ed25519 verifying keys.
    #[must_use]
    pub fn new(verifying_keys: BTreeMap<u32, VerifyingKey>) -> Self {
        Self {
            verifying_keys,
            entries: Vec::new(),
            revoked_cert_ids: BTreeSet::new(),
            local_rev_epoch: 0,
            observed_cluster_rev_epoch: 0,
        }
    }

    /// Pin or rotate an OpenBao Ed25519 public verifying key for `key_version`.
    pub fn register_verifying_key(&mut self, key_version: u32, key: VerifyingKey) {
        self.verifying_keys.insert(key_version, key);
    }

    /// Verify a `283 B` canonical payload + `64 B` Ed25519 signature strictly via `verify_strict()`
    /// once on load/reload, inserting into the flat sorted lookup vector on success.
    ///
    /// On ANY verification failure, returns `admitted = false`, `emit_p0_tamper = true`, and
    /// refuses admission.
    pub fn load_verified(
        &mut self,
        canonical_payload: &[u8; CERT_CANONICAL_LEN],
        ed25519_sig: &[u8; CERT_SIGNATURE_LEN],
    ) -> CertLoadOutcome {
        // Parse key_version from canonical offset 272..276 before running verify_strict.
        let key_version = u32::from_be_bytes([
            canonical_payload[272],
            canonical_payload[273],
            canonical_payload[274],
            canonical_payload[275],
        ]);
        let Some(vk) = self.verifying_keys.get(&key_version) else {
            return CertLoadOutcome {
                admitted: false,
                emit_p0_tamper: true,
                error: Some(CertError::UnknownVerifyingKey(key_version)),
            };
        };

        let cert = match verify_canonical_cert_strict(vk, canonical_payload, ed25519_sig) {
            Ok(c) => c,
            Err(err) => {
                return CertLoadOutcome {
                    admitted: false,
                    emit_p0_tamper: true,
                    error: Some(err),
                };
            }
        };

        if self.revoked_cert_ids.contains(&cert.cert_id) {
            return CertLoadOutcome {
                admitted: false,
                emit_p0_tamper: false,
                error: None,
            };
        }

        let key = (cert.strategy_id, cert.broker_account_hash);
        let default_dynamic_cap = cert.capital_cap_paise;
        match self.entries.binary_search_by_key(&key, |e| e.key) {
            Ok(idx) => {
                self.entries[idx].cert = cert;
                self.entries[idx].dynamic_capital_cap_paise = default_dynamic_cap;
            }
            Err(idx) => self.entries.insert(
                idx,
                VerifiedCertEntry {
                    key,
                    cert,
                    dynamic_capital_cap_paise: default_dynamic_cap,
                },
            ),
        }

        CertLoadOutcome {
            admitted: true,
            emit_p0_tamper: false,
            error: None,
        }
    }

    /// Record a certificate revocation and advance `local_rev_epoch` (`tf:governance:rev_epoch`).
    pub fn apply_revocation(&mut self, cert_id: Uuid, new_rev_epoch: u64) {
        self.revoked_cert_ids.insert(cert_id);
        self.entries.retain(|e| e.cert.cert_id != cert_id);
        self.local_rev_epoch = self.local_rev_epoch.max(new_rev_epoch);
        self.observed_cluster_rev_epoch = self.observed_cluster_rev_epoch.max(new_rev_epoch);
    }

    /// Observe latest cluster `tf:governance:rev_epoch` from Valkey (`< 100 ms` propagation check).
    /// If `cluster_epoch > local_rev_epoch`, all `Opening`/`ScaleIn` calls fail closed until sync.
    pub fn observe_cluster_rev_epoch(&mut self, cluster_epoch: u64) {
        self.observed_cluster_rev_epoch = self.observed_cluster_rev_epoch.max(cluster_epoch);
    }

    /// Mark local revocation state synced up to `epoch`.
    pub fn mark_synced_rev_epoch(&mut self, epoch: u64) {
        self.local_rev_epoch = self.local_rev_epoch.max(epoch);
        self.observed_cluster_rev_epoch = self.observed_cluster_rev_epoch.max(epoch);
    }

    /// Update dynamic migration headroom cap (`used(Old) + cap(New) <= C_global`) for a loaded cert.
    /// Returns `true` if a matching verified entry was updated.
    pub fn set_dynamic_capital_cap(
        &mut self,
        strategy_id: Uuid,
        broker_account_hash: &[u8; 32],
        dynamic_cap: Paise,
    ) -> bool {
        let key = (strategy_id, *broker_account_hash);
        if let Ok(idx) = self.entries.binary_search_by_key(&key, |e| e.key) {
            self.entries[idx].dynamic_capital_cap_paise = Paise(dynamic_cap.0.max(0));
            true
        } else {
            false
        }
    }

    /// Hot-path `< 200 ns` zero-allocation certificate authorization gate (Kernel Stage 10a).
    #[inline]
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn authorize(
        &self,
        strategy_id: Uuid,
        broker_account_hash: &[u8; 32],
        runtime_hashes: &ArtifactHashes,
        intent: OrderIntent,
        requested_capital_paise: Paise,
        requested_lots: u32,
        now_ns: i64,
    ) -> CertAuthDecision {
        // Hard safety exemption: RiskReducing & EmergencyFlatten are ALWAYS permitted!
        if !intent.increases_risk() {
            return CertAuthDecision::AllowRiskReducingOnly;
        }

        if self.observed_cluster_rev_epoch > self.local_rev_epoch {
            return CertAuthDecision::Deny(CertDenyReason::StaleRevocationEpoch);
        }

        let key = (strategy_id, *broker_account_hash);
        let Ok(idx) = self.entries.binary_search_by_key(&key, |e| e.key) else {
            return CertAuthDecision::Deny(CertDenyReason::MissingCertificate);
        };
        let entry = &self.entries[idx];
        let cert = &entry.cert;

        if self.revoked_cert_ids.contains(&cert.cert_id) {
            return CertAuthDecision::Deny(CertDenyReason::RevokedCertificate);
        }
        if cert.expires_at_ns <= now_ns {
            return CertAuthDecision::Deny(CertDenyReason::CertificateExpired);
        }
        if !cert.stage.allows_live_opening() {
            return CertAuthDecision::Deny(CertDenyReason::StageDisallowsOpening);
        }
        if &cert.artifacts != runtime_hashes {
            return CertAuthDecision::Deny(CertDenyReason::ArtifactHashDrift);
        }
        // Probation clamps capital & lots to 50%; zero-overlap migration caps via dynamic_capital_cap_paise.
        let (stage_cap, stage_lots) = if cert.stage == DeploymentStage::Probation {
            (
                Paise(cert.capital_cap_paise.0 / 2),
                (cert.max_lots / 2).max(1),
            )
        } else {
            (cert.capital_cap_paise, cert.max_lots)
        };
        let eff_cap = Paise(stage_cap.0.min(entry.dynamic_capital_cap_paise.0));
        if eff_cap.0 <= 0 {
            return CertAuthDecision::Deny(CertDenyReason::MigrationHeadroomZero);
        }
        if requested_capital_paise > eff_cap {
            return CertAuthDecision::Deny(CertDenyReason::CapitalCapExceeded);
        }
        if requested_lots > stage_lots {
            return CertAuthDecision::Deny(CertDenyReason::MaxLotsExceeded);
        }

        CertAuthDecision::Allow {
            cert_id: cert.cert_id,
            stage: cert.stage,
        }
    }

    /// Number of currently loaded verified certificates.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True if no verified certificates are loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cert::{CERT_SCHEMA_VERSION_V1, hash_broker_account_id, hash_utf8_field};
    use ed25519_dalek::{Signer, SigningKey};
    use tf_core::BrokerId;

    fn test_signing_key() -> SigningKey {
        let seed: [u8; 32] = core::array::from_fn(|i| ((i as u8).wrapping_mul(29)).wrapping_add(3));
        SigningKey::from_bytes(&seed)
    }

    #[test]
    fn cert_cache_authorizes_valid_and_enforces_expiry_drift_rev_epoch_and_exits() {
        let sk = test_signing_key();
        let vk = sk.verifying_key();
        let mut keys = BTreeMap::new();
        keys.insert(1_u32, vk);

        let mut cache = CertCache::new(keys);
        let strat = Uuid::from_u128(0x0194_0001_0002_7003_8004_0005_0006_0007);
        let acct_hash = hash_broker_account_id("dhan-live-01");
        let artifacts = ArtifactHashes {
            strategy_ir_hash: [0xA1; 32],
            ml_model_hash: [0xB2; 32],
            position_mgmt_hash: [0xC3; 32],
            kernel_version_hash: [0xD4; 32],
        };
        let issued = 1_798_600_000_000_000_000_i64;
        let expires = issued + 86_400_000_000_000;
        let cert = PromotionCert {
            schema_version: CERT_SCHEMA_VERSION_V1,
            cert_id: Uuid::from_u128(0x0194_9999_0000_7000_8000_0000_0000_0001),
            strategy_id: strat,
            broker_id: BrokerId::Dhan,
            broker_account_hash: acct_hash,
            stage: DeploymentStage::ScaledLive,
            artifacts,
            capital_cap_paise: Paise(75_000_000),
            max_lots: 12,
            issued_at_ns: issued,
            expires_at_ns: expires,
            approved_by_hash: hash_utf8_field(b"actor:", "owner"),
            key_version: 1,
        };
        let raw = cert.canonical_signing_bytes();
        let sig = sk.sign(&raw).to_bytes();

        let load = cache.load_verified(&raw, &sig);
        assert!(load.admitted);
        assert!(!load.emit_p0_tamper);

        // Healthy Opening -> Allow
        assert_eq!(
            cache.authorize(
                strat,
                &acct_hash,
                &artifacts,
                OrderIntent::Opening,
                Paise(50_000_000),
                4,
                issued + 1_000,
            ),
            CertAuthDecision::Allow {
                cert_id: cert.cert_id,
                stage: DeploymentStage::ScaledLive,
            }
        );

        // Expired -> Deny(CertificateExpired), while RiskReducing -> AllowRiskReducingOnly!
        assert_eq!(
            cache.authorize(
                strat,
                &acct_hash,
                &artifacts,
                OrderIntent::Opening,
                Paise(50_000_000),
                4,
                expires,
            ),
            CertAuthDecision::Deny(CertDenyReason::CertificateExpired)
        );
        assert_eq!(
            cache.authorize(
                strat,
                &acct_hash,
                &artifacts,
                OrderIntent::RiskReducing,
                Paise(999_000_000),
                999,
                expires + 1_000,
            ),
            CertAuthDecision::AllowRiskReducingOnly
        );

        // Stale rev_epoch blocks Opening fail-closed until synced.
        cache.observe_cluster_rev_epoch(5);
        assert_eq!(
            cache.authorize(
                strat,
                &acct_hash,
                &artifacts,
                OrderIntent::Opening,
                Paise(50_000_000),
                4,
                issued + 1_000,
            ),
            CertAuthDecision::Deny(CertDenyReason::StaleRevocationEpoch)
        );
        cache.mark_synced_rev_epoch(5);

        // Revocation removes cert immediately.
        cache.apply_revocation(cert.cert_id, 6);
        assert_eq!(
            cache.authorize(
                strat,
                &acct_hash,
                &artifacts,
                OrderIntent::Opening,
                Paise(50_000_000),
                4,
                issued + 1_000,
            ),
            CertAuthDecision::Deny(CertDenyReason::MissingCertificate)
        );
    }

    #[test]
    fn cert_cache_enforces_probation_50pct_clamp_and_migration_headroom_zero() {
        let sk = test_signing_key();
        let vk = sk.verifying_key();
        let mut keys = BTreeMap::new();
        keys.insert(1_u32, vk);
        let mut cache = CertCache::new(keys);

        let strat = Uuid::from_u128(0x0194_2001_0002_7003_8004_0005_0006_0008);
        let acct_hash = hash_broker_account_id("zerodha-eq-01");
        let artifacts = ArtifactHashes {
            strategy_ir_hash: [0x11; 32],
            ml_model_hash: [0x22; 32],
            position_mgmt_hash: [0x33; 32],
            kernel_version_hash: [0x44; 32],
        };
        let issued = 1_798_600_000_000_000_000_i64;
        let expires = issued + 86_400_000_000_000;

        // Probation stage clamps certified capital (100M -> 50M) and lots (10 -> 5).
        let prob_cert = PromotionCert {
            schema_version: CERT_SCHEMA_VERSION_V1,
            cert_id: Uuid::from_u128(0x0194_8888_0000_7000_8000_0000_0000_0002),
            strategy_id: strat,
            broker_id: BrokerId::Zerodha,
            broker_account_hash: acct_hash,
            stage: DeploymentStage::Probation,
            artifacts,
            capital_cap_paise: Paise(100_000_000),
            max_lots: 10,
            issued_at_ns: issued,
            expires_at_ns: expires,
            approved_by_hash: hash_utf8_field(b"actor:", "owner"),
            key_version: 1,
        };
        let raw = prob_cert.canonical_signing_bytes();
        let sig = sk.sign(&raw).to_bytes();
        assert!(cache.load_verified(&raw, &sig).admitted);

        assert_eq!(
            cache.authorize(
                strat,
                &acct_hash,
                &artifacts,
                OrderIntent::Opening,
                Paise(50_000_000),
                5,
                issued + 1_000,
            ),
            CertAuthDecision::Allow {
                cert_id: prob_cert.cert_id,
                stage: DeploymentStage::Probation,
            }
        );
        assert_eq!(
            cache.authorize(
                strat,
                &acct_hash,
                &artifacts,
                OrderIntent::Opening,
                Paise(50_000_001),
                5,
                issued + 1_000,
            ),
            CertAuthDecision::Deny(CertDenyReason::CapitalCapExceeded)
        );
        assert_eq!(
            cache.authorize(
                strat,
                &acct_hash,
                &artifacts,
                OrderIntent::Opening,
                Paise(40_000_000),
                6,
                issued + 1_000,
            ),
            CertAuthDecision::Deny(CertDenyReason::MaxLotsExceeded)
        );

        // Zero-overlap migration: setting dynamic_capital_cap_paise = 0 blocks Opening while RiskReducing stays allowed.
        assert!(cache.set_dynamic_capital_cap(strat, &acct_hash, Paise(0)));
        assert_eq!(
            cache.authorize(
                strat,
                &acct_hash,
                &artifacts,
                OrderIntent::Opening,
                Paise(1_000),
                1,
                issued + 1_000,
            ),
            CertAuthDecision::Deny(CertDenyReason::MigrationHeadroomZero)
        );
        assert_eq!(
            cache.authorize(
                strat,
                &acct_hash,
                &artifacts,
                OrderIntent::RiskReducing,
                Paise(1_000),
                1,
                issued + 1_000,
            ),
            CertAuthDecision::AllowRiskReducingOnly
        );
    }
}
