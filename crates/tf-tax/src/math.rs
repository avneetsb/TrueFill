//! 100% float-free (`ARCH-09`) exact `i128` Indian tax arithmetic, banker's rounding,
//! FIFO tranche cost allocation, corporate-action rational transforms, and IST FY calendars.

use chrono::{Datelike, NaiveDate, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Exact IST UTC offset (`+05:30` = `19_800` seconds).
pub const IST_OFFSET_SECS: i64 = 19_800;

/// Exact scale factor converting INR `1e-4` units to Paise (`1e-2` INR): `100` `1e-4` units = `1` paisa.
pub const SUBPAISE_PER_PAISA: i128 = 100;

/// Exact basis-points denominator (`10_000 bps = 100.00%`).
pub const BPS_DENOMINATOR: i128 = 10_000;

/// Errors returned by exact `i128` Indian tax math routines.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum TaxMathError {
    /// Division by zero or non-positive denominator.
    #[error("invalid non-positive denominator: {0}")]
    InvalidDenominator(i128),
    /// Invalid corporate-action ratio (`<= 0`).
    #[error("invalid non-positive ratio {num}/{den}")]
    InvalidRatio {
        /// Numerator.
        num: i64,
        /// Denominator.
        den: i64,
    },
    /// Demerger basis allocation outside `[0, 10_000]` bps.
    #[error("demerger cost allocation bps out of range 0..=10000: {0}")]
    InvalidDemergerBps(u16),
    /// Tranche quantity exceeds remaining lot quantity or is non-positive.
    #[error("invalid tranche quantity {consume_qty} against remaining {remaining_qty}")]
    InvalidTrancheQty {
        /// Requested quantity to consume.
        consume_qty: i64,
        /// Available remaining quantity.
        remaining_qty: i64,
    },
    /// Arithmetic overflow converting `i128` result to `i64`.
    #[error("integer overflow in exact tax arithmetic")]
    Overflow,
    /// Invalid decimal INR string during exact paise/1e4 parsing.
    #[error("invalid monetary string '{0}'")]
    InvalidMoneyString(String),
    /// Invalid Indian Financial Year label (expected `"FY20XX-YY"`).
    #[error("invalid financial year label '{0}'; expected format 'FY20XX-YY'")]
    InvalidFyLabel(String),
}

/// Banker's rounding (round half to even) on exact `i128` rational `num / den` (`den > 0`).
///
/// Guarantees deterministic zero-bias rounding for positive and negative numerators alike.
///
/// # Errors
/// Returns [`TaxMathError::InvalidDenominator`] when `den <= 0`, or [`TaxMathError::Overflow`]
/// if the result does not fit in `i64`.
pub fn round_half_even_i128(num: i128, den: i128) -> Result<i64, TaxMathError> {
    if den <= 0 {
        return Err(TaxMathError::InvalidDenominator(den));
    }
    let neg = num < 0;
    let abs_num = num.unsigned_abs();
    let abs_den = den.unsigned_abs();
    let q = abs_num / abs_den;
    let r = abs_num % abs_den;
    let twice_r = r.saturating_mul(2);
    let rounded_abs = if twice_r > abs_den {
        q.saturating_add(1)
    } else if twice_r < abs_den {
        q
    } else if q % 2 == 1 {
        q.saturating_add(1)
    } else {
        q
    };
    let signed = if neg {
        -i128::try_from(rounded_abs).map_err(|_| TaxMathError::Overflow)?
    } else {
        i128::try_from(rounded_abs).map_err(|_| TaxMathError::Overflow)?
    };
    i64::try_from(signed).map_err(|_| TaxMathError::Overflow)
}

