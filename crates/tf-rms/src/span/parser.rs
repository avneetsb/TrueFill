//! Streaming `< 20 MB` RAM NCL/ICCL/MCXCCL `.spn.zip` XML parser (`tf-p2-f2-t2`).
//!
//! Pure deterministic `Read + Seek` implementation (`ARCH-01`: zero `std::fs` or `HashMap`),
//! validating ZIP member traversal (`..`/root), computing SHA-256 digest, and storing
//! 16-scenario risk arrays (`ra[0..16]`) in exact `Paise(i64)` inside a `BTreeMap`.

use quick_xml::Reader;
use quick_xml::events::Event;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{BufReader, Read, Seek};
use std::path::{Component, Path};
use tf_core::{InstrumentKey, Paise};
use thiserror::Error;
use zip::ZipArchive;

/// Number of exchange SPAN risk scenarios per contract.
pub const SPAN_SCENARIO_COUNT: usize = 16;

/// Typed errors emitted by the streaming SPAN `.spn` parser.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum RmsError {
    /// Archive member path attempted directory traversal or root escape.
    #[error("unsafe SPAN zip entry rejected: {0}")]
    UnsafeArchivePath(String),
    /// Malformed or unreadable `.spn` XML payload.
    #[error("invalid SPAN XML: {0}")]
    InvalidSpanXml(String),
    /// ZIP container error.
    #[error("SPAN zip error: {0}")]
    ZipError(String),
}

/// Per-contract 16-scenario SPAN risk array stored in exact integer paise (`Paise(i64)`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpanRiskArray {
    /// Canonical symbol / portfolio key.
    pub symbol: String,
    /// Contract key (`InstrumentKey`).
    pub instrument_key: InstrumentKey,
    /// 16 signed scenario P&L/loss values in exact integer paise (`positive = loss`).
    pub scenarios_paise: [Paise; SPAN_SCENARIO_COUNT],
    /// Composite option/futures delta scaled by `1e4` (`10_000 = +1.0`).
    pub composite_delta_1e4: i32,
    /// Short option minimum charge per unit in exact paise (`SOM`).
    pub som_rate_paise: Paise,
    /// Inter-month spread charge per spread unit in exact paise.
    pub inter_month_spread_paise: Paise,
    /// Exposure margin rate in basis points (e.g. `300 = 3.00%`).
    pub exposure_rate_bps: u16,
}

/// Parsed point-in-time exchange SPAN snapshot stored strictly in deterministic `BTreeMap`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpanSnapshot {
    /// Effective date (`YYYYMMDD`) from `<pointInTime><date>`.
    pub effective_date_yyyymmdd: u32,
    /// SHA-256 hex digest of the raw `.spn` XML bytes.
    pub sha256_hex: String,
    /// BLAKE3 canonical snapshot digest.
    pub blake3_hex: String,
    /// Deterministic map from `InstrumentKey` -> [`SpanRiskArray`].
    pub risk_arrays: BTreeMap<InstrumentKey, SpanRiskArray>,
}

fn validate_zip_member(name: &str) -> Result<(), RmsError> {
    if name.is_empty() || name.contains('\0') {
        return Err(RmsError::UnsafeArchivePath(name.to_owned()));
    }
    for comp in Path::new(name).components() {
        match comp {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(RmsError::UnsafeArchivePath(name.to_owned()));
            }
        }
    }
    Ok(())
}

/// Parse an ASCII decimal rupee value (e.g. `"-942.10"` or `"12500.5"`) into exact `Paise(i64)`
/// using pure integer math (zero floats).
#[must_use]
pub fn parse_rupees_to_paise(raw: &str) -> Option<Paise> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let (neg, rest) = match s.as_bytes().first().copied() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let (w_str, f_str) = match rest.split_once('.') {
        Some((w, f)) => (w, f),
        None => (rest, ""),
    };
    let whole: i64 = if w_str.is_empty() {
        0
    } else {
        w_str.parse().ok()?
    };
    let fb = f_str.as_bytes();
    let mut frac = 0_i64;
    if let Some(&d0) = fb.first() {
        if !d0.is_ascii_digit() {
            return None;
        }
        frac += i64::from(d0 - b'0') * 10;
    }
    if let Some(&d1) = fb.get(1) {
        if !d1.is_ascii_digit() {
            return None;
        }
        frac += i64::from(d1 - b'0');
    }
    if let Some(&d2) = fb.get(2) {
        if !d2.is_ascii_digit() {
            return None;
        }
        if d2 >= b'5' {
            frac += 1;
        }
    }
    let total = whole.checked_mul(100)?.checked_add(frac)?;
    Some(Paise(if neg { -total } else { total }))
}

