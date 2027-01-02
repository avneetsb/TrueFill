//! Little-Endian `TFWL` binary WAL wire codec with Castagnoli CRC32C, exact 30-byte fixed header,
//! optional 32-byte `state_hash_checkpoint` footer, and torn-tail vs mid-file bit-rot recovery
//! (`tf-p2-f4-t5`, Kernel Sub-Spec §2.1–§2.4, `ARCH-01` pure zero-`std::fs`).

use thiserror::Error;

use crate::event::KernelEvent;

/// Literal 4-byte magic prefix `b"TFWL"` (`0x54, 0x46, 0x57, 0x4C`).
pub const TFWL_MAGIC: [u8; 4] = *b"TFWL";
/// Exact fixed WAL frame header size in bytes (`0..30`).
pub const TFWL_HEADER_BYTES: usize = 30;
/// Supported WAL format version (`flags & 0x00FF == 1`).
pub const TFWL_VERSION_V1: u16 = 1;
/// Hard maximum payload length (`16 MiB = 16_777_216`).
pub const TFWL_MAX_FRAME_BYTES: usize = 16_777_216;

/// `flags: u16` bitmask constants matching Kernel Sub-Spec §2.2 verbatim.
pub mod wal_flags {
    /// Low 8 bits: version (`1`).
    pub const VERSION_MASK: u16 = 0x00FF;
    /// Bit 8: 32-byte BLAKE3 `state_hash_checkpoint` immediately follows payload.
    pub const HAS_STATE_HASH: u16 = 0x0100;
    /// Bit 9: payload is Zstd-compressed.
    pub const ZSTD_PAYLOAD: u16 = 0x0200;
    /// Bits 10..=12: 3-bit priority `0..=7`.
    pub const PRIORITY_SHIFT: u16 = 10;
    /// Mask covering priority bits `10..=12`.
    pub const PRIORITY_MASK: u16 = 0x1C00;
    /// Bit 13: late tick clamped via `CLAMP_TS_AND_TAG`.
    pub const LATE_TICK_CLAMPED: u16 = 0x2000;
    /// Bits 14..=15: strictly `0b00` in v1.
    pub const RESERVED_MASK: u16 = 0xC000;
}

/// Pure zero-unsafe Castagnoli CRC32C (`0x82F6_3B78`, RFC 3720 / iSCSI) lookup table.
const CRC32C_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0_usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut j = 0;
        while j < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0x82F6_3B78;
            } else {
                crc >>= 1;
            }
            j += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

/// Compute Castagnoli CRC32C incrementally (`crc32c_append(0, b"123456789") == 0xE306_9283`).
#[inline]
#[must_use]
pub fn crc32c_append(crc: u32, data: &[u8]) -> u32 {
    let mut c = !crc;
    for &b in data {
        c = CRC32C_TABLE[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8);
    }
    !c
}

/// Decoded single `TFWL` binary WAL frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WalFrame {
    /// Monotonic shard sequence ID.
    pub seq_id: u64,
    /// Effective UTC nanosecond timestamp.
    pub ts_ns: i64,
    /// Bit-packed header flags (`version`, `HAS_STATE_HASH`, `priority`, `LATE_TICK_CLAMPED`).
    pub flags: u16,
    /// Decoded `KernelEvent` payload.
    pub event: KernelEvent,
    /// Optional trailing 32-byte BLAKE3 state hash checkpoint.
    pub state_hash_checkpoint: Option<[u8; 32]>,
}

