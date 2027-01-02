# CP_02 — Rust Ecosystem, Scaffold Integration, Coding Practices & Operator Runbooks

## 1. Pure-Rust Dependency Audit (`0` `openssl-sys`, `cargo deny check` Clean)
- `chacha20poly1305 = "0.10.1"` — AEAD envelope encryption for `C27` TOTP secrets (`TFA1`) and `C25` USB Raft snapshots (`TFVS01`).
- `p256 = "0.14"` (pure RustCrypto ECDSA, `crypto-bigint 0.7.12`, patched against `RUSTSEC-2026-0387`) + `ed25519-dalek = "3.0.0"` + `ciborium = "0.2.2"` — pure-Rust WebAuthn COSE ES256/EdDSA passkey verification with zero C/OpenSSL bindings.
- Reused workspace crates: `argon2 0.5`, `blake3 1.8.9`, `hmac 0.13`, `sha2 0.11`, `subtle 2.6`, `totp-rs 6.0.0`, `zeroize 1.9`, `zstd 0.13`, `arc-swap 1.9.5`.

## 2. Scaffold (`rust-app-scaffold`) & Workspace Coding Invariants
- All new modules strictly maintain `#![forbid(unsafe_code)]`, zero `.unwrap()`/`.expect()`/`panic!` outside `#[cfg(test)]`, and full rustdoc (`-D warnings`).
- All outbound HTTP (OpenBao admin, broker OAuth/probes, IP echo verifiers, Prometheus, Tempo, Alertmanager) runs strictly through `app_pools::HttpClientPool` (`ARCH-05`).
- All subkeys are derived via domain-separated `blake3::derive_key(...)` from configured secrets — zero hardcoded byte-array keys or static salts.
- All CLI recovery subcommands (`tf-cli auth`, `tf-cli vault`, `tf-cli brokers`, `tf-cli monitor`) forbid secret/password CLI flags to prevent shell-history leakage.

## 3. Solo-Operator Emergency Recovery Runbooks
1. **Locked Out After Brute-Force Attempts:** Run `tf-cli auth unlock-account` locally on the Mac host (clears Valkey + PG lockout immediately).
2. **Rebooted Mac with Sealed OpenBao:** Open `https://app.truefill.local/login` (succeeds even while Vault is sealed per `ADR-C27-02`), navigate to `16 · Secret Vault` (`g v`), and submit 2 of 3 unlock keys or upload your encrypted USB unlock bundle.
3. **Emergency Stop While Idle-Locked:** Click `EMERGENCY STOP` directly on `/locked` (`POST /oob-kill/trip` bypasses `423 Locked` in `< 100 ms`).
4. **Access Rule Drift (`P0`) on AutoFactory Role:** Navigate to `16 · Secret Vault` (`g v`) and click `Repair Access Rules` with 6-digit phone confirmation (or run `tf-cli vault audit-policies`).

## 4. References
- [C24–C27 Harmonized Pack](../components/C24_C27_harmonized_architecture_storage_and_ecosystem_pack.md)
- [CP_03 20-ADR & 6-RFC Register](CP_03_20_adr_and_6_rfc_register.md)
