//! C18 Zero-Overlap Broker Migration Headroom Protocol (`tf-p4-f5-t3`, `FR-C18-07`):
//! Guarantees `used(Old) + cap(New) <= C_global` with `0` excess paise on every tick and fill.

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, Paise};
use thiserror::Error;
use uuid::Uuid;

use crate::cert::ArtifactHashes;
use crate::lifecycle::DeploymentStage;

/// Errors returned by Zero-Overlap Broker Migration validation or state updates.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum MigrationError {
    /// Target broker certificate artifact hashes do not match the source deployment.
    #[error("broker migration artifact hashes mismatch (must be identical 4-tuple)")]
    ArtifactHashMismatch,
    /// Source and destination broker accounts are identical.
    #[error("source and destination broker accounts must differ")]
    SameBrokerAccount,
    /// Global capital cap must be strictly positive.
    #[error("global capital cap C_global must be > 0 paise")]
    InvalidGlobalCap,
    /// Initial used capital on old broker exceeds C_global.
    #[error("initial used capital on source broker exceeds C_global")]
    InitialExposureExceedsCap,
}

/// Active Zero-Overlap Broker Migration state machine (`used(Old) + cap(New) <= C_global`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZeroOverlapMigration {
    /// Migration UUID.
    pub migration_id: Uuid,
    /// Migrating strategy UUID.
    pub strategy_id: Uuid,
    /// Source broker (`DRAIN_ONLY`).
    pub old_broker_id: BrokerId,
    /// Source broker account ID.
    pub old_broker_account_id: String,
    /// Destination broker (initialized at `cap(New) = 0`).
    pub new_broker_id: BrokerId,
    /// Destination broker account ID.
    pub new_broker_account_id: String,
    /// Verified identical 4-tuple artifact hashes across old and new certs.
    pub artifact_hashes: ArtifactHashes,
    /// Immutable C16 global strategy capital ceiling (`C_global`, paise).
    pub c_global_paise: Paise,
    /// Current verified capital still deployed on `Broker Old` (`used(Old)`).
    pub old_used_paise: Paise,
    /// Current unlocked headroom cap on `Broker New` (`cap(New)`).
    pub new_cap_paise: Paise,
    /// Current verified capital deployed on `Broker New` (`used(New) <= cap(New)`).
    pub new_used_paise: Paise,
    /// Source broker stage (`DrainOnly` during migration, `Retired`/`DemotedToShadow` at zero).
    pub old_stage: DeploymentStage,
    /// Destination broker stage (active live stage).
    pub new_stage: DeploymentStage,
}

impl ZeroOverlapMigration {
    /// Start a Zero-Overlap Broker Migration (`FR-C18-07`):
    /// - Asserts identical 4 artifact hashes on old & new certs
    /// - Transitions `Broker Old` immediately to `DRAIN_ONLY`
    /// - Initializes `Broker New` strictly at `dynamic_capital_cap_paise = 0`!
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        migration_id: Uuid,
        strategy_id: Uuid,
        old_broker_id: BrokerId,
        old_broker_account_id: impl Into<String>,
        old_hashes: ArtifactHashes,
        new_broker_id: BrokerId,
        new_broker_account_id: impl Into<String>,
        new_hashes: ArtifactHashes,
        c_global_paise: Paise,
        initial_old_used_paise: Paise,
        new_target_stage: DeploymentStage,
    ) -> Result<Self, MigrationError> {
        let old_acct = old_broker_account_id.into();
        let new_acct = new_broker_account_id.into();
        if old_acct == new_acct {
            return Err(MigrationError::SameBrokerAccount);
        }
        if old_hashes != new_hashes {
            return Err(MigrationError::ArtifactHashMismatch);
        }
        if c_global_paise.0 <= 0 {
            return Err(MigrationError::InvalidGlobalCap);
        }
        if initial_old_used_paise.0 < 0 || initial_old_used_paise.0 > c_global_paise.0 {
            return Err(MigrationError::InitialExposureExceedsCap);
        }

        Ok(Self {
            migration_id,
            strategy_id,
            old_broker_id,
            old_broker_account_id: old_acct,
            new_broker_id,
            new_broker_account_id: new_acct,
            artifact_hashes: old_hashes,
            c_global_paise,
            old_used_paise: initial_old_used_paise,
            new_cap_paise: Paise(0), // Strictly starts at 0 paise!
            new_used_paise: Paise(0),
            old_stage: DeploymentStage::DrainOnly,
            new_stage: new_target_stage,
        })
    }

    /// Record a verified exit fill on `Broker Old` releasing `released_paise` of exposure.
    /// Unlocks strictly `min(released_paise, c_global - old_used - new_cap)` headroom on `Broker New`,
    /// preserving `used(Old) + cap(New) <= C_global` with `0` excess paise.
    pub fn on_old_broker_verified_exit(&mut self, released_paise: i64) -> Paise {
        let effective_release = released_paise.clamp(0, self.old_used_paise.0);
        self.old_used_paise = Paise(self.old_used_paise.0.saturating_sub(effective_release));
        let max_new_cap = self
            .c_global_paise
            .0
            .saturating_sub(self.old_used_paise.0)
            .max(0);
        self.new_cap_paise = Paise(
            self.new_cap_paise
                .0
                .saturating_add(effective_release)
                .min(max_new_cap),
        );
        if self.old_used_paise.0 == 0 {
            // Once Broker Old is completely flat, remaining free capacity up to C_global unlocks.
            self.new_cap_paise = self.c_global_paise;
            self.old_stage = DeploymentStage::DemotedToShadow;
        }
        self.new_cap_paise
    }

    /// Attempt to open exposure on `Broker New`; rejected if `new_used + req > new_cap`.
    pub fn try_open_on_new_broker(&mut self, requested_paise: i64) -> bool {
        if requested_paise <= 0 {
            return false;
        }
        let next = self.new_used_paise.0.saturating_add(requested_paise);
        if next <= self.new_cap_paise.0 {
            self.new_used_paise = Paise(next);
            true
        } else {
            false
        }
    }

    /// Record an exit fill on `Broker New` releasing deployed exposure (keeps `new_cap` intact).
    pub fn on_new_broker_exit(&mut self, released_paise: i64) {
        let eff = released_paise.clamp(0, self.new_used_paise.0);
        self.new_used_paise = Paise(self.new_used_paise.0.saturating_sub(eff));
    }

    /// Check invariant `used(Old) + cap(New) <= C_global` and `used(New) <= cap(New)`.
    #[must_use]
    pub const fn holds_zero_overlap_invariant(&self) -> bool {
        self.old_used_paise.0 >= 0
            && self.new_cap_paise.0 >= 0
            && self.new_used_paise.0 >= 0
            && self.new_used_paise.0 <= self.new_cap_paise.0
            && self.old_used_paise.0.saturating_add(self.new_cap_paise.0) <= self.c_global_paise.0
    }
}
