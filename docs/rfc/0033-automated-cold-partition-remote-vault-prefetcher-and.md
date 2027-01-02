# RFC-0033: Automated Cold-Partition Remote-Vault Prefetcher & Learned Zstd Dictionary Rotation Cadence

- **Original ID:** `RFC-C13-03`
- **Status:** Open (design note & graduation path)
- **Component:** [C13 Lakehouse](../spec/components/C13_medallion_data_pipeline.md)
- **Owning Spec Section:** [`RFC-C13-03` — Automated Cold-Partition Remote-Vault Prefetcher & Learned Zstd Dictionary Rotation Cadence](../spec/components/C13_medallion_data_pipeline.md#rfc-c13-03--automated-cold-partition-remote-vault-prefetcher--learned-zstd-dictionary-rotation-cadence)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Open Parameters:** Prefetch lookahead window (`1` vs `3` trading days), remote restore bandwidth cap (`50 MiB/s`), `host_probe`-scaled LRU local cache budget (`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`), and `3 × 112 KiB` `zstd 0.13` dictionary rotation cadence (monthly vs quarterly per broker protocol version).
- **Experimental Protocol:** Replay multi-year C04/C17 research sweeps fetching cold `ZSTD(15)` partitions lazily from `usb_vault_crypt` (or optional `gdrive_ultra_crypt`), measuring cache hit rate, tail scan latency, and incremental Bronze dictionary compression gains after broker wire-format updates.
- **Graduation Criteria:** `>= 92%` prefetch hit rate hiding remote transfer latency (`< 650 ms` p95 cold-day DataFusion scan) with zero unrecoverable dictionary-ID mismatches during historical re-parse audits.
