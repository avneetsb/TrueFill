# TrueFill Release Process & Multi-Arch GHCR Publishing

Every TrueFill release is reproducible, contract-checked, multi-arch (`linux/amd64` + `linux/arm64`), Trivy-scanned, SPDX SBOM-annotated, SLSA provenance-attested, and keyless Cosign-signed on GitHub Container Registry (`ghcr.io/avneetsb/truefill/*`).

## Release & GHCR Pipeline

```mermaid
flowchart TD
    Prep["scripts/cut-release.sh --version X.Y.Z"] --> PR["PR to main (CI Gate + Security + PR Hygiene + CodeQL)"]
    PR --> Tag["Immutable SemVer tag vX.Y.Z (tag-ruleset.json)"]
    Tag --> Verify["release.yml: Verify (check-all, check-migrations, OpenAPI bundle)"]
    Verify --> Publish["build-arch (8 native amd64 + arm64 images -> ghcr.io/avneetsb/truefill/*)"]
    Publish --> Attest["Blocking Trivy Image Scan + SBOM + SLSA Provenance + Cosign Sign"]
    Attest --> GHRel["GitHub Release (CHANGELOG notes + OpenAPI tar.gz + SHA256SUMS)"]
    GHRel --> Pull["Zero-compile pull: make up-ghcr / deploy-solo.sh --pull --version vX.Y.Z"]
```

## Published TrueFill GHCR Packages (`ghcr.io/avneetsb/truefill/*`)

| Package | Context / Dockerfile | Role |
|---|---|---|
| `api-gateway` | `infra/docker/Dockerfile.rust` | OpenAPI 3.1 REST gateway, WS proxy & `/oob-kill/*` route |
| `event-worker` | `infra/docker/Dockerfile.rust` | NATS JetStream consumer, C11 Lanes 1–2 scheduler, C08/C10/C12/C13/C21 worker |
| `ml-service` | `infra/docker/Dockerfile.rust` | Pure-Rust ML service (Linux CI/VPS runtime) |
| `migrator` | `infra/docker/Dockerfile.rust` | One-shot SeaORM migrator (`m0001..m0024`) |
| `factory-control` | `infra/docker/Dockerfile.rust` | Opt-in non-production developer studio sidecar (`--profile studio`) |
| `ui` | `ui/Dockerfile` | React 19 + `shadcn/ui` TrueFill Operator Cockpit PWA (`alpine` + unprivileged `nginx:8080`) |
| `db` | `infra/db/Dockerfile` | PostgreSQL 17 + `pgvector` + `export-db` (Trivy-clean, POSIX `setpriv` wrapper) |
| `tools` | `infra/docker/Dockerfile.tools` | Pinned Rust `1.100.1` + CodeGraph + Beads + linters container |

## Step-by-Step Release Checklist

1. Ensure all targeted PRs are squash-merged to `main` and `CI Gate` is green.
2. Take a safety backup (`make backup`) before deploying schema changes.
3. Ensure `## [Unreleased]` in [../CHANGELOG.md](../CHANGELOG.md) contains detailed release bullets (`scripts/cut-release.sh` and `release.yml` fail fast if missing).
4. Run `./scripts/cut-release.sh --version X.Y.Z` on a release branch (`release/vX.Y.Z`) — bumps `Cargo.toml`, syncs workspace versions in `Cargo.lock`, bumps `ui/package.json` + `ui/package-lock.json`, and rolls `CHANGELOG.md` — then merge via PR to `main`.
5. Push the annotated immutable SemVer tag from synced `main`:
   ```bash
   git tag -a vX.Y.Z -m "Release vX.Y.Z" && git push origin vX.Y.Z
   ```
6. `.github/workflows/release.yml` enforces `docs/templates/RELEASE_NOTES_TEMPLATE.md` + `.github/release.yml`, builds all **8 native multi-arch (`linux/amd64` + `linux/arm64`) GHCR images** under `ghcr.io/avneetsb/truefill/*` with `OCI_SOURCE=https://github.com/avneetsb/TrueFill`, runs blocking Trivy image scans (`CRITICAL,HIGH`, `ignore-unfixed: true`), attaches SPDX SBOM + SLSA provenance + Cosign OIDC signatures, and publishes the templated GitHub Release with exact SHA-256 manifest digests.
7. Pull signed images anywhere via `make up-ghcr` or `./scripts/deploy-solo.sh --prod --pull --verify-signatures --version vX.Y.Z`.
8. Old untagged GHCR manifests are pruned automatically by `.github/workflows/ghcr-cleanup.yml`.

See also [CI/CD Setup](CI_CD_SETUP.md) and [Production Operations](PRODUCTION_OPS.md).
