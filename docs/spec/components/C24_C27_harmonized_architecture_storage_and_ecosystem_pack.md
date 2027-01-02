# C24–C27 Harmonized Architecture, Storage & Ecosystem Pack

## 1. Unified Control Plane Topology
Phase 5 (`C24`–`C27`) adds zero new containers to TrueFill's lean default runtime while closing every security, credential lifecycle, broker auth, and bounded-observability control-plane gap:
- **C27 (`01 · Login, Auth & Security`)**: Vault-independent Argon2id + TOTP + pure-Rust WebAuthn passkeys + Caddy `forward_auth` + `ARCH-15` perimeter gate.
- **C25 (`16 · Secret Vault`)**: OpenBao `2.7.4` write-only admin client (`vault-admin.hcl`), 5-domain catalog, live `ARCH-04` ACL auditor/repairer, and `TFVS01` encrypted USB Raft snapshots (`<= 14` files).
- **C24 (`15 · Broker Hub`)**: Metadata-driven 3-broker catalog (`dhan`, `zerodha`, `fyers`), single-use 300 s PKCE OAuth + CAPTCHA manual paste (`RACE-27`), read-only 8-point probe + dual-source SEBI static IP verifier, and zero-restart `market-ingestor` `ArcSwap` NATS hot-reload.
- **C26 (`17 · Logs & Monitor`)**: Lock-free `ScrubbedNatsLogLayer` (`RACE-29`), capped Zstd-19 log archiver (`<= 256 MiB`), allowlisted `PromQueryId` proxy with Valkey fallback, Tempo waterfall normalizer, and dual-scrubbed `<= 10 MiB` diagnostic bundle.

## 2. Integrated C23 Stage-4 Live Readiness Gates
`crates/tf-analytics/src/readiness/control_plane.rs` integrates C24–C27 directly into `LIVE_TRADING` fail-closed readiness:
1. `vault_persistent_unsealed` (blocks `LocalDevMemoryOnly` or sealed OpenBao)
2. `brokers_authenticated_and_static_ip` (blocks expired tokens or mismatched SEBI static IPv4)
3. `vault_acl_policy_clean` (blocks any `ARCH-04` drift on `autofactory`)
4. `observability_within_cap` (warns at `>= 90%`, blocks above `98%` of `1.28 GB`)

## 3. Pure-Rust Crypto & Supply Chain (`0` `openssl-sys`)
- Added `chacha20poly1305 = "0.10.1"` and `p256 = "0.14"` (pure RustCrypto, MIT/Apache-2.0, zero C/OpenSSL bindings, patched `crypto-bigint 0.7.12` avoiding `RUSTSEC-2026-0387`).
- Reuses `argon2 0.5`, `blake3 1.8.9`, `ciborium 0.2.2`, `ed25519-dalek 3.0.0`, `totp-rs 6.0.0`, and `zstd 0.13`.

## 4. Combined Storage Footprint Budget
| Layer | Annual / Hard Cap | Enforcement Mechanism |
|---|---|---|
| PostgreSQL `m0025` (C24 metadata) | `< 3.0 MB/yr` | Metadata + probes only; zero raw tokens |
| PostgreSQL `m0026` (C25 metadata) | `< 1.5 MB/yr` | Masked catalog + audit + snapshot index |
| PostgreSQL `m0027` (C26 metadata) | `< 2.0 MB/yr` | Saved views, bookmarks, storage audits only |
| PostgreSQL `m0028` (C27 auth) | `< 2.0 MB/yr` | Single-owner auth/session/audit tables |
| **Total Phase 5 PostgreSQL** | **`< 8.5 MB/yr`** | Verified by `full_m0007_m0028_roundtrip.rs` |
| Prometheus + NATS `TF_LOGS` + Zstd-19 + Tempo | **`<= 1.28 GB`** | Verified by `observability_storage_caps` + hourly trimmer |
| Encrypted USB Raft Snapshots | **`<= 10 MB` (`<= 14` files)** | Auto-pruned by `app-secrets::snapshot` |

## 5. Sub-Specifications
- [CP_01 Architecture, ER Schema & Async Eventing](../subspecs/CP_01_architecture_er_schema_and_async_eventing.md)
- [CP_02 Rust Ecosystem, Scaffold, Coding Practices & Runbooks](../subspecs/CP_02_rust_ecosystem_scaffold_coding_and_runbooks.md)
- [CP_03 20-ADR & 6-RFC Register](../subspecs/CP_03_20_adr_and_6_rfc_register.md)
- [CP_04 186-Screen Paper-to-Backend Parity Matrix](../subspecs/CP_04_186_screen_paper_to_backend_parity_matrix.md)