/// Allocates exact integer cost basis in paise for a partial or full FIFO lot consumption,
/// conserving `consumed_cost_paise + remaining_cost_paise == total_remaining_cost_paise`
/// to `0 Paise` drift across arbitrarily many partial sells (`tf-p4-f6-t2`, `tf-p4-f6-t4`).
///
/// Returns `(consumed_cost_paise, new_remaining_cost_paise)`.
///
/// # Errors
/// Returns [`TaxMathError::InvalidTrancheQty`] if `consume_qty <= 0` or `consume_qty > remaining_qty`.
pub fn consume_fifo_tranche(
    total_remaining_cost_paise: i64,
    remaining_qty: i64,
    consume_qty: i64,
) -> Result<(i64, i64), TaxMathError> {
    if consume_qty <= 0 || remaining_qty <= 0 || consume_qty > remaining_qty {
        return Err(TaxMathError::InvalidTrancheQty {
            consume_qty,
            remaining_qty,
        });
    }
    if consume_qty == remaining_qty {
        return Ok((total_remaining_cost_paise, 0));
    }
    let num = i128::from(total_remaining_cost_paise)
        .checked_mul(i128::from(consume_qty))
        .ok_or(TaxMathError::Overflow)?;
    let consumed = round_half_even_i128(num, i128::from(remaining_qty))?;
    let leftover = total_remaining_cost_paise
        .checked_sub(consumed)
        .ok_or(TaxMathError::Overflow)?;
    Ok((consumed, leftover))
}

/// Splits an exact lot cost basis (in paise) across a tax-neutral Section 47(vid) demerger
/// using `demerged_cost_bps` (`0..=10_000`), guaranteeing `parent_cost + resulting_cost == total_cost`
/// with `0 Paise` drift (`tf-p4-f6-t4`).
///
/// Returns `(parent_remaining_cost_paise, demerged_resulting_cost_paise)`.
///
/// # Errors
/// Returns [`TaxMathError::InvalidDemergerBps`] if `demerged_cost_bps > 10_000`.
pub fn split_demerger_cost(
    total_cost_paise: i64,
    demerged_cost_bps: u16,
) -> Result<(i64, i64), TaxMathError> {
    if demerged_cost_bps > 10_000 {
        return Err(TaxMathError::InvalidDemergerBps(demerged_cost_bps));
    }
    let num = i128::from(total_cost_paise)
        .checked_mul(i128::from(demerged_cost_bps))
        .ok_or(TaxMathError::Overflow)?;
    let demerged = round_half_even_i128(num, BPS_DENOMINATOR)?;
    let parent = total_cost_paise
        .checked_sub(demerged)
        .ok_or(TaxMathError::Overflow)?;
    Ok((parent, demerged))
}

/// Computes exact `bps` fraction of `amount_paise` using banker's rounding (`amount * bps / 10_000`).
///
/// # Errors
/// Returns [`TaxMathError::Overflow`] if the intermediate product overflows.
pub fn apply_bps_paise(amount_paise: i64, bps: i64) -> Result<i64, TaxMathError> {
    let num = i128::from(amount_paise)
        .checked_mul(i128::from(bps))
        .ok_or(TaxMathError::Overflow)?;
    round_half_even_i128(num, BPS_DENOMINATOR)
}

/// Converts `(qty * price_1e4)` into exact integer paise (`1e-2` INR) via banker's rounding.
///
/// # Errors
/// Returns [`TaxMathError::Overflow`] on overflow.
pub fn value_paise_from_price_1e4(qty: i64, price_1e4: i64) -> Result<i64, TaxMathError> {
    let num = i128::from(qty)
        .checked_mul(i128::from(price_1e4))
        .ok_or(TaxMathError::Overflow)?;
    round_half_even_i128(num, SUBPAISE_PER_PAISA)
}

/// Converts exact integer paise into `1e-4` INR unit price for a given positive quantity.
///
/// # Errors
/// Returns [`TaxMathError::InvalidDenominator`] if `qty <= 0`.
pub fn unit_price_1e4_from_cost_paise(cost_paise: i64, qty: i64) -> Result<i64, TaxMathError> {
    if qty <= 0 {
        return Err(TaxMathError::InvalidDenominator(i128::from(qty)));
    }
    let num = i128::from(cost_paise)
        .checked_mul(SUBPAISE_PER_PAISA)
        .ok_or(TaxMathError::Overflow)?;
    round_half_even_i128(num, i128::from(qty))
}

