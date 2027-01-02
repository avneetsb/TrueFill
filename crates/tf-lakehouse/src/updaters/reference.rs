//! Automated updaters #9 (FII/DII participant OI stamped `19:30 IST`), #10 (India VIX EOD
//! `[5.0, 95.0]` sanity guard), #11 (all 3 segment-locked broker daily instrument masters: Dhan
//! F&O, Zerodha EQ, Fyers MCX -> canonical 6-part `InstrumentId` / BLAKE3 `InstrumentKey(u64)`),
//! and #14 (immutable Jan 31 2018 FMV seed + monthly BLAKE3/SHA-256 tamper verifier) (`tf-p1-f7-t5`).

use std::collections::BTreeMap;

use app_core::{AppError, AppResult};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tf_core::BrokerId;
use tf_core::instrument::{Exchange, InstrumentId, InstrumentKey, InstrumentKind, Segment};
use tf_rules::calendar::{hms, ist_date_sec_to_utc_ns};

/// Minimum valid India VIX in `1e-4` units (`5.0` = `50_000`).
pub const INDIA_VIX_MIN_1E4: i64 = 50_000;
/// Maximum valid India VIX in `1e-4` units (`95.0` = `950_000`).
pub const INDIA_VIX_MAX_1E4: i64 = 950_000;

/// Parsed FII/DII participant OI row with mandatory PIT availability timestamp
/// (`available_at_ts_ns = max(fetch_ts_ns, trading_date 19:30:00 IST)`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParticipantOiSnapshot {
    /// Trading date.
    pub trade_date: NaiveDate,
    /// PIT-safe availability timestamp (`>= trading_date 19:30:00 IST`).
    pub available_at_ts_ns: i64,
    /// FII net index futures contracts (`long - short`).
    pub fii_fut_idx_net: i64,
    /// DII net index futures contracts.
    pub dii_fut_idx_net: i64,
    /// Client net index futures contracts.
    pub client_fut_idx_net: i64,
    /// Pro net index futures contracts.
    pub pro_fut_idx_net: i64,
}

/// Parse `fao_participant_oi_{DDMMYYYY}.csv` verifying the 4-row `Total` identity (`Client + DII +
/// FII + Pro == Total` -> net sum == 0) and stamping PIT `available_at_ts_ns`.
pub fn parse_fii_dii_participant_oi(
    trade_date: NaiveDate,
    fetch_ts_ns: i64,
    csv_body: &str,
) -> AppResult<ParticipantOiSnapshot> {
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(csv_body.as_bytes());
    let mut nets: BTreeMap<String, i64> = BTreeMap::new();
    for rec in rdr.records() {
        let rec =
            rec.map_err(|e| AppError::Validation(format!("participant OI csv error: {e}")))?;
        let cat = rec.get(0).unwrap_or_default().trim().to_ascii_uppercase();
        let long: i64 = rec
            .get(1)
            .unwrap_or_default()
            .trim()
            .parse()
            .map_err(|_| AppError::Validation(format!("bad long value for {cat}")))?;
        let short: i64 = rec
            .get(2)
            .unwrap_or_default()
            .trim()
            .parse()
            .map_err(|_| AppError::Validation(format!("bad short value for {cat}")))?;
        nets.insert(cat, long - short);
    }

    let client = *nets
        .get("CLIENT")
        .ok_or_else(|| AppError::Validation("missing CLIENT row".into()))?;
    let dii = *nets
        .get("DII")
        .ok_or_else(|| AppError::Validation("missing DII row".into()))?;
    let fii = *nets
        .get("FII")
        .ok_or_else(|| AppError::Validation("missing FII row".into()))?;
    let pro = *nets
        .get("PRO")
        .ok_or_else(|| AppError::Validation("missing PRO row".into()))?;
    let total = *nets
        .get("TOTAL")
        .ok_or_else(|| AppError::Validation("missing TOTAL row".into()))?;

    if client + dii + fii + pro != total {
        return Err(AppError::Validation(
            "FII/DII participant OI 4-row Total identity mismatch".into(),
        ));
    }

    let pit_1930_ist = ist_date_sec_to_utc_ns(trade_date, hms(19, 30, 0));
    Ok(ParticipantOiSnapshot {
        trade_date,
        available_at_ts_ns: fetch_ts_ns.max(pit_1930_ist),
        fii_fut_idx_net: fii,
        dii_fut_idx_net: dii,
        client_fut_idx_net: client,
        pro_fut_idx_net: pro,
    })
}

