//! Canonical 6-part `InstrumentId` and domain-separated BLAKE3 `InstrumentKey`.
//!
//! Grammar: `{EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY_YYYYMMDD|PERP}:{STRIKE_1E4|0}:{EQ|FUT|CE|PE}`

use core::fmt;
use core::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Domain separation prefix frozen in Broker Gateway Sub-Spec §1.1.
const KEY_DOMAIN_PREFIX: &[u8] = b"TF_INST_V1\0";

/// Supported Indian trading exchanges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Exchange {
    /// NSE Cash Equities.
    Nse,
    /// NSE Equity Derivatives.
    Nfo,
    /// BSE Cash Equities.
    Bse,
    /// BSE Equity Derivatives.
    Bfo,
    /// Multi Commodity Exchange.
    Mcx,
}

impl Exchange {
    /// Canonical uppercase exchange code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Nse => "NSE",
            Self::Nfo => "NFO",
            Self::Bse => "BSE",
            Self::Bfo => "BFO",
            Self::Mcx => "MCX",
        }
    }
}

impl fmt::Display for Exchange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Exchange {
    type Err = InstrumentError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "NSE" => Ok(Self::Nse),
            "NFO" => Ok(Self::Nfo),
            "BSE" => Ok(Self::Bse),
            "BFO" => Ok(Self::Bfo),
            "MCX" => Ok(Self::Mcx),
            _ => Err(InstrumentError::InvalidExchange(s.to_owned())),
        }
    }
}

/// Canonical instrument segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Segment {
    /// Cash equity segment.
    Eq,
    /// Futures segment.
    Fut,
    /// Options segment.
    Opt,
    /// Commodity segment.
    Com,
}

impl Segment {
    /// Canonical uppercase segment code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Eq => "EQ",
            Self::Fut => "FUT",
            Self::Opt => "OPT",
            Self::Com => "COM",
        }
    }
}

impl fmt::Display for Segment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Segment {
    type Err = InstrumentError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "EQ" => Ok(Self::Eq),
            "FUT" => Ok(Self::Fut),
            "OPT" => Ok(Self::Opt),
            "COM" => Ok(Self::Com),
            _ => Err(InstrumentError::InvalidSegment(s.to_owned())),
        }
    }
}

/// Instrument contract kind (last field of `InstrumentId`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum InstrumentKind {
    /// Cash equity share.
    Eq,
    /// Futures contract.
    Fut,
    /// Call option.
    Ce,
    /// Put option.
    Pe,
}

impl InstrumentKind {
    /// Canonical uppercase kind code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Eq => "EQ",
            Self::Fut => "FUT",
            Self::Ce => "CE",
            Self::Pe => "PE",
        }
    }
}

impl fmt::Display for InstrumentKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for InstrumentKind {
    type Err = InstrumentError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "EQ" => Ok(Self::Eq),
            "FUT" => Ok(Self::Fut),
            "CE" => Ok(Self::Ce),
            "PE" => Ok(Self::Pe),
            _ => Err(InstrumentError::InvalidKind(s.to_owned())),
        }
    }
}

/// Errors produced when parsing or validating an `InstrumentId`.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum InstrumentError {
    /// Input did not contain exactly 6 colon-separated fields.
    #[error("instrument id must have exactly 6 colon-separated fields, got {0}")]
    InvalidFieldCount(usize),
    /// Exchange token is unsupported.
    #[error("invalid exchange: {0}")]
    InvalidExchange(String),
    /// Underlying symbol is empty or contains invalid characters.
    #[error("invalid underlying symbol: {0}")]
    InvalidUnderlying(String),
    /// Segment token is unsupported.
    #[error("invalid segment: {0}")]
    InvalidSegment(String),
    /// Expiry token is neither `PERP` nor a valid `YYYYMMDD` date.
    #[error("invalid expiry: {0}")]
    InvalidExpiry(String),
    /// Strike field is not a valid non-negative integer scaled by `1e-4` INR.
    #[error("invalid strike_1e4: {0}")]
    InvalidStrike(String),
    /// Kind token is unsupported.
    #[error("invalid instrument kind: {0}")]
    InvalidKind(String),
    /// Field combination violates canonical rules (e.g., cash `EQ` with non-`PERP` expiry or strike).
    #[error("invalid instrument combination: {0}")]
    InvalidCombination(&'static str),
}

