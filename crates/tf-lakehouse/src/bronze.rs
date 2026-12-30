//! Immutable Bronze `.bin.zst` (`ZSTD(3)`) writer backed by a `131_072`-frame ring spilling to
//! `_staging/emergency_spill_*.wal` at `>= 80%` fill (`104_857` frames) with C12 `P0` alert and
//! JetStream ACK-after-commit via [`crate::write_pool::PostCommitWritePool`] (`tf-p1-f6-t2`).

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app_core::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use tf_core::market_data::TickL5;
use uuid::Uuid;

use crate::write_pool::{AckHandle, PendingEvent, PostCommitWritePool};

/// Default Bronze ring capacity (`131_072` frames).
pub const DEFAULT_BRONZE_RING_CAPACITY: usize = 131_072;
/// Spill watermark threshold (`80%` of `131_072` = `104_857` frames).
pub const BRONZE_SPILL_THRESHOLD_RATIO_BPS: u32 = 8_000;
/// Bronze Zstd compression level (`ZSTD(3)`).
pub const BRONZE_ZSTD_LEVEL: i32 = 3;

/// Catalog record persisted to `lakehouse_partitions` after atomic Bronze rename.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BronzePartitionRecord {
    /// Partition relative path beneath the lakehouse root (`bronze/.../*.bin.zst`).
    pub relative_path: String,
    /// Lowercase hex BLAKE3 digest of the committed `.bin.zst` file.
    pub file_blake3_hex: String,
    /// Number of `TickL5` records persisted in this file.
    pub row_count: u64,
    /// Compressed file size in bytes.
    pub byte_size: u64,
}

/// Catalog persistence port injected into [`BronzeWriter`] (Postgres `lakehouse_partitions` in
/// production; in-memory/fault-injecting store in tests).
pub trait BronzeCatalogStore: Send + Sync {
    /// Commit a freshly renamed Bronze partition record. Returning `Err` suppresses upstream ACK.
    fn record_partition(&self, record: BronzePartitionRecord) -> AppResult<()>;
}

/// Alert sink invoked when ring fill crosses `>= 80%` (`P0` emergency WAL spill).
pub trait SpillAlertSink: Send + Sync {
    /// Emit a C12 `P0` emergency spill alert with the current fill ratio in bps and WAL path.
    fn emit_p0_spill_alert(&self, fill_ratio_bps: u32, spill_path: &Path);
}

/// In-memory test catalog store with optional failure injection to prove post-commit ACK semantics.
#[derive(Default)]
pub struct InMemoryBronzeCatalog {
    records: Mutex<Vec<BronzePartitionRecord>>,
    fail_next: Mutex<bool>,
}

impl InMemoryBronzeCatalog {
    /// Inject a simulated DB commit failure on the next `record_partition` call.
    pub fn set_fail_next(&self, fail: bool) {
        if let Ok(mut guard) = self.fail_next.lock() {
            *guard = fail;
        }
    }

