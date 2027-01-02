# TrueFill Implementation Plan — Phase 0 (`tf-p0-f1`, `tf-p0-f2`): Scaffold Bootstrap & `tf-core` Primitives

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p0-f1, tf-p0-f2` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P0_F1["tf-p0-f1\n(Atomic Leaf Beads)"]
  TF_P0_F2["tf-p0-f2\n(Atomic Leaf Beads)"]
  TF_P0_F1 --> TF_P0_F2
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P0_F1 f0
  class TF_P0_F2 f1
```

---
## 2. Feature `tf-p0-f1` — Initialize `rust-app-scaffold v1.2.3` Baseline

#### `tf-p0-f1` — Initialize `rust-app-scaffold v1.2.3` Baseline
- **Bead ID:** `tf-p0-f1`
- **Parent:** `tf-p0`
- **Type:** `feature`
- **Estimated Effort:** `~25 min (6 atomic leaves < 5 min each)`
- **Research Completed:** `yes`
- **Owning Component(s):** [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [Rust Ecosystem](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md), [Naming Registry](../../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md)

##### Objective
Bootstrap TrueFill cleanly on `rust-app-scaffold v1.2.3` with `truefill-*` container identities, zero demo service artifacts, active git hooks, synced `.env` templates, explicit `deny.toml` crate bans, and a passing baseline check.

##### Description
Executes the exact six bootstrap actions defined in Pillar 3 Section 2.2 and Pillar 4 Section 1.3 before any TrueFill crates are introduced, ensuring any future failure isolates unambiguously to new code rather than scaffold drift.

##### Context
Grounded in `rust-app-scaffold v1.2.3` (`scripts/init-project.sh`, `scripts/remove-demo.sh`, `Makefile`, `deny.toml`).

##### Priority
`P0`

##### Dependencies
- `tf-p0`

##### Predecessors
- None (first feature of `tf-p0`)

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (all container prefixes match `truefill-*` and `deny.toml` bans match Pillar 4 verbatim).
- [ ] Workspace safety lints green (`unsafe_code = "forbid"` preserved intact across scaffold crates).
- [ ] Zero plaintext secrets (`.env` generated from `.env.example`, uncommitted, zero hardcoded keys).
- [ ] `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass cleanly.
- [ ] Verification evidence logged for all `6` leaves (`tf-p0-f1-t1`..`tf-p0-f1-t6`) prior to closing.
- [ ] **Single Machine Verifier:** `make check && cargo deny check`

##### Activity Log
- `2026-12-27` — Feature decomposed into 6 atomic leaves grounded in inspected `rust-app-scaffold v1.2.3`.

##### Decisions
- Run `remove-demo.sh --apply` before adding `crates/tf-*` so `scaffold-demo` never pollutes `Cargo.lock` or Compose.

---

#### `tf-p0-f1-t1` — Run `init-project.sh` for `truefill` identities
- **Bead ID:** `tf-p0-f1-t1`
- **Parent:** `tf-p0-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [Naming Registry](../../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md)

##### Objective
Rename scaffold workspace metadata, Compose containers, networks, volumes, OpenAPI title, and UI headers to the canonical `truefill` project slug.

##### Description
Run `./scripts/init-project.sh --project truefill --api api-gateway --worker event-worker --ml ml-service --migrator migrator --ui ui --demo scaffold-demo` inside the copied `rust-app-scaffold v1.2.3` repository root so every container resolves to `truefill-*`.

##### Context
Exact CLI flags verified against `rust-app-scaffold/scripts/init-project.sh` (POSIX shell, zero host Python/Node/Rust required).

##### Priority
`P0`

##### Dependencies
- `tf-p0`

##### Predecessors
- None

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (`truefill-api-gateway`, `truefill-event-worker`, `truefill-ml-service`, `truefill-migrator`, `truefill-ui`, `truefill-db`, `truefill-redis`, `truefill-nats`, `truefill-openbao` match Pillar 2).
- [ ] Workspace safety lints green (`[workspace.lints]` unchanged).
- [ ] Zero plaintext secrets introduced into tracked manifests.
- [ ] `cargo fmt --all -- --check` clean (no Rust formatting regressions).
- [ ] Script output summary recorded in Activity Log.
- [ ] **Single Machine Verifier:** `grep -q 'container_name: truefill-api-gateway' compose.yaml && grep -q 'truefill' Cargo.toml`

##### Activity Log
- `2026-12-27` — Leaf authored from inspected `init-project.sh`.

##### Decisions
- Pass explicit service slugs matching Pillar 2 rather than relying on defaults.

---

#### `tf-p0-f1-t2` — Execute `remove-demo.sh` to strip `scaffold-demo`
- **Bead ID:** `tf-p0-f1-t2`
- **Parent:** `tf-p0-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md)

##### Objective
Remove the throwaway `scaffold-demo` service cleanly from `Cargo.toml`, Compose manifests, Caddy routes, and GHCR release markers.

##### Description
Execute `./scripts/remove-demo.sh --apply` after `tf-p0-f1-t1` completes so zero demo crate, route, or container remains in TrueFill.

##### Context
Per `rust-app-scaffold v1.2.3`, `remove-demo.sh` strips `scaffold-demo` across all `DEMO` markers cleanly.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f1-t1`

##### Predecessors
- `tf-p0-f1-t1`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (`services/scaffold-demo` absent and removed from `Cargo.toml`).
- [ ] Workspace safety lints green (workspace manifest remains valid TOML).
- [ ] Zero plaintext secrets introduced.
- [ ] `cargo metadata --no-deps --format-version 1` parses cleanly without `scaffold-demo`.
- [ ] Removal summary recorded in Activity Log.
- [ ] **Single Machine Verifier:** `test ! -d services/scaffold-demo && ! grep -q 'scaffold-demo' Cargo.toml compose.yaml`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 3 Section 2.2.

##### Decisions
- Apply removal once up front instead of carrying `--profile demo` baggage.

---

#### `tf-p0-f1-t3` — Install scaffold pre-commit git hooks
- **Bead ID:** `tf-p0-f1-t3`
- **Parent:** `tf-p0-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md)

##### Objective
Enable `.githooks/pre-commit` enforcing docs-freshness and secret-leak guards on every local commit.

##### Description
Run `make install-hooks` to configure Git `core.hooksPath` to `.githooks` and verify hook executables carry mode `+x`.

##### Context
Verified in `rust-app-scaffold/Makefile` target `install-hooks`.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f1-t2`

##### Predecessors
- `tf-p0-f1-t2`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (`core.hooksPath` points to `.githooks`).
- [ ] Workspace safety lints green (no lint config touched).
- [ ] Zero plaintext secrets guard active in `.githooks/pre-commit`.
- [ ] Hook script is executable and exits zero on clean dry-run.
- [ ] Configured `core.hooksPath` output recorded in Activity Log.
- [ ] **Single Machine Verifier:** `make install-hooks && test "$(git config --get core.hooksPath)" = ".githooks" && test -x .githooks/pre-commit`

##### Activity Log
- `2026-12-27` — Leaf authored from `Makefile` `install-hooks`.

##### Decisions
- Use repository `.githooks` directly with zero third-party hook manager dependencies.

---

#### `tf-p0-f1-t4` — Synchronize baseline `.env` templates via `env-sync`
- **Bead ID:** `tf-p0-f1-t4`
- **Parent:** `tf-p0-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [Naming Registry](../../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md)

##### Objective
Generate the local uncommitted `.env` file non-destructively from `.env.example` containing baseline infra keys plus `TF_*` defaults.

##### Description
Run `make env-sync` and confirm `.env` stays ignored by Git (`git check-ignore .env`) while exposing canonical local defaults for PostgreSQL, Valkey, NATS, OpenBao, and Envoy.

##### Context
`make env-sync` preserves any existing operator values while appending missing keys from `.env.example`.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f1-t2`

##### Predecessors
- `tf-p0-f1-t2`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (all required scaffold keys present in `.env`).
- [ ] Workspace safety lints green (no source files modified).
- [ ] Zero plaintext secrets committed (`.env` confirmed git-ignored).
- [ ] `make env-sync` exits `0` idempotently on repeat run.
- [ ] Confirmation output recorded in Activity Log.
- [ ] **Single Machine Verifier:** `make env-sync && test -f .env && git check-ignore -q .env`

##### Activity Log
- `2026-12-27` — Leaf authored from `Makefile` `env-sync`.

##### Decisions
- Never commit populated `.env`; track solely sanitized `.env.example`.

---

#### `tf-p0-f1-t5` — Add explicit bans to `deny.toml`
- **Bead ID:** `tf-p0-f1-t5`
- **Parent:** `tf-p0-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [Rust Ecosystem](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md), [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md)

##### Objective
Lock TrueFill's explicit banned dependency list inside `deny.toml` so broken, C++-heavy, or Python-bridge crates can never enter `Cargo.lock`.

##### Description
Append the six `[bans.deny]` entries from Pillar 4 Section 1.3 into root `deny.toml`: `burn-tch`, `burn-flex`, `gemm-f16`, `ort`, `openssl-sys`, and `pyo3`, each with its exact rationale string. Preserve existing OSS license allowlist, `wildcards = "deny"`, `allow-wildcard-paths = true`, `unknown-git = "deny"`, `yanked = "deny"`, and existing scaffold advisory ignores (`RUSTSEC-2026-0543` tracked for `tf-core::time -> jiff`, `RUSTSEC-2026-0620` AVX-512 cfg).

##### Context
Grounded in `rust-app-scaffold/deny.toml` and Pillar 4 Section 1.2–1.3 (`burn-tch -> zip 0.6.6` conflict and `burn-flex -> gemm-f16` ARM64 inline-asm breakage).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f1-t2`

##### Predecessors
- `tf-p0-f1-t2`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (exact 6 banned crates present: `burn-tch`, `burn-flex`, `gemm-f16`, `ort`, `openssl-sys`, `pyo3`).
- [ ] Workspace safety lints green (zero license allowlist relaxation; `wildcards = "deny"` intact).
- [ ] Zero plaintext secrets in `deny.toml`.
- [ ] `cargo deny check bans licenses sources` passes cleanly on baseline workspace.
- [ ] `deny.toml` diff summary recorded in Activity Log.
- [ ] **Single Machine Verifier:** `for c in burn-tch burn-flex gemm-f16 ort openssl-sys pyo3; do grep -q "name = \"$c\"" deny.toml || exit 1; done && cargo deny check bans`

##### Activity Log
- `2026-12-27` — Leaf authored directly from Pillar 4 Section 1.3 and inspected `rust-app-scaffold/deny.toml`.

##### Decisions
- Keep `RUSTSEC-2026-0543` ignore strictly paired with `tf-p0-f2-t7` (`tf-core::time` facade backed by `jiff 1.1.1`).

---

#### `tf-p0-f1-t6` — Verify scaffold baseline with `make check`
- **Bead ID:** `tf-p0-f1-t6`
- **Parent:** `tf-p0-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md)

##### Objective
Prove the initialized `truefill` scaffold passes every formatting, Clippy, migration, architecture, test, and supply-chain check before adding TrueFill domain crates.

##### Description
Execute `make check && cargo deny check` cleanly against the stripped, renamed `truefill` baseline and record the exact green baseline commit hash.

##### Context
Establishing a green baseline isolates every subsequent Phase 0 regression cleanly to `tf-p0-f2` or `tf-p0-f3`.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f1-t3`
- `tf-p0-f1-t4`
- `tf-p0-f1-t5`

##### Predecessors
- `tf-p0-f1-t3`, `tf-p0-f1-t4`, `tf-p0-f1-t5`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (all baseline scaffold checks pass unchanged).
- [ ] Workspace safety lints green (`clippy -D warnings` reports zero warnings).
- [ ] Zero plaintext secrets reported by `pre-commit` / `arch-tests`.
- [ ] `make check` passes `100%` (`fmt`, `clippy`, `deny`, `arch`, `docs`, `check-migrations`, `test`).
- [ ] Green baseline output and git SHA recorded in Activity Log.
- [ ] **Single Machine Verifier:** `make check && cargo deny check`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 3 Section 2.2.

##### Decisions
- Block `tf-p0-f2` and infra tasks until baseline verification exits `0`.

---

---

## 3. Feature `tf-p0-f2` — Create 20 `crates/tf-*` Crates & `tf-core` Primitives

#### `tf-p0-f2` — Create 21 `tf-*` Crates and `tf-core` Primitives
- **Bead ID:** `tf-p0-f2`
- **Parent:** `tf-p0`
- **Type:** `feature`
- **Estimated Effort:** `~40 min (9 atomic leaves < 5 min each)`
- **Research Completed:** `yes`
- **Owning Component(s):** [Naming Registry](../../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md), [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [Coding & DoD](../../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md), [C01 Sub-Spec](../../spec/subspecs/C01_broker_wire_protocols_and_black76_math.md)

##### Objective
Register all `21` `crates/tf-*` packages (`20` base + 21st `tf-screener`) at `# FACTORY_ANCHOR:workspace_members` under strict `S1`–`S3` rules, wire auto-detected `infra/.env.host-auto` generation (`crates/tf-compute::host_probe` / `tf-cli host detect`), and implement the complete zero-I/O `crates/tf-core` domain foundation verified by unit and `proptest` suites.

##### Description
Creates `19` safe `#![forbid(unsafe_code)]` crates (incl. `tf-screener` in `tf-p0-f2-t9`) plus the `2` audited FFI leaf skeletons (`tf-sys-apple`, `tf-shm`), then fills `tf-core` with exact `Price(i64)`, `Paise(i64)`, `i128` rounding helpers, 6-part `InstrumentId`/`InstrumentKey(u64)`, `256 B #[repr(C, align(128))] TickL5`, `Provenance`/`BrokerId`/`OrderIntent`/`client_order_id`/`broker_tag`, `SecretString` (`ZeroizeOnDrop`), and `tf-core::time` facade.

##### Context
Every Phase 1–4 crate depends directly on `tf-core` types and workspace declarations frozen here.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f1` (`tf-p0-f1-t6`)

##### Predecessors
- `tf-p0-f1`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (exact 20 crate names, byte offsets, enums, and codecs match Pillar 2 & C01 Sub-Spec).
- [ ] Workspace safety lints green (`[lints] workspace = true` on 18 safe crates; quarantined lints on `tf-sys-apple` & `tf-shm`).
- [ ] Zero plaintext secrets (`SecretString` `ZeroizeOnDrop` redacts `Debug`/`Display`).
- [ ] `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` clean.
- [ ] All `9` leaves (`tf-p0-f2-t1`..`tf-p0-f2-t9`) closed with test evidence.
- [ ] **Single Machine Verifier:** `cargo test -p tf-core && cargo check --workspace`

##### Activity Log
- `2026-12-27` — Feature decomposed into 8 atomic leaves.
- `2026-12-28` — Added `tf-p0-f2-t9` (21st crate `tf-screener` + `infra/.env.host-auto` auto-detected Compose env contract).

##### Decisions
- Defer service binaries (`services/market-ingestor`, `services/trading-engine`, `services/research-worker`, `bins/tf-watchdog`, `bins/tf-cli`, `bins/tf-chaos-runner`) wiring to their owning Phase 1–2 features while reserving their names in Pillar 2.

---

#### `tf-p0-f2-t1` — Scaffold 20 `crates/tf-*` workspace skeletons
- **Bead ID:** `tf-p0-f2-t1`
- **Parent:** `tf-p0-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [Naming Registry](../../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md)

##### Objective
Create all `20` `crates/tf-*` library crate skeletons wired at `# FACTORY_ANCHOR:workspace_members` with `publish = false` (S1) and exact lint isolation (S3).

##### Description
Create: `tf-core`, `tf-black76`, `tf-sys-apple`, `tf-shm`, `tf-rules`, `tf-lakehouse`, `tf-compute`, `tf-brokers`, `tf-rms`, `tf-oms`, `tf-constraints`, `tf-governance`, `tf-strategy`, `tf-ml`, `tf-position`, `tf-regime`, `tf-ledger`, `tf-kernel`, `tf-tax`, and `tf-chaos`. Set `publish = false` and `[lints] workspace = true` in the `18` safe crates; set `publish = false` and the explicit quarantined lint block (`unsafe_code = "allow"`, `unsafe_op_in_unsafe_fn = "deny"`, `undocumented_unsafe_blocks = "deny"`, all Clippy denies kept active) in `crates/tf-sys-apple/Cargo.toml` and `crates/tf-shm/Cargo.toml`.

##### Context
Exact `Cargo.toml` anchor and quarantined lint block taken verbatim from Pillar 3 Sections 2.3 and 3.2.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f1-t6`

##### Predecessors
- `tf-p0-f1-t6`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (exact 20 `crates/tf-*` directories registered under `[workspace.members]` at `# FACTORY_ANCHOR:workspace_members`).
- [ ] Workspace safety lints green (`18` crates carry `[lints] workspace = true`; `tf-sys-apple` and `tf-shm` keep every panic/unwrap/undocumented_unsafe Clippy deny).
- [ ] Zero plaintext secrets in skeleton manifests or `lib.rs` files.
- [ ] `cargo check --workspace` compiles all `20` skeletons cleanly with zero warnings.
- [ ] Crate count (`20`) and `publish = false` audit recorded in Activity Log.
- [ ] **Single Machine Verifier:** `test "$(ls -d crates/tf-* | wc -l | tr -d ' ')" -eq 20 && test "$(grep -l 'publish = false' crates/tf-*/Cargo.toml | wc -l | tr -d ' ')" -eq 20 && cargo check --workspace`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 3 Sections 2.3 & 3.2.

##### Decisions
- Keep `tf-brokers` as a single crate (with 5 adapter modules in Phase 1–2) matching Pillar 2 & ADR decisions.

---

#### `tf-p0-f2-t2` — Implement `tf-core` fixed-point arithmetic helpers
- **Bead ID:** `tf-p0-f2-t2`
- **Parent:** `tf-p0-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/tf-core/src/fixed_point.rs`, [Coding & DoD](../../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)

##### Objective
Implement exact integer `Price(i64)` (`1e-4` INR), `Paise(i64)` (`1e-2` INR), `MoneyError`, and overflow-safe `i128`/`u128` rounding helpers with zero floats.

##### Description
Add `crates/tf-core/src/fixed_point.rs` exporting `Price(pub i64)`, `Paise(pub i64)`, `MoneyError` (`thiserror 2.0`: `Overflow`, `DivisionByZero`), `round_half_up_u128(num: u128, den: u128) -> Result<Paise, MoneyError>`, `round_half_even_i128(num: i128, den: i128) -> Result<Paise, MoneyError>`, and `cashflow_paise(dir: i64, qty: i64, p_from: Price, p_to: Price) -> Result<Paise, MoneyError>`. Derive `Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize`.

##### Context
Exact implementation contract defined in Pillar 8 Section 3.3 (`₹1.00 = Price(10_000) = Paise(100)`, `₹0.05 = Price(500)`).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t1`

##### Predecessors
- `tf-p0-f2-t1`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (`Price(10_000) == ₹1.00`, `Paise(100) == ₹1.00`, both rounding modes exact).
- [ ] Workspace safety lints green (zero `f32`/`f64`, zero `unwrap`/`expect`/`panic`, `#![forbid(unsafe_code)]`).
- [ ] Zero plaintext secrets.
- [ ] `cargo clippy -p tf-core --all-targets -- -D warnings` passes cleanly.
- [ ] Public doc comments present on every exported type and function.
- [ ] **Single Machine Verifier:** `cargo clippy -p tf-core --all-targets -- -D warnings && ! grep -En '\b(f32|f64)\b' crates/tf-core/src/fixed_point.rs`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 8 Section 3.3.

##### Decisions
- Never provide implicit `From<f64>` conversions on `Price` or `Paise`; keep statutory half-up and banker's half-even distinct functions.

---

#### `tf-p0-f2-t3` — Implement 6-part `InstrumentId` with `InstrumentKey(u64)`
- **Bead ID:** `tf-p0-f2-t3`
- **Parent:** `tf-p0-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/tf-core/src/instrument.rs`, [Naming Registry](../../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md), [C01 Sub-Spec](../../spec/subspecs/C01_broker_wire_protocols_and_black76_math.md)

##### Objective
Implement the canonical 6-part `InstrumentId` parser/formatter and deterministic BLAKE3 `InstrumentKey(u64)` hash derivation.

##### Description
Add `crates/tf-core/src/instrument.rs` implementing `{EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY_YYYYMMDD|PERP}:{STRIKE_1E4|0}:{EQ|FUT|CE|PE}` with strict validation (`InstrumentError` via `thiserror 2.0`), `Display`/`FromStr` round-trip, and `InstrumentKey(pub u64)` computed strictly as little-endian first 8 bytes of `blake3("TF_INST_V1\0" || canonical_id)`.

##### Context
Exact domain-separated hash formula specified in C01 Sub-Spec Section 1.1 (`byte 0..8` of `TickL5`).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t1`

##### Predecessors
- `tf-p0-f2-t1`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (all 6 fields, `PERP` for cash, `0` strike for EQ/FUT, `TF_INST_V1\0` domain prefix).
- [ ] Workspace safety lints green (zero panics on malformed strings, `#![forbid(unsafe_code)]`).
- [ ] Zero plaintext secrets.
- [ ] `cargo clippy -p tf-core --all-targets -- -D warnings` passes cleanly.
- [ ] Golden vector check verified against canonical `NFO:NIFTY:OPT:20261231:245000000:CE`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-core --lib instrument && cargo clippy -p tf-core -- -D warnings`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 2 Section 1.2 and C01 Sub-Spec Section 1.1.

##### Decisions
- Add `blake3 = "1.8.9"` to `[workspace.dependencies]` (MIT/Apache-2.0/CC0-1.0, Pillar 4 verified).

---

#### `tf-p0-f2-t4` — Implement `256 B` aligned `TickL5` struct
- **Bead ID:** `tf-p0-f2-t4`
- **Parent:** `tf-p0-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/tf-core/src/market_data.rs`, [C01 Sub-Spec](../../spec/subspecs/C01_broker_wire_protocols_and_black76_math.md)

##### Objective
Define the exact cache-aligned `256 B #[repr(C, align(128))] TickL5` and `16 B DepthLevel` structs with compile-time layout assertions.

##### Description
Add `crates/tf-core/src/market_data.rs` matching C01 Sub-Spec Section 1.1 byte-for-byte: `instrument_key: u64` (`0..8`), `exchange_ts_ns: i64` (`8..16`), `recv_ts_ns: i64` (`16..24`), `agg_out_ts_ns: i64` (`24..32`), `ltp: i64` (`32..40`), `atp: i64` (`40..48`), `volume: u64` (`48..56`), `oi: u64` (`56..64`), `ltq: u32` (`64..68`), `total_buy_qty: u32` (`68..72`), `total_sell_qty: u32` (`72..76`), `flags: u16` (`76..78`), `broker_id: u8` (`78..79`), `provenance: u8` (`79..80`), `seq_no: u64` (`80..88`), `_reserved: [u8; 8]` (`88..96`), `bids: [DepthLevel; 5]` (`96..176`), `asks: [DepthLevel; 5]` (`176..256`). Include `const _: ()` assertions for exact size, alignment, and field offsets (`offset_of!`).

##### Context
Apple Silicon P-cores use `128`-byte cache lines; packing header + top 2 bids in Cache Line 0 eliminates false sharing on `SpscRing128`.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t1`

##### Predecessors
- `tf-p0-f2-t1`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (`size_of::<TickL5>() == 256`, `align_of::<TickL5>() == 128`, `size_of::<DepthLevel>() == 16`, every `offset_of!` matches C01 Sub-Spec).
- [ ] Workspace safety lints green (`#![forbid(unsafe_code)]`, zero heap fields, `Copy` derived).
- [ ] Zero plaintext secrets.
- [ ] `cargo clippy -p tf-core --all-targets -- -D warnings` passes cleanly.
- [ ] Flag bitmask constants (`FLAG_CROSSED`..`FLAG_PRE_OPEN`) documented.
- [ ] **Single Machine Verifier:** `cargo test -p tf-core --lib market_data && cargo check -p tf-core`

##### Activity Log
- `2026-12-27` — Leaf authored from C01 Sub-Spec Section 1.1.

##### Decisions
- Use `core::mem::offset_of!` (stable in Rust `1.95+`/`1.100.1`) inside `const _: ()` blocks with zero `unsafe`.

---

#### `tf-p0-f2-t5` — Implement order identity codecs in `tf-core`
- **Bead ID:** `tf-p0-f2-t5`
- **Parent:** `tf-p0-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/tf-core/src/order.rs`, `crates/tf-core/src/broker.rs`, `crates/tf-core/src/codec.rs`, [Naming Registry](../../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md)

##### Objective
Implement `Provenance(u8)`, `BrokerId(u8)`, `OrderIntent`, and the lossless 22-char `client_order_id` <-> 18-char alphanumeric `broker_tag` codec.

##### Description
Add:
- `broker.rs`: `#[repr(u8)] BrokerId { Dhan = 1, Zerodha = 2, Fyers = 3, Sim = 255 }` with safe `TryFrom<u8>` (3 segment-locked live brokers: `Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX; AngelOne & Upstox pruned).
- `market_data.rs` (re-export): `#[repr(u8)] Provenance { LiveReal = 1, HistReal = 2, BackfillSynth = 3, FullSynth = 4 }` with safe `TryFrom<u8>`.
- `order.rs`: `OrderIntent { Opening, ScaleIn, RiskReducing, EmergencyFlatten }`.
- `codec.rs`: `ClientOrderId` (`TF-{m}-{d5}-{s2}-{q8}`, 22 ASCII chars) <-> `BrokerTag18` (`TF{m}{d5}{s2}{q8}`, 18 uppercase alphanumeric chars) via `encode_broker_tag` and `decode_broker_tag`.

##### Context
Exact discriminant values and `22 <-> 18` tag formats match Pillar 2 Section 1.2 and Pillar 8 Section 3.5 (`TF-L-20456-01-00000042` <-> `TFL204560100000042`).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t1`

##### Predecessors
- `tf-p0-f2-t1`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (all `BrokerId`, `Provenance`, `OrderIntent` discriminants and `22 <-> 18` format exact).
- [ ] Workspace safety lints green (zero `unwrap`/`expect`/`panic`, strict input validation returning `CodecError`).
- [ ] Zero plaintext secrets.
- [ ] `cargo clippy -p tf-core --all-targets -- -D warnings` passes cleanly.
- [ ] Round-trip golden vector test `TF-L-20456-01-00000042` <-> `TFL204560100000042` passes.
- [ ] **Single Machine Verifier:** `cargo test -p tf-core --lib codec && cargo test -p tf-core --lib broker`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 2 Section 1.2.

##### Decisions
- Make `BrokerTag18` alphanumeric-only so Fyers `orderTag` restrictions pass with zero per-broker mangling.

---

#### `tf-p0-f2-t6` — Implement zeroized `SecretString` wrapper type
- **Bead ID:** `tf-p0-f2-t6`
- **Parent:** `tf-p0-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/tf-core/src/secret.rs`, [Coding & DoD](../../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)

##### Objective
Provide the canonical `tf_core::SecretString` re-export over scaffold `app_core::SecretString` (`zeroize 1.9`, `ZeroizeOnDrop`) that never leaks secret values via logs, `Debug`, or `Display`.

##### Description
Add `crates/tf-core/src/secret.rs` re-exporting `app_core::SecretString` (wrapping `String` with `ZeroizeOnDrop`, custom `Debug` and `Display` printing strictly `"[REDACTED]"`, explicit `expose_secret(&self) -> &str` accessor, and constant-time equality helper via `subtle::ConstantTimeEq`). Do not duplicate a separate wrapper struct; keep `Serialize` unimplemented so credentials cannot serialize into JSON DTOs, audit logs, or NATS payloads.

##### Context
Reuses `rust-app-scaffold v1.2.3` `app_core::SecretString` directly; enforced across the entire workspace by `ARCH-10` (`secret_hygiene.rs`) and Pillar 8 Section 3.5.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t1`

##### Predecessors
- `tf-p0-f2-t1`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (`Debug` and `Display` both render `"[REDACTED]"`; `Serialize` deliberately unimplemented).
- [ ] Workspace safety lints green (`#![forbid(unsafe_code)]`, reuses scaffold-pinned `zeroize 1.9` and `subtle 2.6`).
- [ ] Zero plaintext secrets emitted in panic/error/debug paths.
- [ ] `cargo clippy -p tf-core --all-targets -- -D warnings` passes cleanly.
- [ ] Unit test asserts `format!("{secret:?}") == "[REDACTED]"` and `format!("{secret}") == "[REDACTED]"`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-core --lib secret && cargo clippy -p tf-core -- -D warnings`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 8 Section 3.5 & `ARCH-10`.

##### Decisions
- Use `subtle::ConstantTimeEq` for HMAC/token equality comparisons inside `SecretString`.

---

#### `tf-p0-f2-t7` — Implement `tf-core::time` facade over `jiff`
- **Bead ID:** `tf-p0-f2-t7`
- **Parent:** `tf-p0-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/tf-core/src/time.rs`, [Rust Ecosystem](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)

##### Objective
Isolate all IST timezone, fixed-format date parsing, and US-DST MCX session close logic behind `tf-core::time` backed by `jiff 1.1.1` (retiring `chrono-tz` / `RUSTSEC-2026-0543` behind a single-file facade).

##### Description
Add `crates/tf-core/src/time.rs` exporting `IstTimestamp`, `TradingDate`, `TimeError` (`thiserror 2.0`), strict fixed-format parsers (`parse_yyyy_mm_dd`, `parse_yyyymmdd`, `from_unix_ns`), `nse_session_bounds(date)`, and `mcx_close_ist(date)` (`23:30 IST` during US-DST vs `23:55 IST` standard time) using `jiff 1.1.1`. Define a `Clock` trait with zero ambient `Utc::now()` or `jiff::Timestamp::now()` calls inside `tf-core` so `tf-kernel` stays strictly deterministic.

##### Context
Directly resolves `RUSTSEC-2026-0543` per Pillar 4 Section 4.4 (`jiff 1.1.1` behind 1-file `tf-core::time` facade).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t1`

##### Predecessors
- `tf-p0-f2-t1`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (`IstTimestamp`, `TradingDate`, `nse_session_bounds`, `mcx_close_ist` match Pillar 4 Section 4.4).
- [ ] Workspace safety lints green (zero ambient `SystemTime::now()` / `Utc::now()` inside `tf-core::time`).
- [ ] Zero plaintext secrets.
- [ ] `cargo clippy -p tf-core --all-targets -- -D warnings` passes cleanly.
- [ ] US-DST boundary tests verify MCX `23:30 IST` (summer) vs `23:55 IST` (winter).
- [ ] **Single Machine Verifier:** `cargo test -p tf-core --lib time && ! grep -En '(Utc|Local|SystemTime|Timestamp)::now' crates/tf-core/src/time.rs`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 4 Section 4.4.

##### Decisions
- Domain crates import exclusively from `tf_core::time` (never `jiff` or `chrono_tz` directly).

---

#### `tf-p0-f2-t8` — Add `tf-core` unit proptest verification suite
- **Bead ID:** `tf-p0-f2-t8`
- **Parent:** `tf-p0-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/tf-core/tests/core_invariants.rs`

##### Objective
Verify all `tf-core` arithmetic, identity, layout, codec, secret, and time invariants using deterministic `proptest 1.6` properties and golden tests.

##### Description
Add `crates/tf-core/tests/core_invariants.rs` testing:
1. `round_half_up_u128` monotonicity and half-tie up behavior + `round_half_even_i128` unbiased zero-drift sum across symmetric pairs.
2. `cashflow_paise` overflow rejection on `i64::MAX` boundaries.
3. `InstrumentId` parse/format round-trip and `InstrumentKey(u64)` determinism across `1_000` generated instruments.
4. `TickL5` `256 B` / `align(128)` / zero-padded reserved bytes assertions.
5. `ClientOrderId` <-> `BrokerTag18` bijection across all modes, days, strategies, and sequence counters.
6. `SecretString` redaction across `Debug`/`Display` and constant-time equality.
7. `tf-core::time` strict rejection of malformed date strings and US-DST transition dates.

##### Context
Reuses scaffold-pinned `proptest 1.6`; zero network, DB, or ambient clock dependencies.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t2`
- `tf-p0-f2-t3`
- `tf-p0-f2-t4`
- `tf-p0-f2-t5`
- `tf-p0-f2-t6`
- `tf-p0-f2-t7`

##### Predecessors
- `tf-p0-f2-t2`..`tf-p0-f2-t7`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (all 7 property groups match `tf-core` contracts).
- [ ] Workspace safety lints green (production `src/` has zero `unwrap`/`expect`/`panic`; test-only relaxes permitted inside `tests/`).
- [ ] Zero plaintext secrets in test fixtures (synthetic strings prefixed `TEST_ONLY_`).
- [ ] `cargo test -p tf-core` passes `100%` deterministically on macOS ARM64 and Linux.
- [ ] Pass count recorded in Activity Log.
- [ ] **Single Machine Verifier:** `cargo test -p tf-core --test core_invariants`

##### Activity Log
- `2026-12-27` — Leaf authored to close `tf-p0-f2`.

##### Decisions
- Run `PROPTEST_CASES=256` default locally for `< 2 s` feedback; CI can elevate via env var.

---

#### `tf-p0-f2-t9` — Scaffold `tf-screener` and adaptive Compose overlays
- **Bead ID:** `tf-p0-f2-t9`
- **Parent:** `tf-p0-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/tf-screener`, `infra/.env.host-auto`, C22, [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md)

##### Objective
Scaffold `crates/tf-screener` (`#![forbid(unsafe_code)]`, 21st `tf-*` crate) at `# FACTORY_ANCHOR:workspace_members` and add the auto-detected `infra/.env.host-auto` contract (generated by `crates/tf-compute::host_probe` / `tf-cli host detect`, `Docker RAM = clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`, `TF_OLLAMA_ENABLED = (total_ram_gb >= 64)`).

##### Description
Add `crates/tf-screener` (`publish = false`, `[lints] workspace = true` enforcing `#![forbid(unsafe_code)]` — bringing Phase 0 totals to `21` `tf-*` crates (`19` safe + `2` quarantined unsafe leaves; 22nd crate `tf-analytics` added in Phase 1 `tf-p1-f12-t2` for `22` total: `20` safe + `2` unsafe)). Define the auto-detected `infra/.env.host-auto` contract generated by `crates/tf-compute::host_probe` / `tf-cli host detect` (`Docker RAM = clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`, `TF_OLLAMA_ENABLED = (total_ram_gb >= 64)`), passed cleanly via `--env-file infra/.env.host-auto` over `compose.yaml` + `compose.native.yaml` (for both Macs and unknown Linux/macOS cloud VMs).

##### Context
Note on ID: assigned collision-free `tf-p0-f2-t9` because `tf-p0-f2-t7` already owns the `tf-core::time` `jiff` facade. Unblocks Phase 1 C22 Dynamic Universe Screener (`tf-p1-f10`) and single-host `host_probe` Runtime & Portable Vault (`tf-p1-f11`).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t1`

##### Predecessors
- `tf-p0-f2-t1`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] `crates/tf-screener` registered at `# FACTORY_ANCHOR:workspace_members` with `publish = false` and `[lints] workspace = true` (`21` total `crates/tf-*`).
- [ ] Zero `unsafe` code (`#![forbid(unsafe_code)]`) and zero `f32`/`f64` scoring types.
- [ ] Zero plaintext secrets in `infra/.env.host-auto`.
- [ ] Compose parses cleanly with `--env-file infra/.env.host-auto` over `compose.yaml` + `compose.native.yaml`.
- [ ] **Single Machine Verifier:** `test "$(ls -d crates/tf-* | wc -l | tr -d ' ')" -eq 21 && docker compose -f compose.yaml -f compose.native.yaml --env-file infra/.env.host-auto config -q && cargo check -p tf-screener`

##### Activity Log
- `2026-12-28` — Added `tf-p0-f2-t9` scaffolding 21st crate `tf-screener` + `infra/.env.host-auto` auto-detected Compose env contract.

##### Decisions
- Kept `tf-p0-f2-t7` untouched for `tf-core::time` (`jiff`) and assigned `tf-p0-f2-t9` cleanly with zero ID collision.

---

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P0_f3_arch_tests_and_infra](P0_f3_arch_tests_and_infra.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
