# Style Guide

Consistent formatting keeps diffs tiny, enables automated parity gates, and reduces friction for both humans and coding agents across TrueFill and its `rust-app-scaffold v1.2.3` base.

## Formatters & Linters

- **Rust (`edition = "2024"`, `resolver = "3"`):** Enforced via scaffold [rustfmt.toml](../rustfmt.toml) (`edition = "2024"`, `max_width = 100`, sorted imports) and workspace lints (`#![forbid(unsafe_code)]` outside quarantined `tf-sys-apple` and `tf-shm`; zero `.unwrap()` / `.expect()` / `panic!` / `todo!` / `unimplemented!` / `dbg!` / `exit` / `await_holding_lock`).
- **TOML:** Enforced via [.taplo.toml](../.taplo.toml).
- **YAML / Markdown / Shell / SQL / Dockerfiles:** Configured in `.yamllint.yml`, `.markdownlint.json`, `.shellcheckrc` (note: pass `--severity=warning` on CLI, never inside `.shellcheckrc`), `.sqlfluff` (PostgreSQL dialect), and `.hadolint.yaml`.
- **UI (TypeScript / React 19):** ESLint + TypeScript strict mode (`npm run typecheck && npm run lint`); zero browser trading math; zero manual custom trade entry bypass (`ADR-UI-06`).
- **Docs & Diagrams:**
  - Structured `#` / `##` / `###` headings with valid relative Markdown links (every link must resolve inside the repo).
  - Balanced fenced code blocks with explicit language tags (`rust`, `sql`, `mermaid`, `ebnf`, `text`, `bash`, `json`, `toml`).
  - **Mermaid rules:** Use only supported types (`flowchart`, `graph`, `sequenceDiagram`, `stateDiagram-v2`, `classDiagram`, `erDiagram`, `xychart-beta`). Always **double-quote** node labels containing parentheses `( )`, brackets `[ ]`, or special characters (e.g., `id["Label (Extra Info)"]`). Avoid HTML tags inside labels.
  - **No placeholder tokens:** Never leave unfinished placeholder markers, open-item tags, or unpopulated insertion brackets anywhere in specifications or ledgers.

## Naming Conventions

- `snake_case` for Rust modules, functions, source files, SQL tables/columns, and migration identifiers (`m0024_tf_*`).
- `PascalCase` for Rust structs/enums/traits, SQL enums in prose, and React components.
- `SCREAMING_SNAKE_CASE` for constants, environment variables (`TF_<DOMAIN>_<SETTING>`), and SQL check codes.
- `kebab-case` for workspace crates (`tf-*`, `app-*`), microservices (`services/*`), Docker containers (`truefill-*`), profiles, and Git branches.
- **Dot / Colon Namespaces:** NATS subjects use `tf.<domain>.<entity>`; Valkey keys use `tf:<domain>:<key>`; OpenBao KVv2 paths use `secret/truefill/<comp>/<entity>` (HTTP API inserts `/data/`).

## TrueFill Specification & Ledger Conventions

- **ADR / RFC Heading Format (Parity Gate 7):** Headings declaring new decisions MUST match `^#{2,4}\s+.*?\b(ADR-(?:C\d+|UI)-\d+)\b` or `\b(RFC-(?:C\d+|UI)-\d+)\b` (for example, `### \`ADR-C10-04\` — Title` or `### \`RFC-C10-03\` — Title`).
- **Numeric Precision Notation:** Always distinguish `Price(i64)` (`1e-4` INR, `₹0.05 = 500`), `Paise(i64)` (`1e-2` INR, `₹1.00 = 100`), `rate_1e8: i64` (`1.0% = 1_000_000`), and strictly non-monetary `Float16` (`±65504.0` saturated, `NaN` rejected).
- **Timestamps & Timezones:** Internal engine/storage clocks are strictly UTC nanoseconds (`i64`); display and Indian session rules specify `IST` (`UTC+05:30`) explicitly, routed solely through `tf-core::time` (`jiff 1.1.1`).
- **Prices & Currency in Prose:** Escape literal `$` as `\$` in prose so KaTeX does not interpret pairs as inline math; write `₹` directly in UTF-8 (`₹20/order`, `₹1,500 Cr`).
- **Automated Enforcement:** `./scripts/check-docs.sh` validates headings, relative links, balanced fences, and Mermaid syntax across all docs.