/// Validate India VIX EOD print against `[5.0, 95.0]` (`50_000..=950_000` in `1e-4` units).
pub fn validate_india_vix_1e4(vix_1e4: i64) -> AppResult<i64> {
    if !(INDIA_VIX_MIN_1E4..=INDIA_VIX_MAX_1E4).contains(&vix_1e4) {
        return Err(AppError::Validation(format!(
            "India VIX out of sanity bounds [5.0, 95.0]: {vix_1e4}"
        )));
    }
    Ok(vix_1e4)
}

/// Resolved broker token mapping row ready for atomic `broker_token_map` upsert.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokerTokenMapping {
    /// Segment-locked broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: BrokerId,
    /// Native broker instrument/security token.
    pub broker_token: String,
    /// Canonical 6-part instrument ID.
    pub canonical_id: String,
    /// Deterministic BLAKE3 `InstrumentKey(u64)`.
    pub instrument_key: InstrumentKey,
    /// Contract lot size cross-checked against market rules.
    pub lot_size: u32,
}

/// Parse one segment-locked broker master CSV (`Dhan` F&O, `Zerodha` EQ, `Fyers` MCX) into
/// canonical 6-part [`InstrumentId`] -> BLAKE3 [`InstrumentKey`].
pub fn parse_broker_master_csv(
    broker_id: BrokerId,
    csv_body: &str,
) -> AppResult<Vec<BrokerTokenMapping>> {
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(csv_body.as_bytes());
    let mut out = Vec::new();
    for rec in rdr.records() {
        let rec = rec.map_err(|e| AppError::Validation(format!("broker master csv error: {e}")))?;
        let token = rec.get(0).unwrap_or_default().trim().to_string();
        let exchange: Exchange = rec
            .get(1)
            .unwrap_or_default()
            .trim()
            .parse()
            .map_err(|e| AppError::Validation(format!("master exchange parse: {e}")))?;
        let underlying = rec.get(2).unwrap_or_default().trim().to_ascii_uppercase();
        let segment: Segment = rec
            .get(3)
            .unwrap_or_default()
            .trim()
            .parse()
            .map_err(|e| AppError::Validation(format!("master segment parse: {e}")))?;
        let exp_raw = rec.get(4).unwrap_or_default().trim();
        let expiry = if exp_raw.eq_ignore_ascii_case("PERP") || exp_raw.is_empty() {
            None
        } else {
            Some(
                exp_raw
                    .parse::<u32>()
                    .map_err(|_| AppError::Validation(format!("invalid expiry {exp_raw}")))?,
            )
        };
        let strike_1e4: i64 = rec
            .get(5)
            .unwrap_or_default()
            .trim()
            .parse()
            .map_err(|_| AppError::Validation("invalid strike_1e4".into()))?;
        let kind: InstrumentKind = rec
            .get(6)
            .unwrap_or_default()
            .trim()
            .parse()
            .map_err(|e| AppError::Validation(format!("master kind parse: {e}")))?;
        let lot_size: u32 = rec
            .get(7)
            .unwrap_or_default()
            .trim()
            .parse()
            .map_err(|_| AppError::Validation("invalid lot_size".into()))?;

        let id = InstrumentId::new(exchange, underlying, segment, expiry, strike_1e4, kind)
            .map_err(|e| AppError::Validation(e.to_string()))?;
        let key = id.key();
        out.push(BrokerTokenMapping {
            broker_id,
            broker_token: token,
            canonical_id: id.to_string(),
            instrument_key: key,
            lot_size,
        });
    }
    Ok(out)
}

/// Immutable Sec 112A Jan 31, 2018 Fair Market Value row (`grandfathered_fmv_20180131`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrandfatheredFmvRow {
    /// 12-character ISIN (`INE...`).
    pub isin: String,
    /// Closing/high FMV on 2018-01-31 in exact `1e-4` INR.
    pub fmv_1e4: i64,
}

