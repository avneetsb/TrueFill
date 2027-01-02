//! Broker Integration Hub & Auth Console (`tf-p5-f3-t03..t06`).
//!
//! Pure-Rust (`#![forbid(unsafe_code)]`) metadata-driven Indian broker onboarding, write-only
//! OpenBao credential delegation (vault), 300s single-use PKCE OAuth + CAPTCHA manual paste
//! recovery (`RACE-27`), strictly read-only 8-point capability probing (`Paise(i64)`), and
//! dual-source SEBI static egress IPv4 verification (`HG-02`).

/// Redacted append-only broker authentication & lifecycle audit repository.
pub mod audit;
/// Declarative `BrokerDescriptor` provider registry (`dhan`, `zerodha`, `fyers`).
pub mod catalog;
/// Single-use 300s PKCE OAuth flow, CAPTCHA manual paste recovery, `RACE-27` mutex & wipe guard.
pub mod oauth;
/// Parameterized PostgreSQL repository for Broker Hub metadata & audit logs (`m0025` + `m0033`).
pub mod pg_store;
/// Strictly read-only 8-point broker capability probe and dual-source SEBI static IP verifier.
pub mod probe;
/// Non-secret Hub DTOs (`BrokerCardDto`, `BrokerCatalogDto`, `BrokerAuditEventDto`, etc.).
pub mod types;
/// Write-only credential onboarding & partial rotation delegating 100% to Vault `OpenBaoAdminClient`.
pub mod vault_onboarding;
