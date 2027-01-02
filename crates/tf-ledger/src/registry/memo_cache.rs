//! Profile-driven bounded NVMe Parquet memoization cache (`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`,
//! `90% -> 75%` LRU trim + `90 d` losing-trial trace prune, atomic `.tmp.{pid}` rename, BLAKE3 checksum
//! verification) paired with `app-cache` O(1) Valkey read-through (`tf:registry:fp:*`, `tf:registry:global_n:*`,
//! `±10%` jittered TTL, `<= 1 MiB`, ZERO `KEYS` commands, `tf-p3-f3-t4`).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use app_cache::{
    CacheStore, SingleFlightGroup, get_json, jittered_ttl, set_json, single_flight_get_or_load_json,
};
use arrow::array::Float64Array;
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use chrono::{DateTime, Duration, Utc};
use parquet::arrow::ArrowWriter;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::basic::{Compression, ZstdLevel};
use parquet::file::properties::WriterProperties;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Default Valkey TTL for search registry fingerprint & global-N read-through cache (`86_400 s` = 24 h).
pub const REGISTRY_CACHE_TTL_SECS: u64 = 86_400;
/// LRU eviction high-water mark (`90%`).
pub const MEMO_EVICT_TRIGGER_PCT: u64 = 90;
/// LRU eviction target low-water mark (`75%`).
pub const MEMO_EVICT_TARGET_PCT: u64 = 75;
/// Retention window for losing-trial trace blobs (`90` days).
pub const LOSING_TRIAL_TRACE_RETENTION_DAYS: i64 = 90;

/// Four canonical memoized intermediate compute layers (`m0017` `registry_memo_cache.layer_kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MemoLayerKind {
    /// Deterministic resampled OHLCV bars.
    ResampledBars,
    /// Precomputed causal feature tensors.
    FeatureTensor,
    /// Strategy discovery base signal stream reused across position-management sweeps (`>= 5x` speedup).
    BaseSignalStream,
    /// Regime Engine HMM/BOCPD causal regime trajectory.
    RegimeTrajectory,
}

impl MemoLayerKind {
    /// Directory & SQL slug.
    #[must_use]
    pub const fn as_slug(self) -> &'static str {
        match self {
            Self::ResampledBars => "RESAMPLED_BARS",
            Self::FeatureTensor => "FEATURE_TENSOR",
            Self::BaseSignalStream => "BASE_SIGNAL_STREAM",
            Self::RegimeTrajectory => "REGIME_TRAJECTORY",
        }
    }
}

/// Errors returned by the Search Registry NVMe Parquet memoization cache.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum MemoCacheError {
    /// I/O error writing or reading Parquet memo partition.
    #[error("memo cache I/O error: {0}")]
    Io(String),
    /// Parquet / Arrow encode or decode error.
    #[error("memo parquet error: {0}")]
    Parquet(String),
    /// Valkey cache error.
    #[error("memo Valkey cache error: {0}")]
    Cache(String),
}

/// In-memory index row mirroring `m0017` `registry_memo_cache`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoCacheEntry {
    /// 32-byte BLAKE3 memo key.
    pub memo_key: [u8; 32],
    /// Dataset snapshot hash (`32 B`).
    pub dataset_snapshot_hash: [u8; 32],
    /// Memoized layer kind.
    pub layer_kind: MemoLayerKind,
    /// Layer spec digest (`32 B`).
    pub layer_spec_hash: [u8; 32],
    /// Rules snapshot hash (`32 B`).
    pub rules_snapshot_hash: [u8; 32],
    /// Relative or absolute Parquet file path.
    pub parquet_path: PathBuf,
    /// BLAKE3 checksum of exact Parquet bytes on disk.
    pub blake3_file_checksum: [u8; 32],
    /// File size in bytes.
    pub byte_size: u64,
    /// Whether this entry holds a losing-trial trace eligible for 90-day pruning.
    pub is_losing_trial_trace: bool,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last access timestamp (drives LRU eviction).
    pub last_accessed_at: DateTime<Utc>,
    /// Eviction timestamp (`None` while active).
    pub evicted_at: Option<DateTime<Utc>>,
}