/// Deterministic 64-bit instrument key derived from `blake3("TF_INST_V1\0" || canonical_id)`.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[repr(transparent)]
pub struct InstrumentKey(pub u64);

impl InstrumentKey {
    /// Compute `InstrumentKey` from a canonical instrument ID string (little-endian first 8 bytes).
    #[must_use]
    pub fn from_canonical_str(canonical_id: &str) -> Self {
        let mut hasher = blake3::Hasher::new();
        hasher.update(KEY_DOMAIN_PREFIX);
        hasher.update(canonical_id.as_bytes());
        let digest = hasher.finalize();
        let bytes = digest.as_bytes();
        let le = [
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ];
        Self(u64::from_le_bytes(le))
    }

    /// Return the raw `u64` key value.
    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

/// Canonical 6-part instrument identifier.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct InstrumentId {
    /// Listing exchange.
    pub exchange: Exchange,
    /// Uppercase underlying ticker (e.g. `NIFTY`, `RELIANCE`, `CRUDEOIL`).
    pub underlying: String,
    /// Market segment.
    pub segment: Segment,
    /// Expiry in `YYYYMMDD` format, or `None` for `PERP` cash instruments.
    pub expiry_yyyymmdd: Option<u32>,
    /// Option strike scaled by `1e-4` INR (`0` for `EQ` and `FUT`).
    pub strike_1e4: i64,
    /// Contract kind (`EQ`, `FUT`, `CE`, `PE`).
    pub kind: InstrumentKind,
}

impl InstrumentId {
    /// Construct and validate a canonical `InstrumentId`.
    pub fn new(
        exchange: Exchange,
        underlying: impl Into<String>,
        segment: Segment,
        expiry_yyyymmdd: Option<u32>,
        strike_1e4: i64,
        kind: InstrumentKind,
    ) -> Result<Self, InstrumentError> {
        let underlying = underlying.into();
        if underlying.is_empty()
            || !underlying.bytes().all(|b| {
                b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-' || b == b'&' || b == b'_'
            })
        {
            return Err(InstrumentError::InvalidUnderlying(underlying));
        }

        if let Some(exp) = expiry_yyyymmdd
            && !is_valid_yyyymmdd(exp)
        {
            return Err(InstrumentError::InvalidExpiry(format!("{exp:08}")));
        }

        match kind {
            InstrumentKind::Eq => {
                if expiry_yyyymmdd.is_some() {
                    return Err(InstrumentError::InvalidCombination(
                        "EQ must use PERP expiry",
                    ));
                }
                if strike_1e4 != 0 {
                    return Err(InstrumentError::InvalidCombination("EQ must use strike 0"));
                }
            }
            InstrumentKind::Fut => {
                if expiry_yyyymmdd.is_none() {
                    return Err(InstrumentError::InvalidCombination(
                        "FUT requires YYYYMMDD expiry",
                    ));
                }
                if strike_1e4 != 0 {
                    return Err(InstrumentError::InvalidCombination("FUT must use strike 0"));
                }
            }
            InstrumentKind::Ce | InstrumentKind::Pe => {
                if expiry_yyyymmdd.is_none() {
                    return Err(InstrumentError::InvalidCombination(
                        "option requires YYYYMMDD expiry",
                    ));
                }
                if strike_1e4 <= 0 {
                    return Err(InstrumentError::InvalidCombination(
                        "option strike_1e4 must be > 0",
                    ));
                }
            }
        }

        Ok(Self {
            exchange,
            underlying,
            segment,
            expiry_yyyymmdd,
            strike_1e4,
            kind,
        })
    }