/// Errors decoding an individual `TFWL` WAL frame.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum WalError {
    /// Frame shorter than expected header or body length.
    #[error("truncated TFWL frame")]
    Truncated,
    /// First 4 bytes did not match `b"TFWL"`.
    #[error("invalid TFWL magic")]
    BadMagic,
    /// Unsupported WAL version byte (`!= 1`).
    #[error("unsupported WAL version {0}")]
    UnsupportedWalVersion(u16),
    /// Reserved bits `14..=15` were non-zero.
    #[error("corrupt WAL header reserved flags {0:#06x}")]
    CorruptHeaderFlags(u16),
    /// Payload length `0` or exceeding `16 MiB`.
    #[error("invalid WAL frame_len {0}")]
    InvalidFrameLen(usize),
    /// Castagnoli CRC32C integrity mismatch.
    #[error("WAL CRC32C mismatch (expected {expected:#010x}, actual {actual:#010x})")]
    CrcMismatch {
        /// CRC stored in frame header.
        expected: u32,
        /// Recomputed CRC over frame bytes.
        actual: u32,
    },
    /// Header priority `0..=7` disagreed with decoded `event.priority()`.
    #[error("WAL header priority {header} != event priority {event}")]
    PriorityMismatch {
        /// Priority encoded in flags bits `10..=12`.
        header: u8,
        /// Priority returned by decoded event.
        event: u8,
    },
    /// Canonical payload encode/decode failure.
    #[error("WAL payload codec error: {0}")]
    Codec(String),
}

/// Outcome of scanning a `TFWL` segment buffer during crash recovery (Kernel Sub-Spec §2.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WalScanOutcome {
    /// All bytes parsed cleanly up to physical EOF.
    Clean {
        /// Decoded frames in exact shard sequence order.
        frames: Vec<WalFrame>,
        /// Last valid sequence ID (`0` if empty).
        last_seq_id: u64,
    },
    /// Torn power-loss write strictly at physical EOF -> caller MUST `ftruncate(valid_offset)`
    /// and force full Broker Gateway REST reconciliation before granting `Ready`.
    TruncateTail {
        /// All valid committed frames before the torn EOF tail.
        frames: Vec<WalFrame>,
        /// Exact byte offset to pass to `ftruncate`.
        valid_offset: usize,
        /// Number of torn tail bytes discarded.
        truncated_bytes: usize,
        /// Last valid sequence ID before truncation.
        last_seq_id: u64,
    },
    /// Mid-file disk bit-rot (another valid `b"TFWL"` magic exists after corrupt offset) or
    /// sequence-number gap -> HALT IMMEDIATELY in `HaltedMismatch` + fire `P0` alert!
    HaltedMismatch {
        /// Byte offset where mid-file corruption or sequence gap occurred.
        corrupt_offset: usize,
        /// Diagnostic detail.
        detail: String,
    },
}

/// Encode a single `KernelEvent` into exact little-endian `TFWL` wire bytes (`30 + L + [0|32]`).
pub fn encode_wal_frame(
    event: &KernelEvent,
    late_tick_clamped: bool,
    state_hash_checkpoint: Option<[u8; 32]>,
) -> Result<Vec<u8>, WalError> {
    let mut payload = Vec::new();
    ciborium::into_writer(event, &mut payload).map_err(|e| WalError::Codec(e.to_string()))?;
    let frame_len = payload.len();
    if frame_len == 0 || frame_len > TFWL_MAX_FRAME_BYTES {
        return Err(WalError::InvalidFrameLen(frame_len));
    }

    let prio = u16::from(event.priority() & 0x7);
    let mut flags = TFWL_VERSION_V1 | (prio << wal_flags::PRIORITY_SHIFT);
    if state_hash_checkpoint.is_some() {
        flags |= wal_flags::HAS_STATE_HASH;
    }
    if late_tick_clamped {
        flags |= wal_flags::LATE_TICK_CLAMPED;
    }

    let total_size = TFWL_HEADER_BYTES
        + frame_len
        + if state_hash_checkpoint.is_some() {
            32
        } else {
            0
        };
    let mut out = Vec::with_capacity(total_size);
    out.extend_from_slice(&TFWL_MAGIC);
    out.extend_from_slice(&(frame_len as u32).to_le_bytes());
    out.extend_from_slice(&event.seq_id().to_le_bytes());
    out.extend_from_slice(&event.ts_ns().to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes()); // CRC placeholder at 24..28
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&payload);
    if let Some(ref hash) = state_hash_checkpoint {
        out.extend_from_slice(hash);
    }

    // CRC32C covers: frame[4..24] || frame[28..30] || payload[0..L] || opt_state_hash[0..32].
    let mut crc = crc32c_append(0, &out[4..24]);
    crc = crc32c_append(crc, &out[28..]);
    out[24..28].copy_from_slice(&crc.to_le_bytes());
    Ok(out)
}

