#![forbid(unsafe_code)]
//! TrueFill segment-locked Indian broker adapters (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX).
//!
//! Provides zero-allocation binary WebSocket frame decoders into `256 B` cache-aligned
//! [`tf_core::market_data::TickL5`] slots, OpenBao TOTP/OAuth anti-CAPTCHA auth management,
//! multi-broker L5 aggregation + `BACKFILL_SYNTH`, 9-kind REST reconciliation, segregated
//! 4-lane WS routing + `RACE-23` `< 50 ms` failover, rate-budgeted `HIST_BACKFILL`, and
//! streaming `.spn.zip` SPAN XML parsing.

pub mod account_state;
pub mod adapters;
pub mod aggregator;
pub mod auth;
pub mod backfill_budget;
pub mod dhan_depth20;
pub mod fyers_general_ws;
pub mod hub;
pub mod proto_gen;
pub mod quorum_failover;
pub mod rate_limit_sim;
pub mod recon;
pub mod ws_lanes;

use std::io::{BufReader, Read, Seek};
use std::path::{Component, Path};

use app_pools as _;
use flate2 as _;
use prost as _;
use quick_xml::Reader;
use quick_xml::events::Event;
use rtrb as _;
use tf_core::broker::BrokerId;
use tf_core::instrument::InstrumentKey;
use tf_core::market_data::{DepthLevel, FLAG_CROSSED, FLAG_PARTIAL_L5, Provenance, TickL5};
use thiserror::Error;
use tokio_tungstenite as _;
use tracing as _;
use zip::ZipArchive;

/// Exact byte length of Dhan HQ v2 Full Mode binary packet (`8 B` header + `154 B` payload).
pub const DHAN_FULL_PACKET_BYTES: usize = 162;
/// Dhan HQ v2 Full Mode response code byte.
pub const DHAN_FULL_RESPONSE_CODE: u8 = 8;
/// Exact byte length of Zerodha Kite v3 Full Mode binary packet.
pub const ZERODHA_FULL_PACKET_BYTES: usize = 184;

/// Errors returned by broker wire decoders and streaming SPAN parsers.
#[derive(Debug, Error)]
pub enum BrokerWireError {
    /// Binary packet did not match the exact expected wire length.
    #[error("invalid binary frame length: expected {expected} bytes, got {actual}")]
    InvalidFrameLength {
        /// Expected byte length.
        expected: usize,
        /// Observed byte length.
        actual: usize,
    },
    /// Unexpected response code in broker binary header.
    #[error("unexpected broker response code: {0}")]
    InvalidResponseCode(u8),
    /// Non-finite or non-positive last traded price on wire.
    #[error("invalid or non-positive price on wire")]
    InvalidPrice,
    /// Archive member path attempted directory traversal or absolute root escape.
    #[error("unsafe archive entry path rejected: {0}")]
    UnsafeArchivePath(String),
    /// Zip container read or decompression error.
    #[error("zip archive error: {0}")]
    Zip(String),
    /// Streaming XML parse failure.
    #[error("xml parse error: {0}")]
    Xml(String),
}

/// Summary produced by streaming an exchange `.spn.zip` archive without buffering the XML in RAM.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpanParseSummary {
    /// Effective date (`YYYYMMDD`) parsed from `<pointInTime><date>`, or `0` if absent.
    pub effective_date_yyyymmdd: u32,
    /// Number of `<fut>` and `<opt>` contracts scanned.
    pub contracts_parsed: u64,
    /// Total `<a>` scenario loss entries scanned (16 per contract).
    pub scenarios_parsed: u64,
    /// Maximum absolute single-scenario loss in exact paise (`i64`).
    pub max_abs_scenario_paise: i64,
    /// Number of XML events processed across archive entries.
    pub events_processed: u64,
}

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-brokers"
}

#[inline]
fn read_i16_le(buf: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([buf[off], buf[off + 1]])
}

