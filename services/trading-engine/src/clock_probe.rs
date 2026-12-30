//! Pure-Rust RFC 4330 SNTP v4 NTP clock-skew probe (`tf-p2-f12-t6`, `#![forbid(unsafe_code)]`):
//! - `<= 250 ms`: `Healthy`
//! - `> 250 ms` and `<= 1_000 ms`: `WarnP2` (emit C12 P2 alert + log incident)
//! - `> 1_000 ms`: `HaltNewEntriesP1` (block new entries + emit C12 P1 alert).

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Warning skew threshold (`250 ms`).
pub const NTP_SKEW_WARN_MS: i64 = 250;
/// Hard entry-halt skew threshold (`1_000 ms`).
pub const NTP_SKEW_HALT_MS: i64 = 1_000;
/// Exact RFC 4330 SNTP v4 UDP packet length (`48 bytes`).
pub const SNTP_PACKET_BYTES: usize = 48;
/// Seconds between NTP epoch (1900-01-01) and Unix epoch (1970-01-01).
pub const NTP_UNIX_EPOCH_DELTA_SECS: i64 = 2_208_988_800;

/// Errors decoding an RFC 4330 SNTP v4 server response.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ClockProbeError {
    /// Datagram length did not equal 48 bytes.
    #[error("invalid SNTP packet length {0}; expected 48")]
    InvalidPacketLength(usize),
    /// Server reported Kiss-o'-Death (`stratum == 0`) or unsynchronized (`LI == 3`).
    #[error("SNTP server unsynchronized (li={li}, stratum={stratum})")]
    UnsynchronizedServer {
        /// Leap indicator bits (`3` = alarm/unsynchronized).
        li: u8,
        /// Stratum byte (`0` = Kiss-o'-Death / unspecified).
        stratum: u8,
    },
}

/// Actionable clock-skew classification consumed by C09 reconnect barrier & C12 alerting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NtpSkewVerdict {
    /// `|offset_ms| <= 250 ms` — safe for live entries.
    Healthy {
        /// Signed offset in milliseconds.
        offset_ms: i64,
    },
    /// `250 ms < |offset_ms| <= 1_000 ms` — emit C12 P2 warning, continue monitoring.
    WarnP2 {
        /// Signed offset in milliseconds.
        offset_ms: i64,
    },
    /// `|offset_ms| > 1_000 ms` — block new entries (`HALT_NEW_ENTRIES`) + emit C12 P1 alert!
    HaltNewEntriesP1 {
        /// Signed offset in milliseconds.
        offset_ms: i64,
    },
}

impl NtpSkewVerdict {
    /// Returns `true` iff clock skew is below the hard `1_000 ms` entry-block cutoff.
    #[must_use]
    pub const fn allows_new_entries(self) -> bool {
        !matches!(self, Self::HaltNewEntriesP1 { .. })
    }
}

/// Classify a measured signed clock offset (`offset_ms`) against `250 ms` / `1_000 ms` cutoffs.
#[must_use]
pub const fn classify_ntp_skew(offset_ms: i64) -> NtpSkewVerdict {
    let abs_ms = offset_ms.saturating_abs();
    if abs_ms > NTP_SKEW_HALT_MS {
        NtpSkewVerdict::HaltNewEntriesP1 { offset_ms }
    } else if abs_ms > NTP_SKEW_WARN_MS {
        NtpSkewVerdict::WarnP2 { offset_ms }
    } else {
        NtpSkewVerdict::Healthy { offset_ms }
    }
}

/// Encode a 48-byte RFC 4330 SNTP v4 client request (`LI=0, VN=4, Mode=3`).
#[must_use]
pub fn encode_sntp_v4_request(tx_unix_ms: i64) -> [u8; SNTP_PACKET_BYTES] {
    let mut pkt = [0u8; SNTP_PACKET_BYTES];
    pkt[0] = (4 << 3) | 3; // VN=4, Mode=3 (client)
    write_ntp_timestamp(&mut pkt[40..48], tx_unix_ms);
    pkt
}

