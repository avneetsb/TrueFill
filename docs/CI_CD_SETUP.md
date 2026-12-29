# TrueFill CI/CD Setup & Supply-Chain Pipeline

GitHub Actions workflows in `.github/workflows/` enforce strict parity with local gates, zero-bypass branch protection (`main-strict-pr-only` + classic branch protection), blocking Trivy SARIF + container image scanning, CodeQL analysis, and signed multi-arch GHCR releases for `avneetsb/TrueFill`.

## CI/CD & Release Topology

```mermaid
flowchart LR
  PR["PR / Push -> main"] --> Checks["checks (Rust 1.100.1 + Arch + Docs + arch-tests + cargo-deny)"]
  PR --> Lint["lint-infra (ShellCheck + yamllint + Hadolint)"]
  PR --> UI["ui-build (Node 22 + Vite + Vitest + Image)"]
  PR --> Hygiene["PR Hygiene & Guardrail Check (pr-hygiene.yml)"]
  PR --> Sec["Dependency, Secret & Posture Audit (security.yml + blocking Trivy SARIF)"]
  PR --> CodeQL["CodeQL Code Scanning (Rust / JS-TS / Actions)"]
  Checks --> Matrix["docker-build (6 Buildx GHA-cached TrueFill images)"]
  Lint --> Matrix
  UI --> Matrix
  Matrix --> Gate["CI Gate (Single Required Aggregator)"]
  Gate --> Merge["Squash Merge to protected main"]
  Sec --> Merge
  CodeQL --> Merge
  Hygiene --> Merge
  Merge --> Wiki["wiki-sync.yml -> TrueFill GitHub Wiki"]
  Merge --> Tag["Immutable Tag vX.Y.Z"]
  Tag --> Release["release.yml (8 Multi-Arch GHCR + Trivy + SBOM + SLSA + Cosign + GitHub Release)"]
```

## Workflows

| Workflow | Trigger | Purpose |
|---|---|---|
| **`ci.yml`** | Push / PR to `main` | Runs `checks` (arch, docs, freshness, lifecycle, Compose configs, fmt, clippy, `arch-tests`, benches, `env-sync --check`, `check-migrations`, OpenAPI drift, `cargo-deny`), `lint-infra` (`shellcheck`, `yamllint`, `hadolint`), `ui-build` (`typecheck`, `lint`, Vitest `npm test`, `build`, lowercase `truefill/ui:ci` image), 6-image Buildx GHA-cached `docker-build` (incl. `db`), and the **`CI Gate`** aggregator. |
| **`security.yml`** | Push / PR / weekly cron | `cargo-deny`, `cargo check --workspace --all-features --locked`, UI `npm audit --omit=dev --audit-level=high`, **blocking Trivy filesystem/IaC scan** (`exit-code: "1"`, `aquasecurity/trivy-action@v0.36.0`) uploading SARIF via `github/codeql-action/upload-sarif@v4`, and secret/Docker/OpenBao Raft+TLS hardening checks. |
| **`pr-hygiene.yml`** | PR events on `main` | Enforces Conventional Commit PR titles, blocks `.env`/private keys, and gates protected guardrail files behind `dependabot[bot]`, label `allow-guardrail-change`, or repo owner `Guardrail-Change: <reason>`. |
| **`pr-automerge.yml`** | PR events on `main` | Evaluates `infra/github/automerge-policy.json`; refuses fork/draft/blocked (`do-not-merge`, `hold`, `wip`) PRs and enables squash auto-merge with branch deletion for owner PRs labeled `auto-merge` or non-major `dependabot[bot]` PRs. |
| **`repo-bootstrap.yml`** | Push to `main` (`infra/github/**`) / manual | Syncs labels via `GITHUB_TOKEN` and full settings/Secret Scanning/CodeQL/classic branch protection/rulesets via `REPO_ADMIN_TOKEN`. |
| **`release.yml`** | Tag `v*` / `release: published` / manual | Enforces `CHANGELOG.md` + `docs/templates/RELEASE_NOTES_TEMPLATE.md` + `.github/release.yml`, builds & pushes **8 native multi-arch (`linux/amd64` + `linux/arm64`) images** to `ghcr.io/avneetsb/truefill/*` with `OCI_SOURCE=https://github.com/avneetsb/TrueFill`, runs blocking Trivy image scans before attestation & Cosign signing, and publishes the templated GitHub Release. |
| **`rollback.yml`** | Manual (`workflow_dispatch`) | Verifies an existing `vX.Y.Z` tag across all 8 GHCR images and re-tags `:latest` back to that digest (requires typing `ROLLBACK`). |
| **`ghcr-cleanup.yml`** | Monthly cron / manual | Prunes untagged GHCR manifests older than 30 days while keeping the 5 most recent (`snok/container-retention-policy@v3.1.0`). |
| **`wiki-sync.yml`** | Push to `main` (`docs/wiki/**`) | Mirrors `docs/wiki/*.md` (excluding `README.md`) to `https://github.com/avneetsb/TrueFill/wiki` automatically. |
| **`.github/dependabot.yml`** | Weekly | Grouped minor/patch updates for Cargo, npm (`/ui`), Docker, and GitHub Actions. |

## Strict Branch Rules & Security Posture

Declaratively stored under `infra/github/` and applied idempotently via `./scripts/bootstrap-github-repo.sh --repo avneetsb/TrueFill`:

- **`main-strict-pr-only` (`infra/github/main-ruleset.json`) + Classic `main` Branch Protection:** zero admin bypass (`bypass_actors: []`, `enforce_admins: true`), squash-only linear history, deletion & non-fast-forward blocked, required thread resolution, strict status checks (`CI Gate`, `Dependency, Secret & Posture Audit`, `PR Hygiene & Guardrail Check`), and native **CodeQL** `code_scanning` gate.
- **`immutable-release-tags` (`infra/github/tag-ruleset.json`):** blocks deletion and force-update on `refs/tags/v*`.
- **Secret Scanning & Push Protection:** Enabled alongside Dependabot vulnerability alerts, automated security fixes, and Private Vulnerability Reporting.

See [GIT_WORKFLOW.md](GIT_WORKFLOW.md) and [RELEASE_PROCESS.md](RELEASE_PROCESS.md) for day-to-day commands.
