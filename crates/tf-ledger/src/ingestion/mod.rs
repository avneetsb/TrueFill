//! C08 non-blocking SPSC persistence sink, skip burst coalescer, and NVMe spill WAL
//! (`tf-p3-f6-t3`, `tf-p3-f6-t4`, `ADR-C08-01`, Conservation Law 7).

/// Zero-alloc `< 1.0 µs` SPSC `outbound_persist` sink (`32_768` slots) & tax-purity filter.
pub mod ring_emitter;
/// Valkey-backed `60 s` burst skip coalescer (`50_000/day` cap) keeping `taken=true` 100% lossless.
pub mod skip_coalescer;
/// CRC32C-framed local NVMe spill WAL sustaining `60 s+` Postgres outages (`>= 10_000 events/s`).
pub mod wal_spill;