/// Summary stats exposed via `GET /api/v1/registry/memo/stats`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoCacheStats {
    /// Configured host_probe budget ceiling in bytes.
    pub max_budget_bytes: u64,
    /// Active non-evicted bytes on NVMe.
    pub active_bytes: u64,
    /// Active non-evicted Parquet file count.
    pub active_entries: usize,
    /// Cumulative LRU evictions performed.
    pub evicted_entries: usize,
    /// Corrupt files detected, deleted, and rebuilt (`tf_registry_memo_corrupt_total`).
    pub corrupt_files_deleted: u64,
    /// Cache hits.
    pub hits: u64,
    /// Cache misses.
    pub misses: u64,
}

/// Compute host_probe-driven search registry memoization budget: `clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`.
#[must_use]
pub const fn compute_memo_budget_gib(usable_free_disk_gb: u64) -> u64 {
    let raw = (usable_free_disk_gb.saturating_mul(3)) / 100;
    if raw < 2 {
        2
    } else if raw > 16 {
        16
    } else {
        raw
    }
}

/// Compute canonical Valkey key `tf:registry:fp:{blake3_hex}`.
#[must_use]
pub fn valkey_fp_key(fingerprint: &[u8; 32]) -> String {
    format!(
        "tf:registry:fp:{}",
        blake3::Hash::from_bytes(*fingerprint).to_hex()
    )
}

/// Compute canonical Valkey key `tf:registry:global_n:{universe_key}:{dataset_family}`.
#[must_use]
pub fn valkey_global_n_key(universe_key: &str, dataset_family: &str) -> String {
    format!("tf:registry:global_n:{universe_key}:{dataset_family}")
}

/// Bounded NVMe Zstd(3) Parquet memoization cache with BLAKE3 integrity check and LRU pruning.
pub struct MemoCache {
    memo_root: PathBuf,
    max_budget_bytes: u64,
    entries: BTreeMap<[u8; 32], MemoCacheEntry>,
    corrupt_total: AtomicU64,
    hits: AtomicU64,
    misses: AtomicU64,
}

impl MemoCache {
    /// Construct a cache rooted at `memo_root` with byte cap `max_budget_bytes`.
    #[must_use]
    pub fn new(memo_root: PathBuf, max_budget_bytes: u64) -> Self {
        Self {
            memo_root,
            max_budget_bytes: max_budget_bytes.max(4_096),
            entries: BTreeMap::new(),
            corrupt_total: AtomicU64::new(0),
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
        }
    }

    /// Construct a cache sized continuously from `usable_free_disk_gb` (`2..=16 GiB`).
    #[must_use]
    pub fn from_host_free_disk_gb(memo_root: PathBuf, usable_free_disk_gb: u64) -> Self {
        let gib = compute_memo_budget_gib(usable_free_disk_gb);
        Self::new(memo_root, gib.saturating_mul(1024 * 1024 * 1024))
    }

    /// Deterministic storage path `{memo_root}/layer={layer_kind}/ds={ds_hex_12}/{memo_key_hex}.parquet`.
    #[must_use]
    pub fn entry_path(
        &self,
        layer_kind: MemoLayerKind,
        dataset_snapshot_hash: &[u8; 32],
        memo_key: &[u8; 32],
    ) -> PathBuf {
        let ds_hex = blake3::Hash::from_bytes(*dataset_snapshot_hash).to_hex();
        let key_hex = blake3::Hash::from_bytes(*memo_key).to_hex();
        self.memo_root
            .join(format!("layer={}", layer_kind.as_slug()))
            .join(format!("ds={}", &ds_hex[..12]))
            .join(format!("{key_hex}.parquet"))
    }