#[inline]
fn read_i32_le(buf: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

#[inline]
fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

#[inline]
fn read_f32_le(buf: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

#[inline]
fn read_u16_be(buf: &[u8], off: usize) -> u16 {
    u16::from_be_bytes([buf[off], buf[off + 1]])
}

#[inline]
fn read_i32_be(buf: &[u8], off: usize) -> i32 {
    i32::from_be_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

#[inline]
fn read_u32_be(buf: &[u8], off: usize) -> u32 {
    u32::from_be_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

#[inline]
fn f32_to_price_1e4(val: f32) -> Result<i64, BrokerWireError> {
    if !val.is_finite() || val < 0.0 {
        return Err(BrokerWireError::InvalidPrice);
    }
    let scaled = (f64::from(val) * 10_000.0).round();
    if !scaled.is_finite() || scaled < 0.0 || scaled > (i64::MAX as f64) {
        return Err(BrokerWireError::InvalidPrice);
    }
    Ok(scaled as i64)
}

#[inline]
fn finalize_quality_flags(tick: &mut TickL5) {
    let mut flags = 0u16;
    if tick.bids[0].price > 0 && tick.asks[0].price > 0 && tick.bids[0].price >= tick.asks[0].price
    {
        flags |= FLAG_CROSSED;
    }
    let populated_bids = tick
        .bids
        .iter()
        .filter(|l| l.price > 0 && l.qty > 0)
        .count();
    let populated_asks = tick
        .asks
        .iter()
        .filter(|l| l.price > 0 && l.qty > 0)
        .count();
    if populated_bids < 5 || populated_asks < 5 {
        flags |= FLAG_PARTIAL_L5;
    }
    tick.flags = flags;
}

/// Zero-allocation decoder for Dhan HQ v2 `162 B` Full Mode Little-Endian packets (C01 §1.3.1).
///
/// Writes directly into `out` with zero heap allocations.
pub fn decode_dhan_full_162_le(
    frame: &[u8],
    inst_key: InstrumentKey,
    recv_ts_ns: i64,
    seq_no: u64,
    out: &mut TickL5,
) -> Result<(), BrokerWireError> {
    if frame.len() != DHAN_FULL_PACKET_BYTES {
        return Err(BrokerWireError::InvalidFrameLength {
            expected: DHAN_FULL_PACKET_BYTES,
            actual: frame.len(),
        });
    }
    let resp_code = frame[0];
    if resp_code != DHAN_FULL_RESPONSE_CODE {
        return Err(BrokerWireError::InvalidResponseCode(resp_code));
    }
    let msg_len = read_i16_le(frame, 1);
    if usize::try_from(msg_len).ok() != Some(DHAN_FULL_PACKET_BYTES) {
        return Err(BrokerWireError::InvalidFrameLength {
            expected: DHAN_FULL_PACKET_BYTES,
            actual: usize::try_from(msg_len).unwrap_or(0),
        });
    }

    let ltp = f32_to_price_1e4(read_f32_le(frame, 8))?;
    if ltp <= 0 {
        return Err(BrokerWireError::InvalidPrice);
    }
    let ltq = u32::try_from(read_i16_le(frame, 12).max(0)).unwrap_or(0);
    let ltt_sec = read_u32_le(frame, 14);
    let exchange_ts_ns = if ltt_sec == 0 {
        recv_ts_ns
    } else {
        i64::from(ltt_sec).saturating_mul(1_000_000_000)
    };
    let atp = f32_to_price_1e4(read_f32_le(frame, 18))?;
    let volume = u64::from(read_u32_le(frame, 22));
    let total_sell_qty = read_u32_le(frame, 26);
    let total_buy_qty = read_u32_le(frame, 30);
    let oi = u64::from(read_u32_le(frame, 34));

    let mut bids = [DepthLevel::default(); 5];
    let mut asks = [DepthLevel::default(); 5];
    for i in 0..5 {
        let base = 62 + i * 20;
        let bid_qty = u32::try_from(read_i32_le(frame, base).max(0)).unwrap_or(0);
        let ask_qty = u32::try_from(read_i32_le(frame, base + 4).max(0)).unwrap_or(0);
        let bid_ord = u16::try_from(read_i16_le(frame, base + 8).max(0)).unwrap_or(0);
        let ask_ord = u16::try_from(read_i16_le(frame, base + 10).max(0)).unwrap_or(0);
        let bid_px = f32_to_price_1e4(read_f32_le(frame, base + 12))?;
        let ask_px = f32_to_price_1e4(read_f32_le(frame, base + 16))?;
        bids[i] = DepthLevel {
            price: bid_px,
            qty: bid_qty,
            orders: bid_ord,
            _pad: 0,
        };
        asks[i] = DepthLevel {
            price: ask_px,
            qty: ask_qty,
            orders: ask_ord,
            _pad: 0,
        };
    }

    *out = TickL5 {
        instrument_key: inst_key.0,
        exchange_ts_ns,
        recv_ts_ns,
        agg_out_ts_ns: recv_ts_ns,
        ltp,
        atp,
        volume,
        oi,
        ltq,
        total_buy_qty,
        total_sell_qty,
        flags: 0,
        broker_id: BrokerId::Dhan as u8,
        provenance: Provenance::LiveReal as u8,
        seq_no,
        _reserved: [0u8; 8],
        bids,
        asks,
    };
    finalize_quality_flags(out);
    Ok(())
}

/// Zero-allocation decoder for Zerodha Kite v3 `184 B` Full Mode Big-Endian packets (C01 §1.4).
///
/// Writes directly into `out` with zero heap allocations.
pub fn decode_zerodha_full_184_be(
    frame: &[u8],
    inst_key: InstrumentKey,
    recv_ts_ns: i64,
    seq_no: u64,
    out: &mut TickL5,
) -> Result<(), BrokerWireError> {
    if frame.len() != ZERODHA_FULL_PACKET_BYTES {
        return Err(BrokerWireError::InvalidFrameLength {
            expected: ZERODHA_FULL_PACKET_BYTES,
            actual: frame.len(),
        });
    }

    let ltp_paise = read_i32_be(frame, 4);
    if ltp_paise <= 0 {
        return Err(BrokerWireError::InvalidPrice);
    }
    let ltp = i64::from(ltp_paise)
        .checked_mul(100)
        .ok_or(BrokerWireError::InvalidPrice)?;
    let ltq = read_u32_be(frame, 8);
    let atp_paise = read_i32_be(frame, 12).max(0);
    let atp = i64::from(atp_paise).saturating_mul(100);
    let volume = u64::from(read_u32_be(frame, 16));
    let total_buy_qty = read_u32_be(frame, 20);
    let total_sell_qty = read_u32_be(frame, 24);
    let last_trade_ts = read_u32_be(frame, 44);
    let oi = u64::from(read_u32_be(frame, 48));
    let exchange_ts_sec = read_u32_be(frame, 60);
    let chosen_sec = if exchange_ts_sec != 0 {
        exchange_ts_sec
    } else {
        last_trade_ts
    };
    let exchange_ts_ns = if chosen_sec == 0 {
        recv_ts_ns
    } else {
        i64::from(chosen_sec).saturating_mul(1_000_000_000)
    };

    let mut bids = [DepthLevel::default(); 5];
    let mut asks = [DepthLevel::default(); 5];
    for i in 0..5 {
        let b_off = 64 + i * 12;
        let b_qty = read_u32_be(frame, b_off);
        let b_px_paise = read_i32_be(frame, b_off + 4).max(0);
        let b_ord = read_u16_be(frame, b_off + 8);
        bids[i] = DepthLevel {
            price: i64::from(b_px_paise).saturating_mul(100),
            qty: b_qty,
            orders: b_ord,
            _pad: 0,
        };

        let a_off = 124 + i * 12;
        let a_qty = read_u32_be(frame, a_off);
        let a_px_paise = read_i32_be(frame, a_off + 4).max(0);
        let a_ord = read_u16_be(frame, a_off + 8);
        asks[i] = DepthLevel {
            price: i64::from(a_px_paise).saturating_mul(100),
            qty: a_qty,
            orders: a_ord,
            _pad: 0,
        };
    }

    *out = TickL5 {
        instrument_key: inst_key.0,
        exchange_ts_ns,
        recv_ts_ns,
        agg_out_ts_ns: recv_ts_ns,
        ltp,
        atp,
        volume,
        oi,
        ltq,
        total_buy_qty,
        total_sell_qty,
        flags: 0,
        broker_id: BrokerId::Zerodha as u8,
        provenance: Provenance::LiveReal as u8,
        seq_no,
        _reserved: [0u8; 8],
        bids,
        asks,
    };
    finalize_quality_flags(out);
    Ok(())
}

/// Validates a zip archive member path against directory traversal (`..`) and rooted escapes.
pub fn validate_archive_member_path(name: &str) -> Result<(), BrokerWireError> {
    if name.is_empty() || name.contains('\0') {
        return Err(BrokerWireError::UnsafeArchivePath(name.to_owned()));
    }
    for comp in Path::new(name).components() {
        match comp {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(BrokerWireError::UnsafeArchivePath(name.to_owned()));
            }
        }
    }
    Ok(())
}

/// Parse an ASCII decimal rupee string (e.g. `"-942.10"` or `"50"`) into exact integer paise (`i64`)
/// with zero floating-point arithmetic.
pub fn parse_inr_decimal_to_paise(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let (neg, rest) = match s.as_bytes().first().copied() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let (whole_s, frac_s) = match rest.split_once('.') {
        Some((w, f)) => (w, f),
        None => (rest, ""),
    };
    let whole: i64 = if whole_s.is_empty() {
        0
    } else {
        whole_s.parse().ok()?
    };
    let mut frac_paise: i64 = 0;
    let frac_bytes = frac_s.as_bytes();
    if let Some(&d0) = frac_bytes.first() {
        if !d0.is_ascii_digit() {
            return None;
        }
        frac_paise += i64::from(d0 - b'0') * 10;
    }
    if let Some(&d1) = frac_bytes.get(1) {
        if !d1.is_ascii_digit() {
            return None;
        }
        frac_paise += i64::from(d1 - b'0');
    }
    if let Some(&d2) = frac_bytes.get(2) {
        if !d2.is_ascii_digit() {
            return None;
        }
        if d2 >= b'5' {
            frac_paise += 1;
        }
    }
    let total = whole.checked_mul(100)?.checked_add(frac_paise)?;
    Some(if neg { -total } else { total })
}

/// Streams an NCL/ICCL/MCXCCL `.spn.zip` archive via `zip` + `quick-xml` using a single reusable
/// event buffer so peak heap stays well under `20 MB` even for multi-dozen-MB XML files.
pub fn parse_span_zip_streaming<R: Read + Seek>(
    reader: R,
) -> Result<SpanParseSummary, BrokerWireError> {
    let mut archive = ZipArchive::new(reader).map_err(|e| BrokerWireError::Zip(e.to_string()))?;
    let mut summary = SpanParseSummary::default();
    let mut buf = Vec::with_capacity(8 * 1024);

    for idx in 0..archive.len() {
        let entry = archive
            .by_index(idx)
            .map_err(|e| BrokerWireError::Zip(e.to_string()))?;
        let entry_name = entry
            .name()
            .map_err(|e| BrokerWireError::Zip(e.to_string()))?
            .into_owned();
        validate_archive_member_path(&entry_name)?;
        if entry.is_dir() {
            continue;
        }
        let lower = entry_name.to_ascii_lowercase();
        if !(lower.ends_with(".spn") || lower.ends_with(".xml")) {
            continue;
        }

        let mut xml = Reader::from_reader(BufReader::with_capacity(64 * 1024, entry));
        xml.config_mut().trim_text(true);
        let mut in_date = false;
        let mut in_scenario_a = false;

        loop {
            buf.clear();
            match xml.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => {
                    summary.events_processed += 1;
                    match e.name().as_ref() {
                        "date" => in_date = true,
                        "a" => in_scenario_a = true,
                        "fut" | "opt" => summary.contracts_parsed += 1,
                        _ => {}
                    }
                }
                Ok(Event::End(ref e)) => {
                    summary.events_processed += 1;
                    match e.name().as_ref() {
                        "date" => in_date = false,
                        "a" => in_scenario_a = false,
                        _ => {}
                    }
                }
                Ok(Event::Text(ref e)) => {
                    summary.events_processed += 1;
                    let text: &str = e.as_ref();
                    if in_date {
                        if let Ok(d) = text.trim().parse::<u32>() {
                            summary.effective_date_yyyymmdd = d;
                        }
                    } else if in_scenario_a && let Some(paise) = parse_inr_decimal_to_paise(text) {
                        summary.scenarios_parsed += 1;
                        let abs_p = paise.saturating_abs();
                        if abs_p > summary.max_abs_scenario_paise {
                            summary.max_abs_scenario_paise = abs_p;
                        }
                    }
                }
                Ok(Event::Eof) => break,
                Ok(_) => {
                    summary.events_processed += 1;
                }
                Err(err) => return Err(BrokerWireError::Xml(err.to_string())),
            }
        }
    }

    Ok(summary)
}

/// Evaluates whether `host` is explicitly listed inside `infra/egress/envoy.yaml`'s
/// `outbound_allowlist` domain entries (returns `false` for unlisted hosts, which hit `403`).
#[must_use]
pub fn envoy_allowlist_permits(envoy_yaml: &str, host: &str) -> bool {
    let needle = format!("\"{host}\"");
    let mut in_allowlist_domains = false;
    for raw in envoy_yaml.lines() {
        let line = raw.trim();
        if line.contains("name: outbound_allowlist") {
            in_allowlist_domains = true;
            continue;
        }
        if in_allowlist_domains && line.starts_with("routes:") {
            break;
        }
        if in_allowlist_domains && line.starts_with("- ") && line.contains(&needle) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-brokers");
    }

    #[test]
    fn archive_traversal_path_is_rejected() {
        assert!(validate_archive_member_path("nsccl.20261230.s.spn").is_ok());
        assert!(validate_archive_member_path("../evil.spn").is_err());
        assert!(validate_archive_member_path("/etc/passwd").is_err());
    }

    #[test]
    fn integer_inr_decimal_parser_is_exact() {
        assert_eq!(parse_inr_decimal_to_paise("-942.10"), Some(-94_210));
        assert_eq!(parse_inr_decimal_to_paise("196.007"), Some(19_601));
        assert_eq!(parse_inr_decimal_to_paise("50"), Some(5_000));
        assert_eq!(parse_inr_decimal_to_paise(""), None);
    }
}