/// Decode one `TFWL` frame starting at `buf[0]`, returning `(WalFrame, bytes_consumed)`.
pub fn decode_wal_frame(buf: &[u8]) -> Result<(WalFrame, usize), WalError> {
    if buf.len() < TFWL_HEADER_BYTES {
        return Err(WalError::Truncated);
    }
    if buf[0..4] != TFWL_MAGIC {
        return Err(WalError::BadMagic);
    }
    let frame_len = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]) as usize;
    if frame_len == 0 || frame_len > TFWL_MAX_FRAME_BYTES {
        return Err(WalError::InvalidFrameLen(frame_len));
    }
    let seq_id = u64::from_le_bytes([
        buf[8], buf[9], buf[10], buf[11], buf[12], buf[13], buf[14], buf[15],
    ]);
    let ts_ns = i64::from_le_bytes([
        buf[16], buf[17], buf[18], buf[19], buf[20], buf[21], buf[22], buf[23],
    ]);
    let stored_crc = u32::from_le_bytes([buf[24], buf[25], buf[26], buf[27]]);
    let flags = u16::from_le_bytes([buf[28], buf[29]]);

    let version = flags & wal_flags::VERSION_MASK;
    if version != TFWL_VERSION_V1 {
        return Err(WalError::UnsupportedWalVersion(version));
    }
    if (flags & wal_flags::RESERVED_MASK) != 0 {
        return Err(WalError::CorruptHeaderFlags(flags));
    }

    let has_hash = (flags & wal_flags::HAS_STATE_HASH) != 0;
    let total_len = TFWL_HEADER_BYTES + frame_len + if has_hash { 32 } else { 0 };
    if buf.len() < total_len {
        return Err(WalError::Truncated);
    }

    let mut actual_crc = crc32c_append(0, &buf[4..24]);
    actual_crc = crc32c_append(actual_crc, &buf[28..total_len]);
    if actual_crc != stored_crc {
        return Err(WalError::CrcMismatch {
            expected: stored_crc,
            actual: actual_crc,
        });
    }

    let payload_slice = &buf[TFWL_HEADER_BYTES..TFWL_HEADER_BYTES + frame_len];
    let event: KernelEvent =
        ciborium::from_reader(payload_slice).map_err(|e| WalError::Codec(e.to_string()))?;
    let header_prio = ((flags & wal_flags::PRIORITY_MASK) >> wal_flags::PRIORITY_SHIFT) as u8;
    if header_prio != event.priority() {
        return Err(WalError::PriorityMismatch {
            header: header_prio,
            event: event.priority(),
        });
    }

    let state_hash_checkpoint = if has_hash {
        let mut h = [0u8; 32];
        h.copy_from_slice(&buf[TFWL_HEADER_BYTES + frame_len..total_len]);
        Some(h)
    } else {
        None
    };

    Ok((
        WalFrame {
            seq_id,
            ts_ns,
            flags,
            event,
            state_hash_checkpoint,
        },
        total_len,
    ))
}