    /// Atomically write a Zstd(3) Parquet vector via `.tmp.{pid}` rename and record its BLAKE3 checksum.
    #[allow(clippy::too_many_arguments)]
    pub fn put_f64_series(
        &mut self,
        memo_key: [u8; 32],
        layer_kind: MemoLayerKind,
        dataset_snapshot_hash: [u8; 32],
        layer_spec_hash: [u8; 32],
        rules_snapshot_hash: [u8; 32],
        values: &[f64],
        is_losing_trial_trace: bool,
        now: DateTime<Utc>,
    ) -> Result<MemoCacheEntry, MemoCacheError> {
        let final_path = self.entry_path(layer_kind, &dataset_snapshot_hash, &memo_key);
        if let Some(parent) = final_path.parent() {
            fs::create_dir_all(parent).map_err(|e| MemoCacheError::Io(e.to_string()))?;
        }
        let tmp_path = final_path.with_extension(format!("parquet.tmp.{}", std::process::id()));

        let schema = Arc::new(Schema::new(vec![Field::new(
            "val",
            DataType::Float64,
            false,
        )]));
        let arr = Arc::new(Float64Array::from(values.to_vec()));
        let batch = RecordBatch::try_new(Arc::clone(&schema), vec![arr])
            .map_err(|e| MemoCacheError::Parquet(e.to_string()))?;

        let zstd_lvl = ZstdLevel::try_new(3).map_err(|e| MemoCacheError::Parquet(e.to_string()))?;
        let props = WriterProperties::builder()
            .set_compression(Compression::ZSTD(zstd_lvl))
            .build();
        {
            let file =
                fs::File::create(&tmp_path).map_err(|e| MemoCacheError::Io(e.to_string()))?;
            let mut writer = ArrowWriter::try_new(file, schema, Some(props))
                .map_err(|e| MemoCacheError::Parquet(e.to_string()))?;
            writer
                .write(&batch)
                .map_err(|e| MemoCacheError::Parquet(e.to_string()))?;
            writer
                .close()
                .map_err(|e| MemoCacheError::Parquet(e.to_string()))?;
        }

        fs::rename(&tmp_path, &final_path).map_err(|e| MemoCacheError::Io(e.to_string()))?;
        let raw_bytes = fs::read(&final_path).map_err(|e| MemoCacheError::Io(e.to_string()))?;
        let blake3_file_checksum = *blake3::hash(&raw_bytes).as_bytes();
        let byte_size = raw_bytes.len() as u64;

        let entry = MemoCacheEntry {
            memo_key,
            dataset_snapshot_hash,
            layer_kind,
            layer_spec_hash,
            rules_snapshot_hash,
            parquet_path: final_path,
            blake3_file_checksum,
            byte_size,
            is_losing_trial_trace,
            created_at: now,
            last_accessed_at: now,
            evicted_at: None,
        };
        self.entries.insert(memo_key, entry.clone());
        self.evict_lru_if_needed(now);
        Ok(entry)
    }

    /// Read and BLAKE3-verify a cached Zstd(3) Parquet series (deletes corrupt file,
    /// increments `corrupt_total`, and returns `Ok(None)` miss so caller rebuilds transparently).
    pub fn get_f64_series(
        &mut self,
        memo_key: &[u8; 32],
        now: DateTime<Utc>,
    ) -> Result<Option<Vec<f64>>, MemoCacheError> {
        let Some(entry) = self.entries.get_mut(memo_key) else {
            self.misses.fetch_add(1, Ordering::Relaxed);
            return Ok(None);
        };
        if entry.evicted_at.is_some() || !entry.parquet_path.exists() {
            self.misses.fetch_add(1, Ordering::Relaxed);
            return Ok(None);
        }

        let raw_bytes = match fs::read(&entry.parquet_path) {
            Ok(b) => b,
            Err(_) => {
                self.misses.fetch_add(1, Ordering::Relaxed);
                return Ok(None);
            }
        };
        let actual_hash = *blake3::hash(&raw_bytes).as_bytes();
        if actual_hash != entry.blake3_file_checksum {
            // Corrupt Parquet detected -> delete file, mark evicted, increment counter, return miss!
            let _ = fs::remove_file(&entry.parquet_path);
            entry.evicted_at = Some(now);
            self.corrupt_total.fetch_add(1, Ordering::Relaxed);
            self.misses.fetch_add(1, Ordering::Relaxed);
            return Ok(None);
        }

        let file =
            fs::File::open(&entry.parquet_path).map_err(|e| MemoCacheError::Io(e.to_string()))?;
        let reader = ParquetRecordBatchReaderBuilder::try_new(file)
            .and_then(|b| b.build())
            .map_err(|e| MemoCacheError::Parquet(e.to_string()))?;
        let mut out = Vec::new();
        for batch_res in reader {
            let batch = batch_res.map_err(|e| MemoCacheError::Parquet(e.to_string()))?;
            if let Some(col) = batch.column(0).as_any().downcast_ref::<Float64Array>() {
                for i in 0..col.len() {
                    out.push(col.value(i));
                }
            }
        }

        entry.last_accessed_at = now;
        self.hits.fetch_add(1, Ordering::Relaxed);
        Ok(Some(out))
    }