    /// Snapshot all committed records.
    #[must_use]
    pub fn records(&self) -> Vec<BronzePartitionRecord> {
        self.records.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

impl BronzeCatalogStore for InMemoryBronzeCatalog {
    fn record_partition(&self, record: BronzePartitionRecord) -> AppResult<()> {
        if let Ok(mut fail) = self.fail_next.lock()
            && *fail
        {
            *fail = false;
            return Err(AppError::Database(
                "simulated catalog commit failure".into(),
            ));
        }
        let mut guard = self
            .records
            .lock()
            .map_err(|_| AppError::Internal("bronze catalog lock poisoned".into()))?;
        guard.push(record);
        Ok(())
    }
}

/// Test alert collector verifying C12 `P0` spill alerts.
#[derive(Default)]
pub struct RecordingSpillAlertSink {
    alerts: Mutex<Vec<(u32, PathBuf)>>,
}

impl RecordingSpillAlertSink {
    /// Snapshot captured `(fill_ratio_bps, spill_path)` alerts.
    #[must_use]
    pub fn alerts(&self) -> Vec<(u32, PathBuf)> {
        self.alerts.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

impl SpillAlertSink for RecordingSpillAlertSink {
    fn emit_p0_spill_alert(&self, fill_ratio_bps: u32, spill_path: &Path) {
        if let Ok(mut guard) = self.alerts.lock() {
            guard.push((fill_ratio_bps, spill_path.to_path_buf()));
        }
    }
}

/// Serialize `TickL5` slice into deterministic little-endian binary wire frames (`256 B` each,
/// zero `unsafe`).
#[must_use]
pub fn encode_ticks_le(ticks: &[TickL5]) -> Vec<u8> {
    let mut out = Vec::with_capacity(ticks.len().saturating_mul(256));
    for t in ticks {
        out.extend_from_slice(&t.instrument_key.to_le_bytes());
        out.extend_from_slice(&t.exchange_ts_ns.to_le_bytes());
        out.extend_from_slice(&t.recv_ts_ns.to_le_bytes());
        out.extend_from_slice(&t.agg_out_ts_ns.to_le_bytes());
        out.extend_from_slice(&t.ltp.to_le_bytes());
        out.extend_from_slice(&t.atp.to_le_bytes());
        out.extend_from_slice(&t.volume.to_le_bytes());
        out.extend_from_slice(&t.oi.to_le_bytes());
        out.extend_from_slice(&t.ltq.to_le_bytes());
        out.extend_from_slice(&t.total_buy_qty.to_le_bytes());
        out.extend_from_slice(&t.total_sell_qty.to_le_bytes());
        out.extend_from_slice(&t.flags.to_le_bytes());
        out.push(t.broker_id);
        out.push(t.provenance);
        out.extend_from_slice(&t.seq_no.to_le_bytes());
        out.extend_from_slice(&t._reserved);
        for lvl in &t.bids {
            out.extend_from_slice(&lvl.price.to_le_bytes());
            out.extend_from_slice(&lvl.qty.to_le_bytes());
            out.extend_from_slice(&lvl.orders.to_le_bytes());
            out.extend_from_slice(&lvl._pad.to_le_bytes());
        }
        for lvl in &t.asks {
            out.extend_from_slice(&lvl.price.to_le_bytes());
            out.extend_from_slice(&lvl.qty.to_le_bytes());
            out.extend_from_slice(&lvl.orders.to_le_bytes());
            out.extend_from_slice(&lvl._pad.to_le_bytes());
        }
    }
    out
}

/// Atomically write compressed `.bin.zst` (`ZSTD(3)`) via `_staging/*.tmp -> sync_all -> rename`
/// and commit metadata to `catalog`.
pub fn flush_bronze_batch(
    root: &Path,
    partition_rel_dir: &str,
    ticks: &[TickL5],
    catalog: &dyn BronzeCatalogStore,
) -> AppResult<BronzePartitionRecord> {
    if ticks.is_empty() {
        return Err(AppError::Validation(
            "cannot flush empty bronze batch".into(),
        ));
    }
    let staging_dir = root.join("_staging");
    let target_dir = root.join("bronze").join(partition_rel_dir);
    fs::create_dir_all(&staging_dir)
        .map_err(|e| AppError::Internal(format!("create bronze staging dir failed: {e}")))?;
    fs::create_dir_all(&target_dir)
        .map_err(|e| AppError::Internal(format!("create bronze target dir failed: {e}")))?;

    let raw = encode_ticks_le(ticks);
    let compressed = zstd::bulk::compress(&raw, BRONZE_ZSTD_LEVEL)
        .map_err(|e| AppError::Internal(format!("bronze zstd(3) compress failed: {e}")))?;
    let digest_hex = blake3::hash(&compressed).to_hex().to_string();

    let id = Uuid::now_v7();
    let tmp_path = staging_dir.join(format!("{id}.tmp"));
    let final_name = format!("ticks_{id}.bin.zst");
    let final_path = target_dir.join(&final_name);

    {
        let mut f = File::create(&tmp_path)
            .map_err(|e| AppError::Internal(format!("create bronze staging file failed: {e}")))?;
        f.write_all(&compressed)
            .map_err(|e| AppError::Internal(format!("write bronze staging file failed: {e}")))?;
        f.sync_all()
            .map_err(|e| AppError::Internal(format!("fsync bronze staging file failed: {e}")))?;
    }

    fs::rename(&tmp_path, &final_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        AppError::Internal(format!("atomic bronze rename failed: {e}"))
    })?;

    let relative_path = format!("bronze/{partition_rel_dir}/{final_name}");
    let record = BronzePartitionRecord {
        relative_path,
        file_blake3_hex: digest_hex,
        row_count: ticks.len() as u64,
        byte_size: compressed.len() as u64,
    };
    catalog.record_partition(record.clone())?;
    Ok(record)
}

/// Bounded Bronze ring buffer with `>= 80%` emergency NVMe spill WAL and post-commit ACK semantics.
pub struct BronzeRingBuffer {
    root: PathBuf,
    capacity: usize,
    spill_threshold: usize,
    frames: Vec<PendingEvent<TickL5>>,
    spill_count: u64,
    alert_sink: Arc<dyn SpillAlertSink>,
}

impl BronzeRingBuffer {
    /// Create a ring buffer with `capacity` (default `131_072`; spill triggers at `>= 80%`).
    #[must_use]
    pub fn new(
        root: impl Into<PathBuf>,
        capacity: usize,
        alert_sink: Arc<dyn SpillAlertSink>,
    ) -> Self {
        let cap = capacity.max(1);
        let spill_threshold =
            ((cap as u128 * u128::from(BRONZE_SPILL_THRESHOLD_RATIO_BPS)) / 10_000).max(1) as usize;
        Self {
            root: root.into(),
            capacity: cap,
            spill_threshold,
            frames: Vec::with_capacity(cap.min(16_384)),
            spill_count: 0,
            alert_sink,
        }
    }

    /// Current ring fill ratio in basis points (`0..=10_000`).
    #[must_use]
    pub fn fill_ratio_bps(&self) -> u32 {
        ((self.frames.len() as u128 * 10_000) / self.capacity as u128) as u32
    }

    /// Number of queued frames currently in RAM.
    #[must_use]
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    /// Returns `true` when no frames are buffered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Number of emergency WAL spill files written.
    #[must_use]
    pub const fn spill_count(&self) -> u64 {
        self.spill_count
    }

    /// Push one [`PendingEvent`] into the ring. When occupancy reaches `>= 80%`, spills the
    /// buffered frames to `_staging/emergency_spill_*.wal`, syncs, emits a C12 `P0` alert, and
    /// retains ACK handles un-acked until the spill file is later committed & renamed.
    pub fn push(&mut self, event: PendingEvent<TickL5>) -> AppResult<Option<PathBuf>> {
        self.frames.push(event);
        if self.frames.len() >= self.spill_threshold {
            let ratio_bps = self.fill_ratio_bps();
            let spill_path = self.spill_to_wal()?;
            self.alert_sink.emit_p0_spill_alert(ratio_bps, &spill_path);
            return Ok(Some(spill_path));
        }
        Ok(None)
    }

    fn spill_to_wal(&mut self) -> AppResult<PathBuf> {
        let staging_dir = self.root.join("_staging");
        fs::create_dir_all(&staging_dir)
            .map_err(|e| AppError::Internal(format!("create spill staging dir failed: {e}")))?;
        let spill_path = staging_dir.join(format!("emergency_spill_{}.wal", Uuid::now_v7()));
        let ticks: Vec<TickL5> = self.frames.iter().map(|e| e.payload).collect();
        let bytes = encode_ticks_le(&ticks);
        let mut f = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&spill_path)
            .map_err(|e| AppError::Internal(format!("open emergency spill wal failed: {e}")))?;
        f.write_all(&bytes)
            .map_err(|e| AppError::Internal(format!("write emergency spill wal failed: {e}")))?;
        f.sync_all()
            .map_err(|e| AppError::Internal(format!("fsync emergency spill wal failed: {e}")))?;
        self.frames.clear();
        self.spill_count = self.spill_count.saturating_add(1);
        Ok(spill_path)
    }

    /// Flush buffered frames atomically into Bronze `.bin.zst`, commit to `catalog`, and ACK every
    /// upstream handle ONLY if both disk rename and catalog commit succeed.
    pub fn flush_and_ack(
        &mut self,
        partition_rel_dir: &str,
        catalog: &dyn BronzeCatalogStore,
    ) -> AppResult<Option<BronzePartitionRecord>> {
        if self.frames.is_empty() {
            return Ok(None);
        }
        let ticks: Vec<TickL5> = self.frames.iter().map(|e| e.payload).collect();
        let record = flush_bronze_batch(&self.root, partition_rel_dir, &ticks, catalog)?;
        let drained = std::mem::take(&mut self.frames);
        for item in drained {
            item.ack_handle.ack()?;
        }
        Ok(Some(record))
    }
}

/// Spawn an async [`PostCommitWritePool`] flushing Bronze batches directly to disk + catalog and
/// firing upstream JetStream ACKs strictly post-commit.
#[must_use]
pub fn spawn_bronze_write_pool(
    root: PathBuf,
    partition_rel_dir: String,
    catalog: Arc<dyn BronzeCatalogStore>,
    capacity: usize,
    batch_size: usize,
    flush_interval: Duration,
) -> PostCommitWritePool<TickL5> {
    PostCommitWritePool::spawn(capacity, batch_size, flush_interval, move |batch| {
        let root = root.clone();
        let rel = partition_rel_dir.clone();
        let catalog = Arc::clone(&catalog);
        async move {
            tokio::task::spawn_blocking(move || {
                let _ = flush_bronze_batch(&root, &rel, &batch, catalog.as_ref())?;
                Ok::<(), AppError>(())
            })
            .await
            .map_err(|e| AppError::Internal(format!("bronze flush join error: {e}")))?
        }
    })
}

/// Helper to create an [`AckHandle`] for callers integrating with custom event streams.
#[must_use]
pub fn new_ack_handle(ack_fn: impl Fn() -> AppResult<()> + Send + Sync + 'static) -> AckHandle {
    AckHandle::new(ack_fn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::market_data::Provenance;

    fn sample_tick(seq: u64) -> TickL5 {
        TickL5 {
            instrument_key: 42,
            exchange_ts_ns: 1_735_000_000_000_000_000 + seq as i64 * 1_000_000,
            recv_ts_ns: 1_735_000_000_000_100_000 + seq as i64 * 1_000_000,
            agg_out_ts_ns: 1_735_000_000_000_200_000 + seq as i64 * 1_000_000,
            ltp: 245_000_000 + (seq as i64 * 500),
            volume: 1_000 + seq * 10,
            broker_id: 1,
            provenance: Provenance::LiveReal as u8,
            seq_no: seq,
            ..TickL5::default()
        }
    }

    #[tokio::test]
    async fn spill_wal_at_80_pct_and_ack_after_commit() {
        let root = std::env::temp_dir().join(format!("tf-bronze-test-{}", Uuid::now_v7()));
        fs::create_dir_all(&root).expect("mkdir");

        // 1. Verify exact 80% threshold math on default 131_072 ring (104_857 frames).
        let alerts = Arc::new(RecordingSpillAlertSink::default());
        let big_ring = BronzeRingBuffer::new(&root, DEFAULT_BRONZE_RING_CAPACITY, alerts.clone());
        assert_eq!(big_ring.spill_threshold, 104_857);

        // 2. Verify emergency spill WAL triggers at exactly 80% fill (8 of 10 frames) + C12 P0 alert.
        let mut ring = BronzeRingBuffer::new(&root, 10, alerts.clone());
        let mut spill_path = None;
        for seq in 1..=8_u64 {
            let (ack, _) = AckHandle::spy();
            spill_path = ring
                .push(PendingEvent::new(sample_tick(seq), ack))
                .expect("push");
        }
        let wal = spill_path.expect("expected emergency spill at 80% fill");
        assert!(wal.exists(), "emergency spill WAL file must exist on disk");
        assert_eq!(ring.spill_count(), 1);
        assert_eq!(ring.len(), 0);
        let captured = alerts.alerts();
        assert_eq!(captured.len(), 1);
        assert_eq!(captured[0].0, 8_000);

        // 3. Verify ACK-after-commit: simulated catalog DB failure MUST suppress ACK.
        let catalog = Arc::new(InMemoryBronzeCatalog::default());
        catalog.set_fail_next(true);
        let (ack_fail, ack_fail_count) = AckHandle::spy();
        ring.push(PendingEvent::new(sample_tick(100), ack_fail))
            .expect("push");
        let err = ring.flush_and_ack("date=2026-12-30", catalog.as_ref());
        assert!(err.is_err(), "catalog failure must bubble out");
        assert_eq!(
            ack_fail_count.load(std::sync::atomic::Ordering::Acquire),
            0,
            "ACK must NOT fire when catalog commit fails"
        );
        assert_eq!(ring.len(), 1, "uncommitted frame remains for retry");

        // 4. Subsequent commit succeeds -> atomic rename + BLAKE3 catalog + ACK fires exactly once!
        let rec = ring
            .flush_and_ack("date=2026-12-30", catalog.as_ref())
            .expect("retry flush succeeds")
            .expect("record");
        assert_eq!(rec.row_count, 1);
        assert_eq!(rec.file_blake3_hex.len(), 64);
        assert!(root.join(&rec.relative_path).exists());
        assert_eq!(
            ack_fail_count.load(std::sync::atomic::Ordering::Acquire),
            1,
            "ACK fires strictly after disk rename + catalog commit"
        );

        // 5. Verify async WritePool<PendingEvent> post-commit ACK path.
        let pool = spawn_bronze_write_pool(
            root.clone(),
            "date=2026-12-30".to_string(),
            catalog.clone(),
            16,
            2,
            Duration::from_millis(50),
        );
        let (a1, c1) = AckHandle::spy();
        let (a2, c2) = AckHandle::spy();
        pool.submit_or_return(
            PendingEvent::new(sample_tick(201), a1),
            Duration::from_secs(1),
        )
        .await
        .expect("submit 1");
        pool.submit_or_return(
            PendingEvent::new(sample_tick(202), a2),
            Duration::from_secs(1),
        )
        .await
        .expect("submit 2");
        pool.shutdown().await.expect("shutdown pool");
        assert_eq!(c1.load(std::sync::atomic::Ordering::Acquire), 1);
        assert_eq!(c2.load(std::sync::atomic::Ordering::Acquire), 1);
        assert_eq!(catalog.records().len(), 2);

        let _ = fs::remove_dir_all(&root);
    }
}
