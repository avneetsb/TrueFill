# ADR-0009: OpenBao Secrets + Strict Anti-CAPTCHA Manual Fallback

- **Original ID:** `ADR-C01-03`
- **Status:** Proposed
- **Component:** [C01 Brokers](../spec/components/C01_broker_gateway_market_data.md)
- **Owning Spec Section:** [`ADR-C01-03` — OpenBao Secrets + Strict Anti-CAPTCHA Manual Fallback](../spec/components/C01_broker_gateway_market_data.md#adr-c01-03--openbao-secrets--strict-anti-captcha-manual-fallback)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Daily SEBI 2FA requires automated TOTP/OAuth at `08:45 IST`, yet storing MPINs or TOTP seeds in `.env` files risks credential theft, and attempting to defeat broker CAPTCHAs violates security policy and causes account lockouts.
- **Decision:** Store all broker credentials exclusively in OpenBao (`secret/truefill/broker/brokers/{broker_account_id}`) and daily sessions in `secret/truefill/broker/sessions/{broker_account_id}` (KV v2 API `secret/data/truefill/broker/...`, read-only to C19 `tf-watchdog` for emergency `CANCEL_ALL`), wrap runtime secrets in `ZeroizeOnDrop` `SecretString`, apply `< 3 s` RFC 6238 boundary waiting, and immediately halt retries upon CAPTCHA/403 in favor of a C12 `P0` manual UI login flow.
- **Alternatives Considered:** (1) Encrypted local TOML file — rejected (weak auditability and key rotation); (2) Headless browser scraping for OAuth/CAPTCHA — rejected (brittle, violates anti-bot rules, risks SEBI/broker ban).
- **Quantified Consequences:** Zero plaintext secrets on disk or in Valkey/logs; deterministic `< 5 s` operator notification whenever a broker modifies its login UI.
- **Reversibility:** Medium — swapping secret stores only touches `crates/tf-brokers/src/auth.rs`.