/// Parses an exact decimal rupee string (e.g. `"1400.25"`, `"-42.5"`, `"900"`) into integer paise
/// without any floating-point intermediate (`ARCH-09`).
///
/// # Errors
/// Returns [`TaxMathError::InvalidMoneyString`] on malformed input.
pub fn parse_inr_to_paise(raw: &str) -> Result<i64, TaxMathError> {
    let s = raw.trim().replace(',', "");
    if s.is_empty() {
        return Err(TaxMathError::InvalidMoneyString(raw.to_owned()));
    }
    let (neg, body) = if let Some(rest) = s.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = s.strip_prefix('+') {
        (false, rest)
    } else {
        (false, s.as_str())
    };
    let mut parts = body.split('.');
    let whole_str = parts.next().unwrap_or("");
    let frac_str = parts.next();
    if parts.next().is_some() {
        return Err(TaxMathError::InvalidMoneyString(raw.to_owned()));
    }
    let whole: i128 = if whole_str.is_empty() {
        0
    } else {
        whole_str
            .parse::<i128>()
            .map_err(|_| TaxMathError::InvalidMoneyString(raw.to_owned()))?
    };
    let frac_paise: i128 = match frac_str {
        None | Some("") => 0,
        Some(f) => {
            if !f.bytes().all(|b| b.is_ascii_digit()) {
                return Err(TaxMathError::InvalidMoneyString(raw.to_owned()));
            }
            if f.len() == 1 {
                f.parse::<i128>()
                    .map_err(|_| TaxMathError::InvalidMoneyString(raw.to_owned()))?
                    * 10
            } else if f.len() == 2 {
                f.parse::<i128>()
                    .map_err(|_| TaxMathError::InvalidMoneyString(raw.to_owned()))?
            } else {
                // Exact half-even round beyond 2 decimal digits.
                let base_two: i128 = f[..2]
                    .parse::<i128>()
                    .map_err(|_| TaxMathError::InvalidMoneyString(raw.to_owned()))?;
                let rest_digits = &f[2..];
                let first_rest = rest_digits.as_bytes()[0];
                let tail_nonzero = rest_digits.as_bytes()[1..].iter().any(|&b| b != b'0');
                let inc = if first_rest > b'5' {
                    1
                } else if first_rest < b'5' {
                    0
                } else if tail_nonzero || base_two % 2 == 1 {
                    1
                } else {
                    0
                };
                base_two + inc
            }
        }
    };
    let abs_paise = whole
        .checked_mul(100)
        .and_then(|v| v.checked_add(frac_paise))
        .ok_or(TaxMathError::Overflow)?;
    let signed = if neg { -abs_paise } else { abs_paise };
    i64::try_from(signed).map_err(|_| TaxMathError::Overflow)
}

/// Parses a decimal rupee string into `1e-4` INR integer units without floats (`ARCH-09`).
///
/// # Errors
/// Returns [`TaxMathError::InvalidMoneyString`] on malformed input.
pub fn parse_inr_to_1e4(raw: &str) -> Result<i64, TaxMathError> {
    let s = raw.trim().replace(',', "");
    if s.is_empty() {
        return Err(TaxMathError::InvalidMoneyString(raw.to_owned()));
    }
    let (neg, body) = if let Some(rest) = s.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = s.strip_prefix('+') {
        (false, rest)
    } else {
        (false, s.as_str())
    };
    let mut parts = body.split('.');
    let whole_str = parts.next().unwrap_or("");
    let frac_str = parts.next();
    if parts.next().is_some() {
        return Err(TaxMathError::InvalidMoneyString(raw.to_owned()));
    }
    let whole: i128 = if whole_str.is_empty() {
        0
    } else {
        whole_str
            .parse::<i128>()
            .map_err(|_| TaxMathError::InvalidMoneyString(raw.to_owned()))?
    };
    let frac_1e4: i128 = match frac_str {
        None | Some("") => 0,
        Some(f) => {
            if !f.bytes().all(|b| b.is_ascii_digit()) {
                return Err(TaxMathError::InvalidMoneyString(raw.to_owned()));
            }
            let mut padded = String::with_capacity(4);
            for ch in f.chars().take(4) {
                padded.push(ch);
            }
            while padded.len() < 4 {
                padded.push('0');
            }
            let mut val: i128 = padded
                .parse::<i128>()
                .map_err(|_| TaxMathError::InvalidMoneyString(raw.to_owned()))?;
            if f.len() > 4 {
                let first_rest = f.as_bytes()[4];
                let tail_nonzero = f.as_bytes()[5..].iter().any(|&b| b != b'0');
                if first_rest > b'5' || (first_rest == b'5' && (tail_nonzero || val % 2 == 1)) {
                    val += 1;
                }
            }
            val
        }
    };
    let abs_1e4 = whole
        .checked_mul(10_000)
        .and_then(|v| v.checked_add(frac_1e4))
        .ok_or(TaxMathError::Overflow)?;
    let signed = if neg { -abs_1e4 } else { abs_1e4 };
    i64::try_from(signed).map_err(|_| TaxMathError::Overflow)
}