/// Decode a 48-byte RFC 4330 SNTP v4 server response and compute exact signed offset in ms:
/// `offset = ((t2 - t1) + (t3 - t4)) / 2`.
pub fn parse_sntp_v4_response(
    pkt: &[u8],
    t1_client_tx_unix_ms: i64,
    t4_client_rx_unix_ms: i64,
) -> Result<(i64, NtpSkewVerdict), ClockProbeError> {
    if pkt.len() != SNTP_PACKET_BYTES {
        return Err(ClockProbeError::InvalidPacketLength(pkt.len()));
    }
    let li = pkt[0] >> 6;
    let stratum = pkt[1];
    if li == 3 || stratum == 0 {
        return Err(ClockProbeError::UnsynchronizedServer { li, stratum });
    }
    let t2_server_rx_ms = read_ntp_timestamp_unix_ms(&pkt[32..40]);
    let t3_server_tx_ms = read_ntp_timestamp_unix_ms(&pkt[40..48]);

    let offset_ms =
        ((t2_server_rx_ms - t1_client_tx_unix_ms) + (t3_server_tx_ms - t4_client_rx_unix_ms)) / 2;
    Ok((offset_ms, classify_ntp_skew(offset_ms)))
}

fn write_ntp_timestamp(dst: &mut [u8], unix_ms: i64) {
    let secs = (unix_ms / 1_000).saturating_add(NTP_UNIX_EPOCH_DELTA_SECS);
    let rem_ms = (unix_ms.rem_euclid(1_000)) as u64;
    let frac = ((rem_ms << 32) / 1_000) as u32;
    let secs_u32 = u32::try_from(secs.max(0)).unwrap_or(0);
    dst[0..4].copy_from_slice(&secs_u32.to_be_bytes());
    dst[4..8].copy_from_slice(&frac.to_be_bytes());
}

fn read_ntp_timestamp_unix_ms(src: &[u8]) -> i64 {
    let secs = u32::from_be_bytes([src[0], src[1], src[2], src[3]]);
    let frac = u32::from_be_bytes([src[4], src[5], src[6], src[7]]);
    let unix_secs = i64::from(secs) - NTP_UNIX_EPOCH_DELTA_SECS;
    let frac_ms = ((u64::from(frac) * 1_000) >> 32) as i64;
    unix_secs.saturating_mul(1_000).saturating_add(frac_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_server_reply(t2_ms: i64, t3_ms: i64) -> [u8; SNTP_PACKET_BYTES] {
        let mut pkt = [0u8; SNTP_PACKET_BYTES];
        pkt[0] = (4 << 3) | 4; // LI=0, VN=4, Mode=4 (server)
        pkt[1] = 2; // Stratum 2
        write_ntp_timestamp(&mut pkt[32..40], t2_ms);
        write_ntp_timestamp(&mut pkt[40..48], t3_ms);
        pkt
    }

    #[test]
    fn evaluates_sntp_v4_skew_thresholds_at_250ms_and_1000ms() {
        let t1 = 1_735_000_000_000_i64;
        let req = encode_sntp_v4_request(t1);
        assert_eq!(req[0], 0x23);

        // 1. Healthy: 10 ms skew.
        let reply_ok = build_server_reply(t1 + 15, t1 + 17);
        let (off_ok, v_ok) = parse_sntp_v4_response(&reply_ok, t1, t1 + 12).expect("ok");
        assert!((off_ok - 10).abs() <= 1);
        assert!(matches!(v_ok, NtpSkewVerdict::Healthy { .. }));
        assert!(v_ok.allows_new_entries());

        // 2. Warning P2: 400 ms skew (> 250 ms, <= 1000 ms).
        let reply_warn = build_server_reply(t1 + 405, t1 + 407);
        let (_, v_warn) = parse_sntp_v4_response(&reply_warn, t1, t1 + 12).expect("warn");
        assert!(matches!(v_warn, NtpSkewVerdict::WarnP2 { .. }));
        assert!(v_warn.allows_new_entries());

        // 3. Hard Halt P1: -1_350 ms skew (> 1000 ms -> blocks new entries!).
        let reply_halt = build_server_reply(t1 - 1_345, t1 - 1_343);
        let (_, v_halt) = parse_sntp_v4_response(&reply_halt, t1, t1 + 12).expect("halt");
        assert!(matches!(v_halt, NtpSkewVerdict::HaltNewEntriesP1 { .. }));
        assert!(!v_halt.allows_new_entries());

        // 4. Unsynchronized stratum=0 rejected cleanly.
        let mut kod = reply_ok;
        kod[1] = 0;
        assert!(matches!(
            parse_sntp_v4_response(&kod, t1, t1 + 10),
            Err(ClockProbeError::UnsynchronizedServer { stratum: 0, .. })
        ));
    }
}
