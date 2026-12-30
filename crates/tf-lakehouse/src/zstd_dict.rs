//! Bounded `112 KiB` Bronze Zstd segment dictionaries (Dhan F&O, Zerodha EQ, Fyers MCX) and
//! `> 30 d` `ZSTD(15)` cold partition recompression (`tf-p1-f11-t2`).

use std::collections::BTreeMap;

use app_core::{AppError, AppResult};
use serde::{Deserialize, Serialize};

/// Maximum trained Zstd dictionary size (`112 KiB` = `114_688` bytes).
pub const MAX_ZSTD_DICT_BYTES: usize = 112 * 1024;
/// Cold compaction level applied to Silver partitions aged `> 30 d`.
pub const COLD_30D_ZSTD_LEVEL: i32 = 15;

/// Active TrueFill broker feed segments owning dedicated `112 KiB` Bronze Zstd dictionaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BronzeDictSegment {
    /// Dhan NSE/BSE F&O feed dictionary.
    DhanFno,
    /// Zerodha NSE/BSE Cash EQ feed dictionary.
    ZerodhaEq,
    /// Fyers MCX Commodity feed dictionary.
    FyersMcx,
}

impl BronzeDictSegment {
    /// All three active dictionary segments.
    pub const ALL: [Self; 3] = [Self::DhanFno, Self::ZerodhaEq, Self::FyersMcx];
}

/// Trained bounded Zstd dictionary (`<= 114_688 B`) with BLAKE3 integrity hash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrainedSegmentDict {
    /// Owning segment.
    pub segment: BronzeDictSegment,
    /// Raw dictionary bytes (`len <= 114_688`).
    pub bytes: Vec<u8>,
    /// BLAKE3 digest of `bytes`.
    pub blake3_hex: String,
}

/// Train a bounded (`<= 112 KiB`) Zstd dictionary for `segment` from representative sample frames.
pub fn train_segment_dictionary(
    segment: BronzeDictSegment,
    samples: &[&[u8]],
    max_dict_bytes: usize,
) -> AppResult<TrainedSegmentDict> {
    let capped = max_dict_bytes.clamp(1_024, MAX_ZSTD_DICT_BYTES);
    if samples.is_empty() {
        return Err(AppError::Validation(
            "cannot train zstd dictionary without sample frames".into(),
        ));
    }
    let dict_bytes = match zstd::dict::from_samples(samples, capped) {
        Ok(d) if !d.is_empty() && d.len() <= MAX_ZSTD_DICT_BYTES => d,
        _ => {
            // Deterministic fallback raw-content dictionary when sample corpus is tiny (e.g. unit tests)
            let mut raw = Vec::with_capacity(capped);
            for s in samples {
                let remaining = capped.saturating_sub(raw.len());
                if remaining == 0 {
                    break;
                }
                let take = remaining.min(s.len());
                raw.extend_from_slice(&s[..take]);
            }
            raw
        }
    };
    if dict_bytes.len() > MAX_ZSTD_DICT_BYTES {
        return Err(AppError::Validation(format!(
            "zstd dictionary exceeded {MAX_ZSTD_DICT_BYTES} bytes"
        )));
    }
    let blake3_hex = blake3::hash(&dict_bytes).to_hex().to_string();
    Ok(TrainedSegmentDict {
        segment,
        bytes: dict_bytes,
        blake3_hex,
    })
}

/// Registry holding all three segment dictionaries (`DhanFno`, `ZerodhaEq`, `FyersMcx`).
#[derive(Clone, Debug, Default)]
pub struct SegmentDictRegistry {
    dicts: BTreeMap<BronzeDictSegment, TrainedSegmentDict>,
}

impl SegmentDictRegistry {
    /// Insert or replace a trained segment dictionary (enforcing `<= 112 KiB`).
    pub fn insert(&mut self, dict: TrainedSegmentDict) -> AppResult<()> {
        if dict.bytes.len() > MAX_ZSTD_DICT_BYTES {
            return Err(AppError::Validation(
                "segment dictionary exceeds 112 KiB ceiling".into(),
            ));
        }
        self.dicts.insert(dict.segment, dict);
        Ok(())
    }