/// Compute canonical full-table `(blake3_hex, sha256_hex)` integrity digest over sorted
/// `grandfathered_fmv_20180131` rows (`Updater #14`: monthly tamper check firing `P0` on drift).
#[must_use]
pub fn compute_fmv_20180131_digests(rows: &[GrandfatheredFmvRow]) -> (String, String) {
    let mut sorted = rows.to_vec();
    sorted.sort_by(|a, b| a.isin.cmp(&b.isin));
    let mut b3 = blake3::Hasher::new();
    let mut s256 = Sha256::new();
    b3.update(b"TF_FMV_20180131_V1\0");
    s256.update(b"TF_FMV_20180131_V1\0");
    for r in &sorted {
        b3.update(r.isin.as_bytes());
        b3.update(b"|");
        b3.update(&r.fmv_1e4.to_le_bytes());
        s256.update(r.isin.as_bytes());
        s256.update(b"|");
        s256.update(r.fmv_1e4.to_le_bytes());
    }
    let b3_hex = b3.finalize().to_hex().to_string();
    let s256_bytes = s256.finalize();
    let mut s256_hex = String::with_capacity(64);
    for b in s256_bytes {
        use std::fmt::Write;
        let _ = write!(&mut s256_hex, "{b:02x}");
    }
    (b3_hex, s256_hex)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fii_pit_five_masters_and_fmv_hash() {
        // 1. Updater #9 FII/DII 4-row Total identity + PIT clamp to >= 19:30 IST.
        let day = NaiveDate::from_ymd_opt(2026, 12, 30).expect("day");
        let early_fetch = ist_date_sec_to_utc_ns(day, hms(18, 0, 0));
        let pit_1930 = ist_date_sec_to_utc_ns(day, hms(19, 30, 0));
        let oi_csv = "Category,Long,Short\nClient,1000,900\nDII,500,600\nFII,800,700\nPro,300,400\nTotal,2600,2600\n";
        let snap = parse_fii_dii_participant_oi(day, early_fetch, oi_csv).expect("parse fii/dii");
        assert_eq!(snap.available_at_ts_ns, pit_1930);
        assert_eq!(snap.fii_fut_idx_net, 100);
        assert_eq!(snap.dii_fut_idx_net, -100);

        // 2. Updater #10 India VIX sanity bounds [5.0, 95.0].
        assert_eq!(validate_india_vix_1e4(142_500).expect("valid vix"), 142_500);
        assert!(validate_india_vix_1e4(40_000).is_err());
        assert!(validate_india_vix_1e4(960_000).is_err());

        // 3. Updater #11 all 3 segment-locked broker masters (Dhan F&O, Zerodha EQ, Fyers MCX)
        // resolve deterministic canonical InstrumentId -> BLAKE3 InstrumentKey(u64).
        let dhan_csv = "token,exchange,underlying,segment,expiry,strike_1e4,kind,lot\n49081,NFO,NIFTY,OPT,20261231,245000000,CE,75\n";
        let zerodha_csv = "token,exchange,underlying,segment,expiry,strike_1e4,kind,lot\n738561,NSE,RELIANCE,EQ,PERP,0,EQ,1\n";
        let fyers_csv = "token,exchange,underlying,segment,expiry,strike_1e4,kind,lot\nMCX:CRUDEOIL27JANFUT,MCX,CRUDEOIL,COM,20270119,0,FUT,100\n";

        let m_dhan = parse_broker_master_csv(BrokerId::Dhan, dhan_csv).expect("dhan master");
        let m_zerodha =
            parse_broker_master_csv(BrokerId::Zerodha, zerodha_csv).expect("zerodha master");
        let m_fyers = parse_broker_master_csv(BrokerId::Fyers, fyers_csv).expect("fyers master");
        assert_eq!(
            m_dhan[0].canonical_id,
            "NFO:NIFTY:OPT:20261231:245000000:CE"
        );
        assert_eq!(
            m_dhan[0].instrument_key,
            InstrumentKey::from_canonical_str("NFO:NIFTY:OPT:20261231:245000000:CE")
        );
        assert_eq!(m_zerodha[0].canonical_id, "NSE:RELIANCE:EQ:PERP:0:EQ");
        assert_eq!(m_fyers[0].canonical_id, "MCX:CRUDEOIL:COM:20270119:0:FUT");

        // 4. Updater #14 Jan 31 2018 FMV digest stability + tamper detection.
        let rows = vec![
            GrandfatheredFmvRow {
                isin: "INE002A01018".to_string(),
                fmv_1e4: 9_614_000,
            },
            GrandfatheredFmvRow {
                isin: "INE040A01034".to_string(),
                fmv_1e4: 10_040_000,
            },
        ];
        let (b3_1, s256_1) = compute_fmv_20180131_digests(&rows);
        let (b3_2, s256_2) = compute_fmv_20180131_digests(&[rows[1].clone(), rows[0].clone()]);
        assert_eq!(b3_1, b3_2);
        assert_eq!(s256_1, s256_2);

        let mut tampered = rows;
        tampered[0].fmv_1e4 += 1;
        let (b3_tampered, _) = compute_fmv_20180131_digests(&tampered);
        assert_ne!(b3_1, b3_tampered);
    }
}