/// Formats integer paise into exact `"1234.56"` / `"-42.05"` INR string with zero float ops.
#[must_use]
pub fn format_paise_inr(paise: i64) -> String {
    let sign = if paise < 0 { "-" } else { "" };
    let abs = paise.unsigned_abs();
    let rupees = abs / 100;
    let rem = abs % 100;
    format!("{sign}{rupees}.{rem:02}")
}

/// Converts a UTC timestamp (epoch seconds) to Indian civil date (`Asia/Kolkata`, UTC+05:30).
#[must_use]
pub fn utc_secs_to_ist_date(utc_epoch_secs: i64) -> NaiveDate {
    let ist_secs = utc_epoch_secs.saturating_add(IST_OFFSET_SECS);
    Utc.timestamp_opt(ist_secs, 0).single().map_or_else(
        || NaiveDate::from_ymd_opt(1970, 1, 1).unwrap_or_default(),
        |dt| dt.date_naive(),
    )
}

/// Computes canonical Indian Financial Year label (`"FY2024-25"`) for an IST civil date.
///
/// April 1 through March 31: e.g. `2025-03-31` -> `"FY2024-25"`, `2025-04-01` -> `"FY2025-26"`.
#[must_use]
pub fn fy_label_from_ist_date(ist_date: NaiveDate) -> String {
    let start_year = if ist_date.month() >= 4 {
        ist_date.year()
    } else {
        ist_date.year() - 1
    };
    let end_yy = (start_year + 1).rem_euclid(100);
    format!("FY{start_year}-{end_yy:02}")
}

/// Computes canonical Indian Financial Year label directly from a UTC epoch timestamp in seconds
/// using exact `Asia/Kolkata` (`+05:30`) cutoff (`2025-03-31T18:29:59Z -> FY2024-25`,
/// `2025-03-31T18:30:00Z -> FY2025-26`).
#[must_use]
pub fn fy_label_from_utc_secs(utc_epoch_secs: i64) -> String {
    fy_label_from_ist_date(utc_secs_to_ist_date(utc_epoch_secs))
}

/// Rule 119A rounding for Income Tax interest calculation: floor to nearest multiple of ₹100 (`10_000` paise).
#[must_use]
pub const fn rule_119a_floor_100_inr_paise(amount_paise: i64) -> i64 {
    if amount_paise <= 0 {
        return 0;
    }
    (amount_paise / 10_000) * 10_000
}

/// Validates an Indian Financial Year label (`"FY20XX-YY"`, e.g. `"FY2025-26"`), returning
/// the integer start year (e.g. `2025`). Strictly rejects path traversal, CRLF, spaces, or
/// mismatched consecutive years.
///
/// # Errors
/// Returns [`TaxMathError::InvalidFyLabel`] when `fy_label` is malformed.
pub fn validate_fy_label(fy_label: &str) -> Result<i32, TaxMathError> {
    let bytes = fy_label.as_bytes();
    if bytes.len() != 9
        || &bytes[0..2] != b"FY"
        || bytes[6] != b'-'
        || !bytes[2..6].iter().all(u8::is_ascii_digit)
        || !bytes[7..9].iter().all(u8::is_ascii_digit)
    {
        return Err(TaxMathError::InvalidFyLabel(fy_label.to_owned()));
    }
    let start_year = fy_label[2..6]
        .parse::<i32>()
        .map_err(|_| TaxMathError::InvalidFyLabel(fy_label.to_owned()))?;
    let end_yy = fy_label[7..9]
        .parse::<i32>()
        .map_err(|_| TaxMathError::InvalidFyLabel(fy_label.to_owned()))?;
    if !(2000..=2099).contains(&start_year) || (start_year + 1).rem_euclid(100) != end_yy {
        return Err(TaxMathError::InvalidFyLabel(fy_label.to_owned()));
    }
    Ok(start_year)
}

