//! Lossless bijective codec between 22-char `ClientOrderId` and 18-char `BrokerTag18`.
//!
//! Canonical format: `TF-{m}-{d5}-{s2}-{q8}` <-> `TF{m}{d5}{s2}{q8}`
//! Example: `TF-L-20456-01-00000042` <-> `TFL204560100000042`.

use core::fmt;
use core::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Exact byte length of canonical `ClientOrderId` (`TF-{m}-{d5}-{s2}-{q8}`).
pub const CLIENT_ORDER_ID_LEN: usize = 22;

/// Exact byte length of alphanumeric-only `BrokerTag18` (`TF{m}{d5}{s2}{q8}`).
pub const BROKER_TAG_LEN: usize = 18;

/// Validation errors returned by `ClientOrderId` / `BrokerTag18` codecs.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum CodecError {
    /// Input length did not match the exact required byte length.
    #[error("invalid length: expected {expected}, got {got}")]
    InvalidLength {
        /// Required length.
        expected: usize,
        /// Actual byte length.
        got: usize,
    },
    /// Required `TF` prefix or `-` separators were missing.
    #[error("invalid prefix or separator format")]
    InvalidFormat,
    /// Mode character must be an uppercase ASCII letter (`A..=Z`).
    #[error("invalid mode character: {0:?}")]
    InvalidMode(char),
    /// Numeric segment contained a non-digit byte.
    #[error("numeric segment must contain ASCII digits only")]
    NonDigitSegment,
}

/// Canonical 22-character client order ID (`TF-{m}-{d5}-{s2}-{q8}`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClientOrderId([u8; CLIENT_ORDER_ID_LEN]);

impl ClientOrderId {
    /// Construct from validated components.
    pub fn from_parts(
        mode: char,
        day_5: u32,
        strategy_2: u8,
        seq_8: u32,
    ) -> Result<Self, CodecError> {
        if !mode.is_ascii_uppercase() {
            return Err(CodecError::InvalidMode(mode));
        }
        if day_5 > 99_999 || strategy_2 > 99 || seq_8 > 99_999_999 {
            return Err(CodecError::InvalidFormat);
        }
        let s = format!("TF-{mode}-{day_5:05}-{strategy_2:02}-{seq_8:08}");
        let mut buf = [0u8; CLIENT_ORDER_ID_LEN];
        buf.copy_from_slice(s.as_bytes());
        Ok(Self(buf))
    }

    /// Borrow as UTF-8 string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        // SAFETY-free: constructors strictly insert ASCII bytes only.
        core::str::from_utf8(&self.0).unwrap_or_default()
    }

    /// Encode losslessly into the 18-character alphanumeric `BrokerTag18`.
    #[must_use]
    pub fn to_broker_tag(self) -> BrokerTag18 {
        encode_broker_tag(&self)
    }
}

impl Default for ClientOrderId {
    /// Zeroed placeholder identifier (`TF-L-00000-00-00000000`) for non-order contexts.
    fn default() -> Self {
        Self(*b"TF-L-00000-00-00000000")
    }
}

impl fmt::Display for ClientOrderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ClientOrderId {
    type Err = CodecError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let b = s.as_bytes();
        if b.len() != CLIENT_ORDER_ID_LEN {
            return Err(CodecError::InvalidLength {
                expected: CLIENT_ORDER_ID_LEN,
                got: b.len(),
            });
        }
        if &b[0..3] != b"TF-" || b[4] != b'-' || b[10] != b'-' || b[13] != b'-' {
            return Err(CodecError::InvalidFormat);
        }
        let mode = b[3] as char;
        if !mode.is_ascii_uppercase() {
            return Err(CodecError::InvalidMode(mode));
        }
        if !b[5..10].iter().all(u8::is_ascii_digit)
            || !b[11..13].iter().all(u8::is_ascii_digit)
            || !b[14..22].iter().all(u8::is_ascii_digit)
        {
            return Err(CodecError::NonDigitSegment);
        }
        let mut buf = [0u8; CLIENT_ORDER_ID_LEN];
        buf.copy_from_slice(b);
        Ok(Self(buf))
    }
}

