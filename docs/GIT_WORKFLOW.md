# TrueFill Git Workflow & Branch Governance

`main` on `avneetsb/TrueFill` is strictly protected by both **GitHub Rulesets** (`main-strict-pr-only`, zero admin bypass `bypass_actors: []`) and **Classic Branch Protection** (`enforce_admins: true`), enforcing linear history, squash-only merges, CodeQL scanning, Secret Scanning Push Protection, and immutable `refs/tags/v*` release tags. All changes flow through short-lived branches or isolated Git worktrees and pull requests.

## Branch & PR Flow

```mermaid
flowchart LR
  Main["origin/main (protected, PR-only)"] -->|"cargo factory tx begin <slug> --from-origin"| WT[".factory-tx/<slug> (branch: tx/<slug>)"]
  WT -->|"Edit & local checks"| Verify["policy-proxy + cargo factory verify"]
  Verify -->|"Fail"| Fix["Fix or cargo factory tx abort <slug>"]
  Verify -->|"Pass"| Push["git push origin tx/<slug> (pre-push hook)"]
  Push -->|"cargo factory tx pr <slug> --title '...'"| PR["GitHub PR -> main"]
  PR -->|"CI Gate + Security + PR Hygiene + CodeQL"| Merge["Squash Merge (auto-delete branch)"]
  Merge --> Main
  Main -->|"cargo factory tx gc"| Clean["Prune merged worktrees"]
  Main -->|"cut-release.sh + tag vX.Y.Z"| Tag["Immutable Release Tag -> 8 GHCR Packages"]
```

## Worktree Transaction Workflow (`cargo factory tx`)

```bash
# 1. Start an isolated worktree branched from latest origin/main
cargo factory tx begin tf-p0-f1 --from-origin

# 2. Check active worktrees and dirty file counts
cargo factory tx status

# 3. Rebase onto latest origin/main if main moved forward
cargo factory tx sync tf-p0-f1

# 4. Run policy-proxy + verification, commit, push, and open/update PR
cargo factory tx pr tf-p0-f1 --title "feat(core): implement Price and Paise fixed-point types" --auto-merge

# 5. Clean up merged, closed, or orphaned worktrees
cargo factory tx gc
```

## Local Git Hooks (`make install-hooks`)

Run `make install-hooks` once after cloning to set `core.hooksPath = .githooks`:

- **`.githooks/pre-commit`:** Blocks direct commits on `main` (unless `ALLOW_MAIN_COMMIT=1`), blocks staging `.env`/private keys, and runs `./scripts/check-docs-freshness.sh --staged`, `./scripts/check-docs.sh`, and `./scripts/policy-proxy.sh`.
- **`.githooks/pre-push`:** Rejects direct pushes to `refs/heads/main`, allows immutable `refs/tags/v*` pushes and branch deletions, enforces allowed branch prefixes (`feat/`, `fix/`, `chore/`, `docs/`, `refactor/`, `perf/`, `test/`, `ci/`, `build/`, `tx/`, `release/`, `dependabot/`), and runs `./scripts/policy-proxy.sh`.

## Protected Guardrail Paths

Protected locally by `scripts/policy-proxy.sh` (`POLICY_ALLOW_PROTECTED=1`) and in CI by `.github/workflows/pr-hygiene.yml`:
`deny.toml`, `clippy.toml`, `rust-toolchain.toml`, `scripts/check-*.sh`, `scripts/policy-proxy.sh`, `.githooks/*`, `crates/arch-tests/*`, `crates/xtask/src/{verify,migrations_lint,main,tx}.rs`, `crates/xtask/Cargo.toml`, `.github/workflows/*`, and `infra/github/*`.

Modifying these paths in a PR requires either `dependabot[bot]` authorship, the `allow-guardrail-change` label, or the repo owner including `Guardrail-Change: <reason>` in the PR body.

## PR Auto-Merge Policy & Repo-as-Code (`infra/github/`)

- **`infra/github/repo-settings.json`:** TrueFill description, Wiki homepage, 20 topics, `is_template: false`, Discussions, squash-only merges, Secret Scanning + Push Protection, Dependabot alerts, and read-only Actions defaults.
- **`infra/github/labels.json`:** Complete 18-label taxonomy (`auto-merge`, `do-not-merge`, `hold`, `wip`, `allow-guardrail-change`, `breaking-change`, `security`, etc.).
- **`infra/github/automerge-policy.json`:** Owner non-draft PRs carrying `auto-merge` or non-major `dependabot[bot]` PRs auto-squash-merge once all checks pass.
- **`infra/github/main-ruleset.json` & `tag-ruleset.json`:** Zero-bypass branch and immutable `v*` tag rulesets, synced together with classic `main` branch protection via:

```bash
./scripts/bootstrap-github-repo.sh --dry-run --repo avneetsb/TrueFill
./scripts/bootstrap-github-repo.sh --repo avneetsb/TrueFill
```