/// Neutralizes CSV/Excel formula injection (`=`, `+`, `@`, `\t`, `\r`, or leading `-` on
/// non-numeric text) and formats the cell safely per RFC 4180.
#[must_use]
pub fn sanitize_csv_text_cell(raw: &str) -> String {
    let flattened: String = raw
        .chars()
        .map(|c| match c {
            '\r' | '\n' => ' ',
            other => other,
        })
        .collect();
    let neutralized = neutralize_formula_prefix(&flattened);
    if neutralized.contains(',') || neutralized.contains('"') || neutralized.contains('\n') {
        let escaped = neutralized.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        neutralized
    }
}

/// Neutralizes Excel/Calc formula injection on string cells written via `rust_xlsxwriter`.
#[must_use]
pub fn sanitize_xlsx_text_cell(raw: &str) -> String {
    let flattened: String = raw
        .chars()
        .map(|c| match c {
            '\r' | '\n' => ' ',
            other => other,
        })
        .collect();
    neutralize_formula_prefix(&flattened)
}

fn neutralize_formula_prefix(value: &str) -> String {
    let trimmed_start = value.trim_start();
    let Some(first) = trimmed_start.chars().next() else {
        return String::new();
    };
    let needs_prefix = matches!(first, '=' | '+' | '@' | '\t' | '\r')
        || (first == '-' && parse_inr_to_paise(trimmed_start).is_err());
    if needs_prefix {
        format!("'{value}")
    } else {
        value.to_owned()
    }
}

/// Validates a 12-character Indian ISIN (`^IN[A-Z0-9]{10}$`).
#[must_use]
pub fn is_valid_indian_isin(isin: &str) -> bool {
    let bytes = isin.as_bytes();
    bytes.len() == 12
        && bytes[0] == b'I'
        && bytes[1] == b'N'
        && bytes[2..]
            .iter()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// Validated tax regime option (`m0019` `tax_entities.default_tax_regime`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TaxRegime {
    /// Default New Tax Regime under Section 115BAC.
    New115bac,
    /// Optional Old Tax Regime.
    Old,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banker_rounding_and_ist_fy_boundaries() {
        assert_eq!(round_half_even_i128(5, 2).unwrap(), 2);
        assert_eq!(round_half_even_i128(7, 2).unwrap(), 4);
        assert_eq!(round_half_even_i128(-5, 2).unwrap(), -2);
        assert_eq!(round_half_even_i128(-7, 2).unwrap(), -4);

        // 2025-03-31T18:29:59Z == 2025-03-31 23:59:59 IST => FY2024-25
        let pre_cutoff = Utc
            .with_ymd_and_hms(2025, 3, 31, 18, 29, 59)
            .unwrap()
            .timestamp();
        assert_eq!(fy_label_from_utc_secs(pre_cutoff), "FY2024-25");

        // 2025-03-31T18:30:00Z == 2025-04-01 00:00:00 IST => FY2025-26
        let post_cutoff = Utc
            .with_ymd_and_hms(2025, 3, 31, 18, 30, 0)
            .unwrap()
            .timestamp();
        assert_eq!(fy_label_from_utc_secs(post_cutoff), "FY2025-26");

        assert_eq!(parse_inr_to_paise("1,400.25").unwrap(), 140_025);
        assert_eq!(format_paise_inr(-140_025), "-1400.25");
        assert!(is_valid_indian_isin("INE002A01018"));
        assert!(!is_valid_indian_isin("US0378331005"));
    }
}
