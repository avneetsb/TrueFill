//! C21 Multi-Entity / Family PAN Partitioning (`tf-p4-f10-t8`, former `RFC-C21-01`).
//!
//! Stores strictly masked PAN labels + SHA-256 hashes + OpenBao secret-ref keys (never raw PANs
//! in logs, structs, or unencrypted exports; `SCRUB-08`). Default single-operator installations
//! operate transparently under `PRIMARY`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

use crate::math::TaxRegime;

/// Default entity identifier for single-operator installations.
pub const DEFAULT_ENTITY_CODE: &str = "PRIMARY";

/// Statutory Indian taxpayer entity classification (`m0019` `tax_entities.entity_type`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EntityType {
    /// Resident or NRI Individual PAN.
    Individual,
    /// Hindu Undivided Family PAN.
    Huf,
}

/// Errors raised when registering or resolving PAN tax entities.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum EntityPartitionError {
    /// PAN failed Indian 10-character format (`^[A-Z]{5}[0-9]{4}[A-Z]$`).
    #[error("invalid Indian PAN format (raw PAN redacted)")]
    InvalidPanFormat,
    /// Duplicate PAN hash or entity code registered.
    #[error("duplicate tax entity registration for code '{0}'")]
    DuplicateEntity(String),
    /// Unknown entity partition requested.
    #[error("unknown tax entity partition '{0}'")]
    UnknownEntity(String),
    /// OpenBao secret reference must be scoped under `secret/truefill/c21/`.
    #[error("invalid OpenBao secret ref '{0}'; must start with 'secret/truefill/c21/'")]
    InvalidOpenBaoRef(String),
}

/// Scrubbed PAN tax entity profile persisted in `tax_entities` (zero raw PAN retained).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaxEntityProfile {
    /// Canonical UUID primary key (`m0019` `pan_entity_id`).
    pub pan_entity_id: Uuid,
    /// Human-readable partition code (`PRIMARY`, `SPOUSE`, `HUF_01`, ...).
    pub entity_code: String,
    /// Display label for UI & CA pack headers.
    pub display_label: String,
    /// Masked PAN safe for UI and ZIP filenames (e.g. `"ABCDE****F"`).
    pub masked_pan: String,
    /// Deterministic SHA-256 digest of uppercase canonical PAN (32 bytes).
    pub pan_hash: [u8; 32],
    /// OpenBao KVv2 secret reference storing the encrypted raw PAN (never stored in Postgres/logs).
    pub openbao_secret_ref: String,
    /// Taxpayer category (`INDIVIDUAL` or `HUF`).
    pub entity_type: EntityType,
    /// Default income-tax regime (`NEW_115BAC` or `OLD`).
    pub default_tax_regime: TaxRegime,
}

impl TaxEntityProfile {
    /// Validates an Indian 10-character PAN, hashes + masks it, and discards the raw string.
    ///
    /// # Errors
    /// Returns [`EntityPartitionError::InvalidPanFormat`] or [`EntityPartitionError::InvalidOpenBaoRef`].
    #[allow(clippy::too_many_arguments)]
    pub fn from_raw_pan(
        pan_entity_id: Uuid,
        entity_code: impl Into<String>,
        display_label: impl Into<String>,
        raw_pan: &str,
        openbao_secret_ref: impl Into<String>,
        entity_type: EntityType,
        default_tax_regime: TaxRegime,
    ) -> Result<Self, EntityPartitionError> {
        let canonical = raw_pan.trim().to_ascii_uppercase();
        if !is_valid_indian_pan(&canonical) {
            return Err(EntityPartitionError::InvalidPanFormat);
        }
        let secret_ref = openbao_secret_ref.into();
        if !secret_ref.starts_with("secret/truefill/c21/") {
            return Err(EntityPartitionError::InvalidOpenBaoRef(secret_ref));
        }
        let mut hasher = Sha256::new();
        hasher.update(canonical.as_bytes());
        let pan_hash: [u8; 32] = hasher.finalize().into();
        let masked_pan = mask_pan(&canonical);
        Ok(Self {
            pan_entity_id,
            entity_code: entity_code.into(),
            display_label: display_label.into(),
            masked_pan,
            pan_hash,
            openbao_secret_ref: secret_ref,
            entity_type,
            default_tax_regime,
        })
    }