impl Serialize for ClientOrderId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ClientOrderId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// Lossless 18-character alphanumeric broker tag (`TF{m}{d5}{s2}{q8}`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BrokerTag18([u8; BROKER_TAG_LEN]);

impl BrokerTag18 {
    /// Borrow as UTF-8 string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.0).unwrap_or_default()
    }

    /// Decode back into the canonical 22-character `ClientOrderId`.
    pub fn to_client_order_id(self) -> Result<ClientOrderId, CodecError> {
        decode_broker_tag(&self)
    }
}

impl fmt::Display for BrokerTag18 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for BrokerTag18 {
    type Err = CodecError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let b = s.as_bytes();
        if b.len() != BROKER_TAG_LEN {
            return Err(CodecError::InvalidLength {
                expected: BROKER_TAG_LEN,
                got: b.len(),
            });
        }
        if &b[0..2] != b"TF" {
            return Err(CodecError::InvalidFormat);
        }
        let mode = b[2] as char;
        if !mode.is_ascii_uppercase() {
            return Err(CodecError::InvalidMode(mode));
        }
        if !b[3..18].iter().all(u8::is_ascii_digit) {
            return Err(CodecError::NonDigitSegment);
        }
        let mut buf = [0u8; BROKER_TAG_LEN];
        buf.copy_from_slice(b);
        Ok(Self(buf))
    }
}

impl Serialize for BrokerTag18 {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for BrokerTag18 {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// Encode a canonical 22-char `ClientOrderId` into an 18-char `BrokerTag18`.
#[must_use]
pub fn encode_broker_tag(id: &ClientOrderId) -> BrokerTag18 {
    let b = &id.0;
    let mut out = [0u8; BROKER_TAG_LEN];
    out[0] = b[0];
    out[1] = b[1];
    out[2] = b[3];
    out[3..8].copy_from_slice(&b[5..10]);
    out[8..10].copy_from_slice(&b[11..13]);
    out[10..18].copy_from_slice(&b[14..22]);
    BrokerTag18(out)
}

/// Decode an 18-char `BrokerTag18` back into the canonical 22-char `ClientOrderId`.
pub fn decode_broker_tag(tag: &BrokerTag18) -> Result<ClientOrderId, CodecError> {
    let b = &tag.0;
    if &b[0..2] != b"TF" {
        return Err(CodecError::InvalidFormat);
    }
    let mode = b[2] as char;
    if !mode.is_ascii_uppercase() {
        return Err(CodecError::InvalidMode(mode));
    }
    if !b[3..18].iter().all(u8::is_ascii_digit) {
        return Err(CodecError::NonDigitSegment);
    }
    let mut out = [b'-'; CLIENT_ORDER_ID_LEN];
    out[0] = b[0];
    out[1] = b[1];
    out[3] = b[2];
    out[5..10].copy_from_slice(&b[3..8]);
    out[11..13].copy_from_slice(&b[8..10]);
    out[14..22].copy_from_slice(&b[10..18]);
    Ok(ClientOrderId(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_order_id_tag_roundtrip() -> Result<(), CodecError> {
        let id: ClientOrderId = "TF-L-20456-01-00000042".parse()?;
        let tag = encode_broker_tag(&id);
        assert_eq!(tag.as_str(), "TFL204560100000042");
        let decoded = decode_broker_tag(&tag)?;
        assert_eq!(decoded, id);
        assert!("TF-l-20456-01-00000042".parse::<ClientOrderId>().is_err());
        assert!("TFL20456010000004".parse::<BrokerTag18>().is_err());
        assert!("TF-L-20456-01-0000004X".parse::<ClientOrderId>().is_err());
        Ok(())
    }
}