struct HashingReader<R: Read> {
    inner: R,
    sha: Sha256,
    blake: blake3::Hasher,
}

impl<R: Read> HashingReader<R> {
    fn new(inner: R) -> Self {
        Self {
            inner,
            sha: Sha256::new(),
            blake: blake3::Hasher::new(),
        }
    }

    fn finish(self) -> (String, String) {
        let sha_bytes = self.sha.finalize();
        let mut sha_hex = String::with_capacity(64);
        for b in sha_bytes {
            use core::fmt::Write as _;
            let _ = write!(sha_hex, "{b:02x}");
        }
        (sha_hex, self.blake.finalize().to_hex().to_string())
    }
}

impl<R: Read> Read for HashingReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        if n > 0 {
            self.sha.update(&buf[..n]);
            self.blake.update(&buf[..n]);
        }
        Ok(n)
    }
}

/// Stream a raw `.spn` XML reader with a single reusable `8 KiB` token buffer (`< 20 MB` RSS).
pub fn parse_span_xml_stream<R: Read>(reader: R) -> Result<SpanSnapshot, RmsError> {
    let mut xml = Reader::from_reader(BufReader::with_capacity(
        32 * 1024,
        HashingReader::new(reader),
    ));
    xml.config_mut().trim_text(true);

    let mut snap = SpanSnapshot::default();
    let mut buf = Vec::with_capacity(8 * 1024);

    let mut current_tag = String::new();
    let mut current_symbol = String::new();
    let mut in_contract = false;
    let mut scenarios = [Paise(0); SPAN_SCENARIO_COUNT];
    let mut scen_idx = 0_usize;
    let mut delta_1e4 = 10_000_i32;
    let mut som_rate = Paise(0);
    let mut spread_charge = Paise(0);

    loop {
        buf.clear();
        match xml.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let name = e.name();
                let tag: &str = name.as_ref();
                current_tag.clear();
                current_tag.push_str(tag);
                if matches!(tag, "fut" | "opt" | "futPf" | "oopPf") {
                    in_contract = true;
                    current_symbol.clear();
                    scenarios = [Paise(0); SPAN_SCENARIO_COUNT];
                    scen_idx = 0;
                    delta_1e4 = 10_000;
                    som_rate = Paise(0);
                    spread_charge = Paise(0);
                }
            }
            Ok(Event::End(ref e)) => {
                let name = e.name();
                let tag: &str = name.as_ref();
                if matches!(tag, "fut" | "opt" | "futPf" | "oopPf") && in_contract {
                    if !current_symbol.is_empty() && scen_idx > 0 {
                        let key = InstrumentKey::from_canonical_str(&current_symbol);
                        snap.risk_arrays.insert(
                            key,
                            SpanRiskArray {
                                symbol: current_symbol.clone(),
                                instrument_key: key,
                                scenarios_paise: scenarios,
                                composite_delta_1e4: delta_1e4,
                                som_rate_paise: som_rate,
                                inter_month_spread_paise: spread_charge,
                                exposure_rate_bps: 300,
                            },
                        );
                    }
                    in_contract = false;
                }
                current_tag.clear();
            }
            Ok(Event::Text(ref e)) => {
                let text: &str = e.as_ref();
                match current_tag.as_str() {
                    "date" => {
                        if let Ok(d) = text.trim().parse::<u32>() {
                            snap.effective_date_yyyymmdd = d;
                        }
                    }
                    "sym" | "name" | "pfCode" if in_contract => {
                        if current_symbol.is_empty() {
                            current_symbol.push_str(text.trim());
                        }
                    }
                    "a" if in_contract => {
                        if scen_idx < SPAN_SCENARIO_COUNT
                            && let Some(p) = parse_rupees_to_paise(text)
                        {
                            scenarios[scen_idx] = p;
                            scen_idx += 1;
                        }
                    }
                    "d" if in_contract => {
                        if let Some(p) = parse_rupees_to_paise(text) {
                            delta_1e4 = (p.0.saturating_mul(100)).clamp(-10_000, 10_000) as i32;
                        }
                    }
                    "somRate" if in_contract => {
                        if let Some(p) = parse_rupees_to_paise(text) {
                            som_rate = p;
                        }
                    }
                    "dSpread" if in_contract => {
                        if let Some(p) = parse_rupees_to_paise(text) {
                            spread_charge = p;
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(err) => return Err(RmsError::InvalidSpanXml(err.to_string())),
        }
    }

    let (sha_hex, blake_hex) = xml.into_inner().into_inner().finish();
    snap.sha256_hex = sha_hex;
    snap.blake3_hex = blake_hex;

    if snap.effective_date_yyyymmdd == 0 && snap.risk_arrays.is_empty() {
        return Err(RmsError::InvalidSpanXml(
            "no pointInTime date or risk arrays parsed".to_string(),
        ));
    }
    Ok(snap)
}

/// Stream an NCL/ICCL/MCXCCL `.spn.zip` archive without loading the uncompressed XML into RAM.
pub fn parse_span_zip_stream<R: Read + Seek>(reader: R) -> Result<SpanSnapshot, RmsError> {
    let mut archive = ZipArchive::new(reader).map_err(|e| RmsError::ZipError(e.to_string()))?;
    for idx in 0..archive.len() {
        let entry = archive
            .by_index(idx)
            .map_err(|e| RmsError::ZipError(e.to_string()))?;
        let name = entry
            .name()
            .map_err(|e| RmsError::ZipError(e.to_string()))?
            .into_owned();
        validate_zip_member(&name)?;
        if entry.is_dir() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".spn") || lower.ends_with(".xml") {
            return parse_span_xml_stream(entry);
        }
    }
    Err(RmsError::InvalidSpanXml(
        "no .spn or .xml member found inside zip".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    use zip::write::SimpleFileOptions;

    #[test]
    fn streams_spn_zip_into_exact_paise_16_scenario_arrays() {
        let xml = r#"<spanFile>
            <pointInTime><date>20261230</date></pointInTime>
            <fut>
                <sym>NFO:NIFTY:FUT:20261231:0:FUT</sym>
                <somRate>120.50</somRate>
                <dSpread>250.00</dSpread>
                <d>1.00</d>
                <ra>
                    <a>100.00</a><a>-95.50</a><a>250.25</a><a>-240.00</a>
                    <a>500.00</a><a>-480.00</a><a>750.00</a><a>-710.00</a>
                    <a>1200.00</a><a>-1150.00</a><a>1800.00</a><a>-1750.00</a>
                    <a>2500.00</a><a>-2450.00</a><a>3100.00</a><a>-3050.00</a>
                </ra>
            </fut>
        </spanFile>"#;

        let mut buf = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut buf);
            zw.start_file("nsccl.20261230.s.spn", SimpleFileOptions::default())
                .expect("start");
            zw.write_all(xml.as_bytes()).expect("write");
            zw.finish().expect("finish");
        }
        buf.set_position(0);

        let snap = parse_span_zip_stream(buf).expect("parse");
        assert_eq!(snap.effective_date_yyyymmdd, 20261230);
        assert_eq!(snap.sha256_hex.len(), 64);
        assert_eq!(snap.blake3_hex.len(), 64);
        let key = InstrumentKey::from_canonical_str("NFO:NIFTY:FUT:20261231:0:FUT");
        let arr = snap.risk_arrays.get(&key).expect("nifty array");
        assert_eq!(arr.scenarios_paise[0], Paise(10_000));
        assert_eq!(arr.scenarios_paise[1], Paise(-9_550));
        assert_eq!(arr.scenarios_paise[14], Paise(310_000));
        assert_eq!(arr.som_rate_paise, Paise(12_050));
        assert_eq!(arr.inter_month_spread_paise, Paise(25_000));
        assert_eq!(arr.composite_delta_1e4, 10_000);
    }

    #[test]
    fn rejects_zip_traversal_and_malformed_xml() {
        assert!(validate_zip_member("../escape.spn").is_err());
        assert!(validate_zip_member("/etc/passwd").is_err());
        assert!(parse_span_xml_stream(Cursor::new(b"<broken")).is_err());
    }
}
