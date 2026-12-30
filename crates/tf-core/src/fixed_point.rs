//! Exact fixed-point monetary types and overflow-safe rounding helpers.
//!
//! All prices use `1e-4` INR (`₹1.00 = Price(10_000)`) and all settled cash
//! values use integer paise (`1e-2` INR, `₹1.00 = Paise(100)`). Binary
//! floating-point types are strictly forbidden inside this module.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Exact price scaled by `10_000` (`1e-4` INR; `₹1.00 = 10_000`, `₹0.05 = 500`).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[repr(transparent)]
pub struct Price(pub i64);

impl Price {
    /// Fixed-point denominator representing one Indian rupee (`10_000` units).
    pub const SCALE: i64 = 10_000;

    /// Number of `Price` units per single paisa (`100` units = `₹0.01`).
    pub const UNITS_PER_PAISA: i64 = 100;

    /// Zero price sentinel.
    pub const ZERO: Self = Self(0);

    /// Construct a `Price` from integer rupees and sub-rupee `1e-4` units.
    #[must_use]
    pub const fn from_units(units: i64) -> Self {
        Self(units)
    }

    /// Construct a `Price` from exact integer paise (`₹0.01` increments).
    pub fn from_paise(paise: Paise) -> Result<Self, MoneyError> {
        paise
            .0
            .checked_mul(Self::UNITS_PER_PAISA)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    /// Checked addition of two prices.
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_add(rhs.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    /// Checked subtraction of two prices.
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_sub(rhs.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    /// Returns `true` when the price is strictly positive.
    #[must_use]
    pub const fn is_positive(self) -> bool {
        self.0 > 0
    }
}

/// Exact integer Indian paise (`1e-2` INR; `₹1.00 = Paise(100)`).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[repr(transparent)]
pub struct Paise(pub i64);

impl Paise {
    /// Number of paise in one Indian rupee (`100`).
    pub const PER_RUPEE: i64 = 100;

    /// Zero paise sentinel.
    pub const ZERO: Self = Self(0);

    /// Checked addition of two paise amounts.
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_add(rhs.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    /// Checked subtraction of two paise amounts.
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_sub(rhs.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    /// Checked negation of a paise amount.
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        self.0.checked_neg().map(Self).ok_or(MoneyError::Overflow)
    }
}

/// Errors returned by exact fixed-point monetary operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum MoneyError {
    /// Intermediate or output value exceeded the integer range.
    #[error("fixed-point monetary overflow")]
    Overflow,
    /// Denominator was zero (or non-positive for signed rounding).
    #[error("fixed-point division by zero or non-positive denominator")]
    DivisionByZero,
}

/// Statutory half-up rounding: `(num + den / 2) / den` for non-negative fees and charges.
///
/// Matches Indian exchange, brokerage, STT/CTT, SEBI fee, IPFT, stamp duty, and GST
/// rounding rules where exact `.5` ties round away from zero.
#[inline]
pub fn round_half_up_u128(num: u128, den: u128) -> Result<Paise, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let rounded = num.checked_add(den / 2).ok_or(MoneyError::Overflow)? / den;
    let paise = i64::try_from(rounded).map_err(|_| MoneyError::Overflow)?;
    Ok(Paise(paise))
}

/// Banker's (round-half-to-even) signed division for zero-drift attribution and split ratios.
///
/// Requires a strictly positive denominator (`den > 0`).
#[inline]
pub fn round_half_even_i128(num: i128, den: i128) -> Result<Paise, MoneyError> {
    if den <= 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let q = num / den;
    let r = num % den;
    let abs_r2 = r
        .unsigned_abs()
        .checked_mul(2)
        .ok_or(MoneyError::Overflow)?;
    let den_u = den.unsigned_abs();
    let adj = if abs_r2 > den_u || (abs_r2 == den_u && (q & 1) != 0) {
        if num >= 0 { 1 } else { -1 }
    } else {
        0
    };
    let res = q.checked_add(adj).ok_or(MoneyError::Overflow)?;
    let paise = i64::try_from(res).map_err(|_| MoneyError::Overflow)?;
    Ok(Paise(paise))
}

/// Exact signed trade cashflow in `Paise` from a `Price` (`1e-4` INR) delta.
///
/// Computes `dir * qty * (p_to - p_from) / 100` using widened `i128` intermediates
/// and banker's half-even rounding so thousands of fills never bias cumulative PnL.
#[inline]
pub fn cashflow_paise(dir: i64, qty: i64, p_from: Price, p_to: Price) -> Result<Paise, MoneyError> {
    let dp = i128::from(p_to.0)
        .checked_sub(i128::from(p_from.0))
        .ok_or(MoneyError::Overflow)?;
    let prod = i128::from(dir)
        .checked_mul(i128::from(qty))
        .ok_or(MoneyError::Overflow)?
        .checked_mul(dp)
        .ok_or(MoneyError::Overflow)?;
    round_half_even_i128(prod, i128::from(Price::UNITS_PER_PAISA))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_conversions_and_rounding_modes() {
        assert_eq!(Price::from_paise(Paise(100)), Ok(Price(10_000)));
        assert_eq!(round_half_up_u128(15, 10), Ok(Paise(2)));
        assert_eq!(round_half_up_u128(25, 10), Ok(Paise(3)));
        assert_eq!(round_half_up_u128(1, 0), Err(MoneyError::DivisionByZero));

        assert_eq!(round_half_even_i128(15, 10), Ok(Paise(2)));
        assert_eq!(round_half_even_i128(25, 10), Ok(Paise(2)));
        assert_eq!(round_half_even_i128(-25, 10), Ok(Paise(-2)));
        assert_eq!(round_half_even_i128(-15, 10), Ok(Paise(-2)));
        assert_eq!(round_half_even_i128(1, 0), Err(MoneyError::DivisionByZero));
        assert_eq!(round_half_even_i128(1, -2), Err(MoneyError::DivisionByZero));
    }

    #[test]
    fn cashflow_exact_and_overflow_guarded() {
        assert_eq!(
            cashflow_paise(1, 75, Price(1_000_000), Price(1_010_000)),
            Ok(Paise(7_500))
        );
        assert_eq!(
            cashflow_paise(-1, 75, Price(1_000_000), Price(1_010_000)),
            Ok(Paise(-7_500))
        );
        assert_eq!(
            cashflow_paise(i64::MAX, i64::MAX, Price(0), Price(i64::MAX)),
            Err(MoneyError::Overflow)
        );
    }
}
