//! CRC32C-framed local NVMe spill WAL sustaining `60 s+` Postgres outages with zero dropped
//! `taken = true` trades and `>= 10_000 events/s` idempotent drain replay (`tf-p3-f6-t4`).
//!
//! Reuses `tf_kernel::wal::crc32c_append` directly so decision ledger and kernel share one Castagnoli CRC32C
//! implementation (`RACE-16`).

use std::collections::BTreeSet;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use tf_kernel::wal::crc32c_append;
use thiserror::Error;
use uuid::Uuid;

use crate::ingestion::ring_emitter::LedgerPersistEvent;

/// Frame magic for Decision Ledger NVMe spill WAL (`b"TFSW"`).
pub const SPILL_WAL_MAGIC: [u8; 4] = *b"TFSW";
/// Current frame format version (`1`).
pub const SPILL_WAL_VERSION: u16 = 1;
/// Fixed header bytes: `magic(4) + version(2) + taken(1) + reserved(1) + len(4) + crc32c(4) = 16`.
pub const SPILL_HEADER_BYTES: usize = 16;
/// Default maximum spill capacity (`4_096 MiB` = `4 GiB`).
pub const WAL_SPILL_MAX_BYTES: u64 = 4_096 * 1024 * 1024;
/// Warning threshold (`85%`) emitting `P1` alert (`LEDGER_WAL_SPILL_HIGH`).
pub const WAL_SPILL_WARN_PCT: u64 = 85;
/// Hard per-frame payload cap (`4 MiB`) preventing corrupted length fields from OOMing replay.
pub const MAX_SPILL_PAYLOAD_BYTES: usize = 4 * 1024 * 1024;
/// Alert code emitted at `>= 85%` spill utilization.
pub const ALERT_LEDGER_WAL_SPILL_HIGH: &str = "LEDGER_WAL_SPILL_HIGH";

/// Errors raised by [`NvmeSpillWal`].
#[derive(Debug, Error)]
pub enum SpillWalError {
    /// Underlying filesystem error.
    #[error("spill WAL IO error: {0}")]
    Io(#[from] std::io::Error),
    /// CBOR payload serialization or deserialization failed.
    #[error("spill WAL CBOR error: {0}")]
    Codec(String),
    /// Corrupt frame magic, version, length, or Castagnoli CRC32C mismatch.
    #[error("spill WAL frame corruption at offset {offset}: {detail}")]
    CorruptFrame {
        /// Byte offset in segment file.
        offset: u64,
        /// Diagnostic detail.
        detail: String,
    },
    /// Downstream database apply callback failed during drain; offset NOT advanced.
    #[error("spill WAL drain apply error: {0}")]
    Apply(String),
}

/// Outcome returned when appending one [`LedgerPersistEvent`] to the spill WAL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpillAppendOutcome {
    /// Appended cleanly below `85%` capacity.
    Appended {
        /// Utilization percentage (`0..=84`).
        util_pct: u64,
    },
    /// Appended at `>= 85%` capacity -> caller MUST emit `tf.alerts.emit.p1` (`LEDGER_WAL_SPILL_HIGH`).
    AppendedWarn85 {
        /// Utilization percentage (`85..=100`).
        util_pct: u64,
    },
    /// Spill reached `100%` soft cap — dropped non-essential skipped signal (`taken == false`)
    /// to preserve buffer headroom strictly for `100%` of `taken == true` trades.
    DroppedSkippedAtCap,
}

/// Summary returned after an idempotent drain replay pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpillDrainReport {
    /// Total valid frames scanned from the WAL.
    pub frames_scanned: u64,
    /// Unique events applied cleanly.
    pub events_applied: u64,
    /// Duplicate `(decision_id, seq_no)` frames skipped idempotently.
    pub duplicates_skipped: u64,
    /// Final committed byte offset.
    pub committed_offset: u64,
}