    /// Creates the default `PRIMARY` single-operator partition deterministically.
    ///
    /// # Errors
    /// Propagates validation errors if `raw_pan` is invalid.
    pub fn primary_default(raw_pan: &str) -> Result<Self, EntityPartitionError> {
        Self::from_raw_pan(
            Uuid::from_u128(0x0195_0000_0000_7000_8000_0000_0000_0001),
            DEFAULT_ENTITY_CODE,
            "Primary Individual",
            raw_pan,
            "secret/truefill/c21/primary_pan",
            EntityType::Individual,
            TaxRegime::New115bac,
        )
    }
}

/// Validates standard 10-character Indian PAN (`5` uppercase letters + `4` digits + `1` uppercase letter).
#[must_use]
pub fn is_valid_indian_pan(pan: &str) -> bool {
    let b = pan.as_bytes();
    b.len() == 10
        && b[0..5].iter().all(u8::is_ascii_uppercase)
        && b[5..9].iter().all(u8::is_ascii_digit)
        && b[9].is_ascii_uppercase()
}

/// Produces a `SCRUB-08`-safe masked PAN (`"ABCDE****F"`).
#[must_use]
pub fn mask_pan(pan: &str) -> String {
    if pan.len() != 10 {
        return "**********".to_owned();
    }
    format!("{}****{}", &pan[..5], &pan[9..])
}

/// Deterministic registry of PAN partitions enforcing strict cross-entity isolation.
#[derive(Clone, Debug, Default)]
pub struct TaxEntityRegistry {
    by_code: BTreeMap<String, TaxEntityProfile>,
    by_id: BTreeMap<Uuid, String>,
    pan_hashes: BTreeMap<[u8; 32], Uuid>,
}