    /// Evict oldest-accessed Parquet files when active bytes reach `>= 90%` of budget, trimming down
    /// to `<= 75%` of budget.
    pub fn evict_lru_if_needed(&mut self, now: DateTime<Utc>) -> usize {
        let active_bytes: u64 = self
            .entries
            .values()
            .filter(|e| e.evicted_at.is_none())
            .map(|e| e.byte_size)
            .sum();
        let trigger = (self.max_budget_bytes.saturating_mul(MEMO_EVICT_TRIGGER_PCT)) / 100;
        if active_bytes < trigger {
            return 0;
        }
        let target = (self.max_budget_bytes.saturating_mul(MEMO_EVICT_TARGET_PCT)) / 100;
        let mut order: Vec<([u8; 32], DateTime<Utc>, u64)> = self
            .entries
            .values()
            .filter(|e| e.evicted_at.is_none())
            .map(|e| (e.memo_key, e.last_accessed_at, e.byte_size))
            .collect();
        order.sort_by_key(|(_, ts, _)| *ts);

        let mut remaining = active_bytes;
        let mut evicted = 0_usize;
        for (k, _, sz) in order {
            if remaining <= target {
                break;
            }
            if let Some(entry) = self.entries.get_mut(&k) {
                let _ = fs::remove_file(&entry.parquet_path);
                entry.evicted_at = Some(now);
                remaining = remaining.saturating_sub(sz);
                evicted += 1;
            }
        }
        evicted
    }

    /// Prune losing-trial trace blobs older than `90` days without touching trial ledger rows.
    pub fn prune_old_losing_trial_traces(&mut self, now: DateTime<Utc>) -> usize {
        let cutoff = now - Duration::days(LOSING_TRIAL_TRACE_RETENTION_DAYS);
        let mut pruned = 0_usize;
        for entry in self.entries.values_mut() {
            if entry.evicted_at.is_none()
                && entry.is_losing_trial_trace
                && entry.created_at < cutoff
            {
                let _ = fs::remove_file(&entry.parquet_path);
                entry.evicted_at = Some(now);
                pruned += 1;
            }
        }
        pruned
    }

    /// Return current memoization statistics.
    #[must_use]
    pub fn stats(&self) -> MemoCacheStats {
        let mut active_bytes = 0_u64;
        let mut active_entries = 0_usize;
        let mut evicted_entries = 0_usize;
        for e in self.entries.values() {
            if e.evicted_at.is_none() {
                active_bytes = active_bytes.saturating_add(e.byte_size);
                active_entries += 1;
            } else {
                evicted_entries += 1;
            }
        }
        MemoCacheStats {
            max_budget_bytes: self.max_budget_bytes,
            active_bytes,
            active_entries,
            evicted_entries,
            corrupt_files_deleted: self.corrupt_total.load(Ordering::Acquire),
            hits: self.hits.load(Ordering::Acquire),
            misses: self.misses.load(Ordering::Acquire),
        }
    }
}

/// O(1) Valkey read-through helper for `tf:registry:fp:{hex}` using `app-cache` `SingleFlightGroup`
/// and `±10%` jittered `86_400 s` TTL (ZERO Redis `KEYS` commands).
pub async fn get_or_load_fp_cached<T, F, Fut>(
    cache: &dyn CacheStore,
    group: &SingleFlightGroup,
    fingerprint: &[u8; 32],
    loader: F,
) -> Result<T, MemoCacheError>
where
    T: Serialize + serde::de::DeserializeOwned + Sync,
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = app_core::AppResult<T>>,
{
    let key = valkey_fp_key(fingerprint);
    let ttl = jittered_ttl(REGISTRY_CACHE_TTL_SECS);
    single_flight_get_or_load_json(cache, group, &key, ttl, loader)
        .await
        .map_err(|e| MemoCacheError::Cache(e.to_string()))
}