/// Encode one [`LedgerPersistEvent`] into a CRC32C-checked spill frame.
pub fn encode_spill_frame(event: &LedgerPersistEvent) -> Result<Vec<u8>, SpillWalError> {
    let mut payload = Vec::new();
    ciborium::into_writer(event, &mut payload).map_err(|e| SpillWalError::Codec(e.to_string()))?;
    if payload.is_empty() || payload.len() > MAX_SPILL_PAYLOAD_BYTES {
        return Err(SpillWalError::Codec(format!(
            "invalid spill payload length {}",
            payload.len()
        )));
    }
    let len_u32 = u32::try_from(payload.len())
        .map_err(|_| SpillWalError::Codec("payload length overflow".to_string()))?;
    let taken_byte: u8 = u8::from(event.taken);
    let mut frame = Vec::with_capacity(SPILL_HEADER_BYTES + payload.len());
    frame.extend_from_slice(&SPILL_WAL_MAGIC);
    frame.extend_from_slice(&SPILL_WAL_VERSION.to_le_bytes());
    frame.push(taken_byte);
    frame.push(0_u8);
    frame.extend_from_slice(&len_u32.to_le_bytes());
    let crc = crc32c_append(0, &frame);
    let crc = crc32c_append(crc, &payload);
    frame.extend_from_slice(&crc.to_le_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}

/// Local fsynced CRC32C NVMe spill WAL supporting outage buffering and idempotent drain replay.
pub struct NvmeSpillWal {
    path: PathBuf,
    max_bytes: u64,
    committed_offset: u64,
    written_bytes: u64,
    fsync_on_write: bool,
    file: File,
}

impl NvmeSpillWal {
    /// Open or create a spill WAL file at `path` with explicit soft capacity cap `max_bytes`.
    pub fn open(
        path: impl AsRef<Path>,
        max_bytes: u64,
        fsync_on_write: bool,
    ) -> Result<Self, SpillWalError> {
        let path_buf = path.as_ref().to_path_buf();
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&path_buf)?;
        let len = file.metadata()?.len();
        Ok(Self {
            path: path_buf,
            max_bytes: max_bytes.max(1_024),
            committed_offset: 0,
            written_bytes: len,
            fsync_on_write,
            file,
        })
    }

    /// Backing WAL path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Current committed drain byte offset.
    #[must_use]
    pub const fn committed_offset(&self) -> u64 {
        self.committed_offset
    }

    /// Current utilization percentage against `max_bytes` (`0..=100`).
    #[must_use]
    pub const fn utilization_pct(&self) -> u64 {
        let pct = self.written_bytes.saturating_mul(100) / self.max_bytes;
        if pct > 100 { 100 } else { pct }
    }

    /// Append one [`LedgerPersistEvent`].
    ///
    /// - At `>= 100%` soft cap: drops `taken == false` skipped signals while ALWAYS persisting
    ///   `taken == true` trades into reserved emergency headroom (`0` lost fills).
    /// - At `>= 85%`: returns [`SpillAppendOutcome::AppendedWarn85`] to fire `LEDGER_WAL_SPILL_HIGH`.
    pub fn append(
        &mut self,
        event: &LedgerPersistEvent,
    ) -> Result<SpillAppendOutcome, SpillWalError> {
        if !event.taken && self.written_bytes >= self.max_bytes {
            return Ok(SpillAppendOutcome::DroppedSkippedAtCap);
        }
        let frame = encode_spill_frame(event)?;
        self.file.seek(SeekFrom::End(0))?;
        self.file.write_all(&frame)?;
        if self.fsync_on_write {
            self.file.sync_data()?;
        }
        self.written_bytes = self.written_bytes.saturating_add(frame.len() as u64);
        let util_pct = self.utilization_pct();
        if util_pct >= WAL_SPILL_WARN_PCT {
            Ok(SpillAppendOutcome::AppendedWarn85 { util_pct })
        } else {
            Ok(SpillAppendOutcome::Appended { util_pct })
        }
    }

    /// Drain all uncommitted frames in strict FIFO order, advancing `committed_offset` ONLY
    /// after `apply_fn` commits cleanly. Deduplicates by `(decision_id, seq_no)` idempotently.
    pub fn drain_idempotent<F>(
        &mut self,
        mut apply_fn: F,
    ) -> Result<SpillDrainReport, SpillWalError>
    where
        F: FnMut(&LedgerPersistEvent) -> Result<bool, String>,
    {
        self.file.seek(SeekFrom::Start(self.committed_offset))?;
        let mut buf = Vec::new();
        self.file.read_to_end(&mut buf)?;

        let mut cursor: usize = 0;
        let mut frames_scanned: u64 = 0;
        let mut events_applied: u64 = 0;
        let mut duplicates_skipped: u64 = 0;
        let mut seen: BTreeSet<(Uuid, u32)> = BTreeSet::new();

        while cursor < buf.len() {
            let abs_off = self.committed_offset + cursor as u64;
            if buf.len() - cursor < SPILL_HEADER_BYTES {
                return Err(SpillWalError::CorruptFrame {
                    offset: abs_off,
                    detail: "truncated spill frame header".to_string(),
                });
            }
            let hdr = &buf[cursor..cursor + SPILL_HEADER_BYTES];
            if hdr[0..4] != SPILL_WAL_MAGIC {
                return Err(SpillWalError::CorruptFrame {
                    offset: abs_off,
                    detail: "invalid TFSW magic".to_string(),
                });
            }
            let version = u16::from_le_bytes([hdr[4], hdr[5]]);
            if version != SPILL_WAL_VERSION {
                return Err(SpillWalError::CorruptFrame {
                    offset: abs_off,
                    detail: format!("unsupported spill version {version}"),
                });
            }
            let payload_len = u32::from_le_bytes([hdr[8], hdr[9], hdr[10], hdr[11]]) as usize;
            if payload_len == 0 || payload_len > MAX_SPILL_PAYLOAD_BYTES {
                return Err(SpillWalError::CorruptFrame {
                    offset: abs_off,
                    detail: format!("invalid payload_len {payload_len}"),
                });
            }
            let expected_crc = u32::from_le_bytes([hdr[12], hdr[13], hdr[14], hdr[15]]);
            let body_start = cursor + SPILL_HEADER_BYTES;
            let body_end = body_start + payload_len;
            if body_end > buf.len() {
                return Err(SpillWalError::CorruptFrame {
                    offset: abs_off,
                    detail: "truncated spill payload".to_string(),
                });
            }
            let payload = &buf[body_start..body_end];
            let crc = crc32c_append(0, &hdr[0..12]);
            let actual_crc = crc32c_append(crc, payload);
            if actual_crc != expected_crc {
                return Err(SpillWalError::CorruptFrame {
                    offset: abs_off,
                    detail: format!(
                        "CRC32C mismatch (expected {expected_crc:#010x}, actual {actual_crc:#010x})"
                    ),
                });
            }
            let ev: LedgerPersistEvent =
                ciborium::from_reader(payload).map_err(|e| SpillWalError::Codec(e.to_string()))?;
            let seq_no = ev.fill.as_ref().map_or(0, |f| f.seq_no);
            frames_scanned += 1;
            if !seen.insert((ev.decision_id, seq_no)) {
                duplicates_skipped += 1;
            } else {
                let inserted = apply_fn(&ev).map_err(SpillWalError::Apply)?;
                if inserted {
                    events_applied += 1;
                } else {
                    duplicates_skipped += 1;
                }
            }
            cursor = body_end;
            self.committed_offset = self
                .committed_offset
                .saturating_add((SPILL_HEADER_BYTES + payload_len) as u64);
        }

        Ok(SpillDrainReport {
            frames_scanned,
            events_applied,
            duplicates_skipped,
            committed_offset: self.committed_offset,
        })
    }

    /// Truncate WAL back to zero after a clean drain.
    pub fn reset_after_drain(&mut self) -> Result<(), SpillWalError> {
        self.file.set_len(0)?;
        self.file.seek(SeekFrom::Start(0))?;
        if self.fsync_on_write {
            self.file.sync_data()?;
        }
        self.committed_offset = 0;
        self.written_bytes = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingestion::ring_emitter::LedgerMode;
    use std::time::Instant;

    #[test]
    fn wal_spill_warns_at_85_drops_skips_at_100_keeps_100pct_taken_and_drains_fast() {
        let dir = std::env::temp_dir().join(format!("tf-ledger-wal-{}", Uuid::now_v7()));
        std::fs::create_dir_all(&dir).expect("tempdir");
        let wal_path = dir.join("ledger_spill.tfsw");
        // Small 8 KiB soft cap to exercise 85% warn + 100% skip drop deterministically
        let mut wal = NvmeSpillWal::open(&wal_path, 8_192, false).expect("open wal");

        let mut saw_warn85 = false;
        let mut saw_dropped_skip = false;
        let mut taken_ids = BTreeSet::new();

        for i in 0..200_u64 {
            let taken = i % 2 == 0;
            let ev = LedgerPersistEvent::new_v7(
                1_767_100_000_000_000_000 + (i as i64) * 1_000,
                LedgerMode::Live,
                taken,
                if taken { "NONE" } else { "SKIP_THROTTLED" },
                "strat-spill",
                1001,
                "RELIANCE",
                None,
            );
            let outcome = wal.append(&ev).expect("append");
            match outcome {
                SpillAppendOutcome::Appended { .. } => {
                    if taken {
                        taken_ids.insert(ev.decision_id);
                    }
                }
                SpillAppendOutcome::AppendedWarn85 { .. } => {
                    saw_warn85 = true;
                    if taken {
                        taken_ids.insert(ev.decision_id);
                    }
                }
                SpillAppendOutcome::DroppedSkippedAtCap => {
                    assert!(!taken, "MUST NEVER drop taken=true trade at cap");
                    saw_dropped_skip = true;
                }
            }
        }
        assert!(saw_warn85, "expected 85% warning");
        assert!(saw_dropped_skip, "expected skipped-signal drop at 100% cap");
        assert_eq!(taken_ids.len(), 100);

        // Append duplicate of first taken event to test idempotent dedup
        let dup_ev = LedgerPersistEvent {
            decision_id: *taken_ids.iter().next().expect("at least one"),
            signal_ts_ns: 1_767_100_000_000_000_000,
            mode: LedgerMode::Live,
            taken: true,
            block_reason: "NONE".to_string(),
            skip_count: 1,
            skip_coalesce_key: None,
            strategy_id: "strat-spill".to_string(),
            instrument_key: 1001,
            instrument_id: "RELIANCE".to_string(),
            fill: None,
        };
        let _ = wal.append(&dup_ev).expect("append dup");

        let mut recovered_taken = BTreeSet::new();
        let report = wal
            .drain_idempotent(|ev| {
                if ev.taken {
                    Ok(recovered_taken.insert(ev.decision_id))
                } else {
                    Ok(true)
                }
            })
            .expect("drain");
        assert_eq!(recovered_taken, taken_ids);
        assert!(report.duplicates_skipped >= 1);

        // Throughput check: >= 10_000 events/s drain replay
        let fast_path = dir.join("ledger_throughput.tfsw");
        let mut fast_wal =
            NvmeSpillWal::open(&fast_path, WAL_SPILL_MAX_BYTES, false).expect("open fast");
        for i in 0..2_000_i64 {
            let ev = LedgerPersistEvent::new_v7(
                1_767_100_000_000_000_000 + i,
                LedgerMode::Paper,
                true,
                "NONE",
                "strat-speed",
                2002,
                "INFY",
                None,
            );
            let _ = fast_wal.append(&ev).expect("append");
        }
        let start = Instant::now();
        let r = fast_wal.drain_idempotent(|_| Ok(true)).expect("fast drain");
        let secs = start.elapsed().as_secs_f64().max(1e-6);
        let rate = (r.events_applied as f64) / secs;
        assert_eq!(r.events_applied, 2_000);
        assert!(
            rate >= 10_000.0,
            "expected >= 10_000 events/s drain rate, got {rate:.0}"
        );
    }
}