impl TaxEntityRegistry {
    /// Creates an empty multi-entity registry.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            by_code: BTreeMap::new(),
            by_id: BTreeMap::new(),
            pan_hashes: BTreeMap::new(),
        }
    }

    /// Registers a scrubbed entity profile, rejecting duplicate codes or duplicate PAN hashes.
    ///
    /// # Errors
    /// Returns [`EntityPartitionError::DuplicateEntity`] on duplicate code or PAN hash.
    pub fn register(&mut self, profile: TaxEntityProfile) -> Result<(), EntityPartitionError> {
        if self.by_code.contains_key(&profile.entity_code)
            || self.pan_hashes.contains_key(&profile.pan_hash)
            || self.by_id.contains_key(&profile.pan_entity_id)
        {
            return Err(EntityPartitionError::DuplicateEntity(profile.entity_code));
        }
        self.pan_hashes
            .insert(profile.pan_hash, profile.pan_entity_id);
        self.by_id
            .insert(profile.pan_entity_id, profile.entity_code.clone());
        self.by_code.insert(profile.entity_code.clone(), profile);
        Ok(())
    }

    /// Resolves an entity by human code (`"PRIMARY"`, `"HUF_01"`, ...).
    ///
    /// # Errors
    /// Returns [`EntityPartitionError::UnknownEntity`] when not registered.
    pub fn get_by_code(&self, code: &str) -> Result<&TaxEntityProfile, EntityPartitionError> {
        self.by_code
            .get(code)
            .ok_or_else(|| EntityPartitionError::UnknownEntity(code.to_owned()))
    }

    /// Resolves an entity by `pan_entity_id`.
    #[must_use]
    pub fn get_by_id(&self, id: Uuid) -> Option<&TaxEntityProfile> {
        self.by_id.get(&id).and_then(|c| self.by_code.get(c))
    }

    /// Lists all registered entity profiles in deterministic code order.
    #[must_use]
    pub fn list(&self) -> Vec<&TaxEntityProfile> {
        self.by_code.values().collect()
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::fifo::{
        BrokerSegment, FifoEngine, LiveFillInput, LiveFillOnly, TaxBrokerId, TaxSide,
    };
    use crate::grandfather_112a::{
        CapitalGainsCalculator, TaxRuleWindow, compute_fy_capital_gains,
    };

    #[test]
    fn multi_entity_family_pan_strict_isolation_and_zero_raw_pan_leaks() {
        let mut reg = TaxEntityRegistry::new();
        let raw_pan_a = "ABCDE1234F";
        let raw_pan_b = "PQRST5678Z";

        let primary = TaxEntityProfile::primary_default(raw_pan_a).unwrap();
        let huf = TaxEntityProfile::from_raw_pan(
            Uuid::from_u128(2),
            "HUF_FAMILY",
            "Family HUF",
            raw_pan_b,
            "secret/truefill/c21/huf_pan",
            EntityType::Huf,
            TaxRegime::Old,
        )
        .unwrap();

        // Zero raw PAN ever serialized or logged in profile debug/JSON.
        let serialized = serde_json::to_string(&primary).unwrap();
        assert!(!serialized.contains(raw_pan_a));
        assert!(serialized.contains("ABCDE****F"));
        assert!(serialized.contains("secret/truefill/c21/primary_pan"));
        assert_eq!(primary.entity_code, DEFAULT_ENTITY_CODE);

        reg.register(primary.clone()).unwrap();
        reg.register(huf.clone()).unwrap();
        assert!(reg.register(primary.clone()).is_err());

        // Entity A buys 100 shares of RELIANCE; Entity B tries to sell 50 shares of RELIANCE.
        // Cross-PAN lot sharing MUST be impossible: Entity B flags MISSING_OPENING_LOT while
        // Entity A's 100-share lot remains untouched!
        let mut engine = FifoEngine::new();
        let buy_a = LiveFillOnly::try_new(LiveFillInput {
            tax_fill_id: Uuid::from_u128(10),
            fill_seq: 1,
            pan_entity_id: primary.pan_entity_id,
            mode: "LIVE".to_owned(),
            is_virtual_netting: false,
            broker_id: TaxBrokerId::Zerodha,
            segment: BrokerSegment::EqDelivery,
            instrument_id: "RELIANCE".to_owned(),
            isin: Some("INE002A01018".to_owned()),
            side: TaxSide::Buy,
            qty: 100,
            price_1e4: 10_000_000, // ₹1,000.00
            transfer_exp_excl_stt_paise: 0,
            stt_paise: 10_000,
            trade_date_ist: NaiveDate::from_ymd_opt(2023, 1, 10).unwrap(),
            trade_ts_utc_secs: 1_673_328_000,
            fmv_2018_01_31_1e4: None,
        })
        .unwrap();
        engine.apply_fill(&buy_a).unwrap();

        let sell_b = LiveFillOnly::try_new(LiveFillInput {
            tax_fill_id: Uuid::from_u128(11),
            fill_seq: 2,
            pan_entity_id: huf.pan_entity_id,
            mode: "LIVE".to_owned(),
            is_virtual_netting: false,
            broker_id: TaxBrokerId::Dhan,
            segment: BrokerSegment::EqDelivery,
            instrument_id: "RELIANCE".to_owned(),
            isin: Some("INE002A01018".to_owned()),
            side: TaxSide::Sell,
            qty: 50,
            price_1e4: 25_000_000, // ₹2,500.00
            transfer_exp_excl_stt_paise: 0,
            stt_paise: 12_500,
            trade_date_ist: NaiveDate::from_ymd_opt(2024, 9, 10).unwrap(),
            trade_ts_utc_secs: 1_725_960_000,
            fmv_2018_01_31_1e4: None,
        })
        .unwrap();
        let outcome = engine.apply_fill(&sell_b).unwrap();
        assert!(outcome.disposals.is_empty());
        assert_eq!(outcome.missing_opening_lots.len(), 1);
        assert_eq!(outcome.missing_opening_lots[0].shortfall_qty, 50);
        assert_eq!(
            engine.open_qty(primary.pan_entity_id, "INE002A01018"),
            100,
            "Entity A lots must remain completely isolated from Entity B sell"
        );

        // Separate ₹1,25,000 Sec 112A LTCG exemption per PAN per FY!
        let buy_b = LiveFillOnly::try_new(LiveFillInput {
            tax_fill_id: Uuid::from_u128(12),
            fill_seq: 3,
            pan_entity_id: huf.pan_entity_id,
            mode: "LIVE".to_owned(),
            is_virtual_netting: false,
            broker_id: TaxBrokerId::Dhan,
            segment: BrokerSegment::EqDelivery,
            instrument_id: "TCS".to_owned(),
            isin: Some("INE467B01029".to_owned()),
            side: TaxSide::Buy,
            qty: 100,
            price_1e4: 10_000_000,
            transfer_exp_excl_stt_paise: 0,
            stt_paise: 0,
            trade_date_ist: NaiveDate::from_ymd_opt(2023, 1, 10).unwrap(),
            trade_ts_utc_secs: 1_673_328_000,
            fmv_2018_01_31_1e4: None,
        })
        .unwrap();
        let sell_a_ltcg = LiveFillOnly::try_new(LiveFillInput {
            tax_fill_id: Uuid::from_u128(13),
            fill_seq: 4,
            pan_entity_id: primary.pan_entity_id,
            mode: "LIVE".to_owned(),
            is_virtual_netting: false,
            broker_id: TaxBrokerId::Dhan,
            segment: BrokerSegment::EqDelivery,
            instrument_id: "RELIANCE".to_owned(),
            isin: Some("INE002A01018".to_owned()),
            side: TaxSide::Sell,
            qty: 100,
            price_1e4: 22_000_000, // ₹1,20,000 gain (< ₹1,25,000 exemption)
            transfer_exp_excl_stt_paise: 0,
            stt_paise: 0,
            trade_date_ist: NaiveDate::from_ymd_opt(2024, 9, 15).unwrap(),
            trade_ts_utc_secs: 1_726_392_000,
            fmv_2018_01_31_1e4: None,
        })
        .unwrap();
        let sell_b_ltcg = LiveFillOnly::try_new(LiveFillInput {
            tax_fill_id: Uuid::from_u128(14),
            fill_seq: 5,
            pan_entity_id: huf.pan_entity_id,
            mode: "LIVE".to_owned(),
            is_virtual_netting: false,
            broker_id: TaxBrokerId::Dhan,
            segment: BrokerSegment::EqDelivery,
            instrument_id: "TCS".to_owned(),
            isin: Some("INE467B01029".to_owned()),
            side: TaxSide::Sell,
            qty: 100,
            price_1e4: 22_000_000, // ₹1,20,000 gain (< ₹1,25,000 exemption)
            transfer_exp_excl_stt_paise: 0,
            stt_paise: 0,
            trade_date_ist: NaiveDate::from_ymd_opt(2024, 9, 15).unwrap(),
            trade_ts_utc_secs: 1_726_392_000,
            fmv_2018_01_31_1e4: None,
        })
        .unwrap();
        engine.apply_fill(&buy_b).unwrap();
        let disp_a = engine.apply_fill(&sell_a_ltcg).unwrap().disposals;
        let disp_b = engine.apply_fill(&sell_b_ltcg).unwrap().disposals;
        let calc = CapitalGainsCalculator::default();
        let cg_a = compute_fy_capital_gains(&disp_a, &calc, TaxRuleWindow::Budget2024).unwrap();
        let cg_b = compute_fy_capital_gains(&disp_b, &calc, TaxRuleWindow::Budget2024).unwrap();
        // Both PANs independently receive their full ₹1,25,000 exemption => ₹0 tax each!
        assert_eq!(cg_a.ltcg_tax_before_surcharge_paise, 0);
        assert_eq!(cg_b.ltcg_tax_before_surcharge_paise, 0);
    }
}