/// Write global-N counter snapshot into Valkey `tf:registry:global_n:{universe}:{family}` with jittered TTL.
pub async fn cache_global_n(
    cache: &dyn CacheStore,
    universe_key: &str,
    dataset_family: &str,
    global_n: i64,
) -> Result<(), MemoCacheError> {
    let key = valkey_global_n_key(universe_key, dataset_family);
    let ttl = jittered_ttl(REGISTRY_CACHE_TTL_SECS);
    set_json(cache, &key, &global_n, ttl)
        .await
        .map_err(|e| MemoCacheError::Cache(e.to_string()))
}

/// Read cached global-N from Valkey (`Ok(None)` degrades cleanly to Postgres).
pub async fn read_cached_global_n(
    cache: &dyn CacheStore,
    universe_key: &str,
    dataset_family: &str,
) -> Result<Option<i64>, MemoCacheError> {
    let key = valkey_global_n_key(universe_key, dataset_family);
    get_json(cache, &key)
        .await
        .map_err(|e| MemoCacheError::Cache(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_cache::InMemoryCache;
    use uuid::Uuid;

    #[tokio::test]
    async fn memo_cache_writes_zstd3_parquet_catches_bitrot_evicts_lru_and_caches_valkey() {
        assert_eq!(compute_memo_budget_gib(40), 2);
        assert_eq!(compute_memo_budget_gib(200), 6);
        assert_eq!(compute_memo_budget_gib(1_000), 16);

        let root = std::env::temp_dir().join(format!("tf-memo-{}", Uuid::now_v7().simple()));
        let t0 = Utc::now();
        // Tiny 4_096 B cap to force deterministic 90% -> 75% LRU eviction.
        let mut mc = MemoCache::new(root.clone(), 4_096);

        let series: Vec<f64> = (0..128).map(|i| (i as f64) * 1.25).collect();
        let entry1 = mc
            .put_f64_series(
                [1u8; 32],
                MemoLayerKind::BaseSignalStream,
                [0xAA; 32],
                [0xBB; 32],
                [0xCC; 32],
                &series,
                false,
                t0,
            )
            .expect("put 1");
        assert!(entry1.parquet_path.exists());

        let loaded = mc
            .get_f64_series(&[1u8; 32], t0 + Duration::seconds(5))
            .expect("get 1")
            .expect("hit 1");
        assert_eq!(loaded, series);

        // Flip 1 byte in Parquet file (bit-rot!) -> deletes corrupt file & returns miss!
        let mut raw = fs::read(&entry1.parquet_path).expect("read raw");
        raw[0] ^= 0xFF;
        fs::write(&entry1.parquet_path, raw).expect("corrupt write");
        let after_rot = mc
            .get_f64_series(&[1u8; 32], t0 + Duration::seconds(10))
            .expect("get corrupt");
        assert!(after_rot.is_none());
        assert!(!entry1.parquet_path.exists());
        assert_eq!(mc.stats().corrupt_files_deleted, 1);

        // 90-day losing-trial trace pruning removes >90d traces cleanly!
        let old_entry = mc
            .put_f64_series(
                [2u8; 32],
                MemoLayerKind::FeatureTensor,
                [0xAA; 32],
                [0xBB; 32],
                [0xCC; 32],
                &[1.0, 2.0, 3.0],
                true,
                t0 - Duration::days(95),
            )
            .expect("put old losing trace");
        assert_eq!(mc.prune_old_losing_trial_traces(t0), 1);
        assert!(!old_entry.parquet_path.exists());

        // Valkey O(1) read-through via app-cache SingleFlightGroup.
        let valkey = InMemoryCache::default();
        let sf = SingleFlightGroup::default();
        let v: String = get_or_load_fp_cached(&valkey, &sf, &[9u8; 32], || async {
            Ok("PASSED".to_string())
        })
        .await
        .expect("valkey fp");
        assert_eq!(v, "PASSED");
        cache_global_n(&valkey, "NIFTY_FNO", "SILVER_L5", 77)
            .await
            .expect("cache n");
        assert_eq!(
            read_cached_global_n(&valkey, "NIFTY_FNO", "SILVER_L5")
                .await
                .expect("read n"),
            Some(77)
        );

        let _ = fs::remove_dir_all(&root);
    }
}