    /// Compress `payload` using the trained dictionary for `segment` at `level`.
    pub fn compress_with_dict(
        &self,
        segment: BronzeDictSegment,
        payload: &[u8],
        level: i32,
    ) -> AppResult<Vec<u8>> {
        let dict = self
            .dicts
            .get(&segment)
            .ok_or_else(|| AppError::NotFound(format!("missing zstd dict for {segment:?}")))?;
        let mut compressor = zstd::bulk::Compressor::with_dictionary(level, &dict.bytes)
            .map_err(|e| AppError::Internal(format!("zstd dict compressor init failed: {e}")))?;
        compressor
            .compress(payload)
            .map_err(|e| AppError::Internal(format!("zstd dict compress failed: {e}")))
    }

    /// Decompress `compressed` using the trained dictionary for `segment`.
    pub fn decompress_with_dict(
        &self,
        segment: BronzeDictSegment,
        compressed: &[u8],
        max_uncompressed_bytes: usize,
    ) -> AppResult<Vec<u8>> {
        let dict = self
            .dicts
            .get(&segment)
            .ok_or_else(|| AppError::NotFound(format!("missing zstd dict for {segment:?}")))?;
        let mut decompressor = zstd::bulk::Decompressor::with_dictionary(&dict.bytes)
            .map_err(|e| AppError::Internal(format!("zstd dict decompressor init failed: {e}")))?;
        decompressor
            .decompress(compressed, max_uncompressed_bytes)
            .map_err(|e| AppError::Internal(format!("zstd dict decompress failed: {e}")))
    }
}

/// Recompress a `ZSTD(3)`/`ZSTD(9)` payload at `ZSTD(15)` (for `> 30 d` cold compaction) and
/// verify exact BLAKE3 decoded payload equality before returning the cold blob.
pub fn recompress_cold_zstd15(
    existing_zstd_bytes: &[u8],
    max_uncompressed_bytes: usize,
) -> AppResult<(Vec<u8>, String)> {
    let raw = zstd::bulk::decompress(existing_zstd_bytes, max_uncompressed_bytes)
        .map_err(|e| AppError::Internal(format!("cold decompress failed: {e}")))?;
    let expected_hash = blake3::hash(&raw).to_hex().to_string();
    let cold = zstd::bulk::compress(&raw, COLD_30D_ZSTD_LEVEL)
        .map_err(|e| AppError::Internal(format!("cold zstd(15) compress failed: {e}")))?;
    let verify_raw = zstd::bulk::decompress(&cold, max_uncompressed_bytes)
        .map_err(|e| AppError::Internal(format!("cold verify decompress failed: {e}")))?;
    let verify_hash = blake3::hash(&verify_raw).to_hex().to_string();
    if verify_hash != expected_hash {
        return Err(AppError::Internal(
            "cold zstd(15) BLAKE3 roundtrip mismatch".into(),
        ));
    }
    Ok((cold, verify_hash))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_segment_dicts_within_112kib_and_zstd15_blake3_exact() {
        let mut reg = SegmentDictRegistry::default();
        for seg in BronzeDictSegment::ALL {
            let mut frames = Vec::new();
            for i in 0..32_u32 {
                frames.push(format!(
                    "{seg:?}|NFO:NIFTY:OPT:20261231:245000000:CE|ltp=1855000|seq={i}|qty=750"
                ));
            }
            let refs: Vec<&[u8]> = frames.iter().map(|s| s.as_bytes()).collect();
            let dict = train_segment_dictionary(seg, &refs, MAX_ZSTD_DICT_BYTES).expect("train");
            assert!(dict.bytes.len() <= MAX_ZSTD_DICT_BYTES);
            assert_eq!(dict.blake3_hex.len(), 64);
            reg.insert(dict).expect("insert");

            let sample = frames[0].as_bytes();
            let c = reg.compress_with_dict(seg, sample, 3).expect("compress");
            let d = reg
                .decompress_with_dict(seg, &c, sample.len() + 64)
                .expect("decompress");
            assert_eq!(d, sample);
        }

        // Verify >30d ZSTD(15) cold recompression preserves exact BLAKE3 payload.
        let payload = b"NIFTY_SILVER_TICK_L5_CANONICAL_ROW_001_002_003".repeat(200);
        let warm = zstd::bulk::compress(&payload, 3).expect("zstd3");
        let (cold, digest) = recompress_cold_zstd15(&warm, payload.len() + 1024).expect("zstd15");
        assert_eq!(digest, blake3::hash(&payload).to_hex().to_string());
        assert!(cold.len() <= warm.len());
    }
}
