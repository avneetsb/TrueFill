//! Segment-locked Indian broker identifiers (`BrokerId`).

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Active TrueFill broker wire discriminant (`u8`).
///
/// Live brokers are strictly segment-locked: `Dhan = 1` (F&O), `Zerodha = 2` (EQ),
/// `Fyers = 3` (MCX). `Sim = 255` represents the internal L5 execution simulator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum BrokerId {
    /// Dhan HQ v2 (F&O segment lock).
    Dhan = 1,
    /// Zerodha Kite v3 (Cash EQ segment lock).
    Zerodha = 2,
    /// Fyers v3 (MCX commodity segment lock).
    Fyers = 3,
    /// Internal L5 paper/backtest simulator.
    Sim = 255,
}

impl BrokerId {
    /// Return the canonical lowercase broker slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dhan => "dhan",
            Self::Zerodha => "zerodha",
            Self::Fyers => "fyers",
            Self::Sim => "sim",
        }
    }

    /// Return `true` for real live brokerage venues.
    #[must_use]
    pub const fn is_live(self) -> bool {
        !matches!(self, Self::Sim)
    }
}

/// Error returned when converting an unrecognized byte into `BrokerId`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("invalid broker_id wire byte: {0}")]
pub struct InvalidBrokerId(pub u8);

impl TryFrom<u8> for BrokerId {
    type Error = InvalidBrokerId;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Dhan),
            2 => Ok(Self::Zerodha),
            3 => Ok(Self::Fyers),
            255 => Ok(Self::Sim),
            other => Err(InvalidBrokerId(other)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broker_id_discriminants_exact() {
        assert_eq!(BrokerId::try_from(1), Ok(BrokerId::Dhan));
        assert_eq!(BrokerId::try_from(2), Ok(BrokerId::Zerodha));
        assert_eq!(BrokerId::try_from(3), Ok(BrokerId::Fyers));
        assert_eq!(BrokerId::try_from(255), Ok(BrokerId::Sim));
        assert_eq!(BrokerId::try_from(4), Err(InvalidBrokerId(4)));
        assert_eq!(BrokerId::try_from(5), Err(InvalidBrokerId(5)));
        assert!(BrokerId::Dhan.is_live());
        assert!(!BrokerId::Sim.is_live());
    }
}
