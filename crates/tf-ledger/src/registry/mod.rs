//! C14 Canonical Permutation Search Registry (`tf-p3-f3-t2..t6`, `ADR-C14-01`, `ADR-C14-02`, `RACE-10`).

/// Seven-pass deterministic Strategy AST canonicalizer + RFC 8949 CBOR (`tf-p3-f3-t2`).
pub mod canonicalize;
/// Atomic 9-dimension trial lease claim, stale takeover, and `global_n` finalizer (`tf-p3-f3-t3`).
pub mod claim;
/// Monotonic global-N counter and single-shot holdout budget invariants (`tf-p3-f3-t3`).
pub mod counters;
/// Seven-dimension exploration coverage matrix aggregator (`tf-p3-f3-t5`).
pub mod coverage;
/// 180-day C18 anti-zombie retirement block and `DeadZonePrior` hyperboxes (`tf-p3-f3-t5`).
pub mod deadzone;
/// Nine-dimension length-prefixed BLAKE3 composite fingerprint hasher (`tf-p3-f3-t3`).
pub mod fingerprint;
/// Profile-driven NVMe Zstd(3) Parquet LRU memoization cache + Valkey read-through (`tf-p3-f3-t4`).
pub mod memo_cache;