    /// Derive the deterministic BLAKE3 `InstrumentKey(u64)` for this instrument.
    #[must_use]
    pub fn key(&self) -> InstrumentKey {
        InstrumentKey::from_canonical_str(&self.to_string())
    }
}

impl fmt::Display for InstrumentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.expiry_yyyymmdd {
            Some(exp) => write!(
                f,
                "{}:{}:{}:{exp:08}:{}:{}",
                self.exchange, self.underlying, self.segment, self.strike_1e4, self.kind
            ),
            None => write!(
                f,
                "{}:{}:{}:PERP:{}:{}",
                self.exchange, self.underlying, self.segment, self.strike_1e4, self.kind
            ),
        }
    }
}

impl FromStr for InstrumentId {
    type Err = InstrumentError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let parts: Vec<&str> = s.split(':').collect();
        if parts.len() != 6 {
            return Err(InstrumentError::InvalidFieldCount(parts.len()));
        }
        let exchange = parts[0].parse::<Exchange>()?;
        let underlying = parts[1];
        let segment = parts[2].parse::<Segment>()?;
        let expiry_yyyymmdd = if parts[3] == "PERP" {
            None
        } else {
            if parts[3].len() != 8 || !parts[3].bytes().all(|b| b.is_ascii_digit()) {
                return Err(InstrumentError::InvalidExpiry(parts[3].to_owned()));
            }
            let parsed = parts[3]
                .parse::<u32>()
                .map_err(|_| InstrumentError::InvalidExpiry(parts[3].to_owned()))?;
            if !is_valid_yyyymmdd(parsed) {
                return Err(InstrumentError::InvalidExpiry(parts[3].to_owned()));
            }
            Some(parsed)
        };
        let strike_1e4 = parts[4]
            .parse::<i64>()
            .map_err(|_| InstrumentError::InvalidStrike(parts[4].to_owned()))?;
        let kind = parts[5].parse::<InstrumentKind>()?;
        Self::new(
            exchange,
            underlying,
            segment,
            expiry_yyyymmdd,
            strike_1e4,
            kind,
        )
    }
}

fn is_valid_yyyymmdd(v: u32) -> bool {
    let year = v / 10_000;
    let month = (v / 100) % 100;
    let day = v % 100;
    if !(1970..=2199).contains(&year) || !(1..=12).contains(&month) {
        return false;
    }
    let leap = (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=max_day).contains(&day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_nifty_option_roundtrip_and_hash() -> Result<(), InstrumentError> {
        let raw = "NFO:NIFTY:OPT:20261231:245000000:CE";
        let id: InstrumentId = raw.parse()?;
        assert_eq!(id.to_string(), raw);
        let k1 = id.key();
        let k2 = InstrumentKey::from_canonical_str(raw);
        assert_eq!(k1, k2);
        assert_ne!(k1.0, 0);

        let pe_raw = "NFO:NIFTY:OPT:20261231:245000000:PE";
        let pe_key = InstrumentKey::from_canonical_str(pe_raw);
        assert_ne!(k1, pe_key);
        Ok(())
    }

    #[test]
    fn cash_eq_and_malformed_rejection() -> Result<(), InstrumentError> {
        let eq: InstrumentId = "NSE:RELIANCE:EQ:PERP:0:EQ".parse()?;
        assert_eq!(eq.expiry_yyyymmdd, None);
        assert!(
            "NSE:RELIANCE:EQ:20261231:0:EQ"
                .parse::<InstrumentId>()
                .is_err()
        );
        assert!(
            "NSE:RELIANCE:EQ:PERP:100:EQ"
                .parse::<InstrumentId>()
                .is_err()
        );
        assert!(
            "NFO:NIFTY:OPT:20260230:245000000:CE"
                .parse::<InstrumentId>()
                .is_err()
        );
        assert!("BAD:FIELDS".parse::<InstrumentId>().is_err());
        assert!(
            "NFO:nifty:OPT:20261231:245000000:CE"
                .parse::<InstrumentId>()
                .is_err()
        );
        Ok(())
    }
}