/// Scan an entire `TFWL` WAL segment distinguishing clean EOF, torn EOF tail (`TruncateTail`),
/// and mid-file bit-rot / sequence gaps (`HaltedMismatch`).
#[must_use]
pub fn scan_and_recover_wal(bytes: &[u8]) -> WalScanOutcome {
    let mut frames = Vec::new();
    let mut offset = 0_usize;
    let mut last_seq_id = 0_u64;

    while offset < bytes.len() {
        match decode_wal_frame(&bytes[offset..]) {
            Ok((frame, consumed)) => {
                if !frames.is_empty() && frame.seq_id != last_seq_id.saturating_add(1) {
                    return WalScanOutcome::HaltedMismatch {
                        corrupt_offset: offset,
                        detail: format!(
                            "WAL sequence gap: expected {}, observed {}",
                            last_seq_id.saturating_add(1),
                            frame.seq_id
                        ),
                    };
                }
                last_seq_id = frame.seq_id;
                frames.push(frame);
                offset += consumed;
            }
            Err(err) => {
                // Check whether another valid TFWL magic header exists downstream (mid-file bit-rot!).
                let tail = &bytes[offset..];
                let has_later_magic =
                    tail.len() > 4 && tail[4..].windows(4).any(|w| w == TFWL_MAGIC);
                if has_later_magic {
                    return WalScanOutcome::HaltedMismatch {
                        corrupt_offset: offset,
                        detail: format!("mid-file WAL bit-rot detected at offset {offset}: {err}"),
                    };
                }
                return WalScanOutcome::TruncateTail {
                    frames,
                    valid_offset: offset,
                    truncated_bytes: bytes.len().saturating_sub(offset),
                    last_seq_id,
                };
            }
        }
    }

    WalScanOutcome::Clean {
        frames,
        last_seq_id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::{BrokerId, InstrumentKey, OrderIntent, Paise, Price};
    use tf_governance::kill_switch::KillMode;
    use tf_oms::fsm::Side;

    #[test]
    fn castagnoli_crc32c_matches_rfc3720_vector() {
        assert_eq!(crc32c_append(0, b"123456789"), 0xE306_9283);
    }

    #[test]
    fn wal_encodes_30b_header_truncates_torn_eof_and_halts_on_midfile_bitrot() {
        let e1 = KernelEvent::KillLatch {
            ts_ns: 1_000,
            seq_id: 1,
            mode: KillMode::ArmedClear,
            latch_epoch: 0,
        };
        let e2 = KernelEvent::Fill {
            ts_ns: 2_000,
            seq_id: 2,
            strategy_slot: 1,
            broker_id: BrokerId::Dhan,
            instrument_key: InstrumentKey(5),
            side: Side::Buy,
            qty: 75,
            fill_price: Price(1_000_000),
            intent: OrderIntent::Opening,
            charges_paise: Paise(100),
        };
        let e3 = KernelEvent::Timer {
            ts_ns: 3_000,
            seq_id: 3,
            timer_kind: "HEARTBEAT".to_string(),
        };

        let f1 = encode_wal_frame(&e1, false, Some([0x11; 32])).expect("f1");
        let f2 = encode_wal_frame(&e2, false, Some([0x22; 32])).expect("f2");
        let f3 = encode_wal_frame(&e3, true, None).expect("f3");

        // Verify exact 30-byte header magic & flags.
        assert_eq!(&f1[0..4], b"TFWL");
        let flags3 = u16::from_le_bytes([f3[28], f3[29]]);
        assert_eq!(flags3 & wal_flags::VERSION_MASK, 1);
        assert_ne!(flags3 & wal_flags::LATE_TICK_CLAMPED, 0);
        assert_eq!(
            (flags3 & wal_flags::PRIORITY_MASK) >> wal_flags::PRIORITY_SHIFT,
            5
        );

        // 1. Clean 3-frame segment.
        let mut full = Vec::new();
        full.extend_from_slice(&f1);
        full.extend_from_slice(&f2);
        full.extend_from_slice(&f3);
        assert!(matches!(
            scan_and_recover_wal(&full),
            WalScanOutcome::Clean {
                ref frames,
                last_seq_id: 3,
            } if frames.len() == 3
                && frames[0].state_hash_checkpoint == Some([0x11; 32])
                && frames[2].state_hash_checkpoint.is_none()
        ));

        // 2. Torn EOF tail (chop last 10 bytes of frame 3) -> TruncateTail at f1+f2 boundary!
        let torn = &full[..full.len() - 10];
        let expected_valid = f1.len() + f2.len();
        let expected_trunc = f3.len() - 10;
        assert!(matches!(
            scan_and_recover_wal(torn),
            WalScanOutcome::TruncateTail {
                ref frames,
                valid_offset,
                truncated_bytes,
                last_seq_id: 2,
            } if frames.len() == 2
                && valid_offset == expected_valid
                && truncated_bytes == expected_trunc
        ));

        // 3. Mid-file bit-rot in frame 1 (frames 2 and 3 still exist downstream) -> HaltedMismatch!
        let mut bitrot = full.clone();
        bitrot[TFWL_HEADER_BYTES + 2] ^= 0x80;
        assert!(matches!(
            scan_and_recover_wal(&bitrot),
            WalScanOutcome::HaltedMismatch {
                corrupt_offset: 0,
                ..
            }
        ));
    }
}
