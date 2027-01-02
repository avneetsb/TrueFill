# TrueFill Security Policy

## Supported Versions

Only the latest release line on `main` receives security fixes and signed multi-arch GHCR container updates (`ghcr.io/avneetsb/truefill/*`).

| Version | Supported |
|---------|-----------|
| `0.1.x` / `main` | Yes |
| Older pre-releases | No |

## Private Vulnerability Reporting

Do **not** open a public issue for security vulnerabilities.

1. Use GitHub's **Security -> Advisories -> Report a vulnerability** form (`https://github.com/avneetsb/TrueFill/security/advisories/new`, Private Vulnerability Reporting enabled).
2. Include reproduction steps, affected crate/service/commit or GHCR image digest, and impact assessment.
3. Maintainers will acknowledge receipt promptly and coordinate a patched release tag.

## TrueFill Defense-in-Depth Security Baseline

- **Operator Authentication (`app-auth`):** `SingleOwnerAuth` (Argon2id + HMAC-SHA256 cookies/API keys + RFC 6238 TOTP overrides for sensitive governance/tax actions) is enforced on all `/api/*` routes; login is rate-limited via `app-resilience::RateLimiter`.
- **Zero Plaintext Broker or Platform Secrets:** Only `.env.example` is committed; Secret Scanning and Push Protection are enforced on GitHub alongside local `.githooks/pre-commit`. All broker tokens (`secret/truefill/broker/brokers/*`), alert keys, and backup keys live in **OpenBao KVv2** (Raft + TLS in production, `IPC_LOCK`, never `disable_mlock`), wrapped in zeroized `SecretString` / `RedactedText`. Anti-CAPTCHA manual OAuth fallback is mandatory (`ADR-C01-03`).
- **Cryptographic Promotion Certificates (`C18`):** Every live opening order requires a valid `283 B` canonical `TRUEFILL-CERT-V1` signed by OpenBao Transit Ed25519 (`ed25519-dalek` `verify_strict`).
- **Triple-Walled Research Isolation (`C17`):** `tf-research-worker` is blocked from live broker submission, live OpenBao secrets, and live PG/NATS subjects via `ARCH-04`, PostgreSQL `tf_autofactory_role`, and NATS ACLs.
- **Static-IP Egress Allowlist (`truefill-egress`):** Outbound HTTPS traffic routes exclusively through Envoy 1.40 (`:3128`) allowlisting only Dhan, Zerodha, Fyers, NSE/BSE/MCX archives, Telegram, and ntfy; all other FQDNs return `403`.
- **Fail-Closed Kill Switch (`C19`):** Out-of-band `/oob-kill/trip` -> `127.0.0.1:9199` (`tf-watchdog`) and `384 B` POSIX SHM `/tf_kill_watchdog_v1` enforce `< 5 s` emergency cancellation even under engine deadlock.
- **Supply-Chain & Image Scanning:** `cargo-deny` (100% free OSS, zero advisories/yanked crates), `npm audit`, blocking Trivy FS + container image scans (`exit-code: "1"`), CodeQL (`code_scanning` ruleset), SPDX SBOM, SLSA provenance, and keyless Cosign OIDC signatures on every release.
