# LIB-03 — Deep Integration Guide: Brokers, Wire Protocols, Security & Exchange Formats

[Home](../../README.md) | [Libraries Index](README.md) | [Pillar 4: Rust Ecosystem](../RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Coding Practices](../CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)

| Metadata | Value |
|---|---|
| **Guide ID** | `LIB-03` |
| **Scope** | TLS WebSockets, Pregenerated Protobuf, Archive/XML & **Pure-Rust Circular PDF Parsing (`lopdf` + `pdf-extract`)**, Canonical CBOR, BLAKE3 Hashing, Ed25519 Strict Verification, TOTP/Zeroize, **NTP Skew Probe (`sntpc`)**, Bundled-TZDB Time, CSV/XLSX Export, HTTP Mocks, AST Guards |
| **Target Crates** | `crates/tf-brokers`, `crates/tf-core`, `crates/tf-rms`, `crates/tf-governance`, `crates/tf-lakehouse`, `crates/tf-tax`, `crates/arch-tests`, `bins/xtask` |
| **Related Components** | [C01](../../components/C01_broker_gateway_market_data.md) \| [C03](../../components/C03_indian_rms_span_charges.md) \| [C09](../../components/C09_unified_deterministic_kernel.md) \| [C10](../../components/C10_bitemporal_market_rules_ledger.md) \| [C13](../../components/C13_medallion_data_pipeline.md) \| [C14](../../components/C14_permutation_search_registry.md) \| [C18](../../components/C18_lifecycle_broker_approval_gates.md) \| [C19](../../components/C19_failsafe_kill_switch.md) \| [C21](../../components/C21_indian_itr_tax_accounting.md) |
| **Workspace Policy** | `#![forbid(unsafe_code)]`, zero OpenSSL C deps, zero `protoc` in normal builds, `ARCH-01..ARCH-13`, `deny.toml` (`yanked = "deny"`) |
| **Pin Notice** | Pins below (`tokio-tungstenite 0.30.0`, `prost 0.14.6`, `zip 9.10.1`, `ed25519-dalek 3.0.0`, `totp-rs 6.0.0`, `jiff 1.1.1`, `rust_xlsxwriter 0.107.0`) supersede earlier Pillar 4 baseline notes. |

---

## 0. Architecture Map — Wire, Security & Exchange Format Pipeline

```mermaid
flowchart LR
  subgraph IN["External Broker & Clearing Inputs"]
    WS["3 Segment-Locked Broker WS\n(Dhan F&O, Zerodha EQ, Fyers MCX)\ntokio-tungstenite 0.30.0\n(rustls-tls-webpki-roots)"]
    PB["Fyers TBT\nprost 0.14.6 (xtask pregen)"]
    ARC["NCL .spn.zip / Bhavcopy\nzip 9.10.1 + quick-xml 0.37\n+ flate2 1.1"]
  end
  subgraph NORM["Canonical Encoding & Time"]
    TIME["jiff 1.1.1 behind\ntf-core::time facade\n(IST FY + US-DST MCX)"]
    CBOR["ciborium 0.2.2 (RFC 8949\nbytewise helper) / cbor2 1.0.6"]
  end
  subgraph SEC["Cryptographic Trust & Auth"]
    B3["blake3 1.8.9\nTF_INST_V1 / TF_SNAP_* /\nrolling state_hash"]
    ED["ed25519-dalek 3.0.0\nverify_strict() on 283B Cert"]
    TOTP["totp-rs 6.0.0 + zeroize 1.9\n< 3s boundary sleep"]
  end
  subgraph OUT["Exports, Mocks & AST Gates"]
    EXP["rust_xlsxwriter 0.107.0\n+ csv 1.3 (8-file CA ZIP)"]
    QA["wiremock 0.6.5 (504/429)\n+ syn 2.0 / quote 1.0"]
  end
  WS --> PB & ARC
  PB & ARC --> TIME --> CBOR --> B3 --> ED
  TOTP --> WS
  TIME & ED --> EXP
  QA -. "gates CI contracts" .-> IN & SEC & OUT

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef norm fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef sec fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef qa fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef infra fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class WS,PB,ARC in
  class TIME,CBOR norm
  class B3,ED,TOTP sec
  class EXP ok
  class QA qa
```

---

## 1. `tokio-tungstenite = "0.30.0"` (`MIT`) — Zero-OpenSSL Market Data WebSockets

```toml
# crates/tf-brokers/Cargo.toml
[dependencies]
tokio-tungstenite = { version = "0.30.0", default-features = false, features = ["connect", "rustls-tls-webpki-roots"] }
futures-util      = "0.3"
tokio             = { version = "1", features = ["rt-multi-thread", "time", "macros"] }
```

`rustls-tls-webpki-roots` eliminates `openssl-sys` completely (`deny.toml`). Enforce `2_500 ms` pings, `5_000 ms` zombie detection, a reusable `64 KiB` binary staging slab, and RFC 6455 normal Close `1000`:

```rust
use std::borrow::Cow;
use std::time::Duration;
use futures_util::{SinkExt, StreamExt};
use tokio::time::{interval, Instant};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::protocol::{frame::coding::CloseCode, CloseFrame};
use tokio_tungstenite::tungstenite::{Error as WsError, Message};

const ZOMBIE_TIMEOUT: Duration = Duration::from_millis(5_000);
const PING_INTERVAL: Duration  = Duration::from_millis(2_500);

pub async fn run_broker_ws(
    url: &str,
    mut on_binary: impl FnMut(&[u8]),
    mut shutdown: tokio::sync::watch::Receiver<bool>,
) -> Result<(), WsError> {
    let (mut ws, _) = connect_async(url).await?;
    let (mut ping, mut last_rx, mut slab) = (interval(PING_INTERVAL), Instant::now(), Vec::with_capacity(65_536));
    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                let frame = CloseFrame { code: CloseCode::Normal, reason: Cow::Borrowed("clean-stop").into() };
                let _ = ws.close(Some(frame)).await;
                return Ok(());
            }
            _ = ping.tick() => {
                if last_rx.elapsed() > ZOMBIE_TIMEOUT { let _ = ws.close(None).await; return Err(WsError::ConnectionClosed); }
                ws.send(Message::Ping(b"tf".as_slice().into())).await?;
            }
            msg = ws.next() => match msg {
                Some(Ok(Message::Binary(b))) => { last_rx = Instant::now(); slab.clear(); slab.extend_from_slice(&b); on_binary(&slab); }
                Some(Ok(Message::Pong(_) | Message::Ping(_))) => last_rx = Instant::now(),
                Some(Ok(Message::Close(_))) | None => return Ok(()),
                Some(Err(e)) => return Err(e),
                _ => last_rx = Instant::now(),
            }
        }
    }
}
```

- **Gotchas:** `Message::Binary` carries `bytes::Bytes` (zero-copy `.as_slice()`); copy into `slab` only when a downstream decoder mutates frames (such as zlib inflate). Respect broker socket caps (`Dhan = 1` F&O: `5_000` instruments/socket; `Zerodha = 2` Cash EQ: `3_000` tokens/socket; `Fyers = 3` MCX COM: TBT/HSM caps).

---

## 2. `prost = "0.14.6"` + `prost-build = "0.14.6"` — `xtask` Pregenerated Protobuf

Generated `.rs` files commit directly into `crates/tf-brokers/src/proto_gen/` so CI and normal builds require **zero C++ `protoc` binary**.

| Strategy | Needs `protoc` in CI | Build Overhead | Schema Diff Visibility | Decision |
|---|---|---|---|---|
| **`xtask` Pregenerated `.rs` (committed)** | **No** | **Zero** | Exact Rust diff in PR | **Selected** |
| `protobuf-src` build dep | Builds C++ `protoc` | `+45–120 s` + CMake risk | Hidden in `target/` | Rejected |
| `rust-protobuf` | No | Extra codegen tree | Diverges from `prost`/`tonic` | Rejected |

```toml
# crates/tf-brokers/Cargo.toml (NO prost-build in [build-dependencies])
[dependencies]
prost = "0.14.6"

# bins/xtask/Cargo.toml (maintainer-only codegen)
[dependencies]
prost-build = "0.14.6"
```

```rust
// bins/xtask/src/proto_gen.rs
pub fn regenerate_broker_protos() -> std::io::Result<()> {
    let out = std::path::PathBuf::from("crates/tf-brokers/src/proto_gen");
    std::fs::create_dir_all(&out)?;
    prost_build::Config::new().out_dir(&out).compile_protos(
        &[
            "crates/tf-brokers/proto/fyers_tbt.proto",         // Fyers MCX 50-level TBT delta
        ],
        &["crates/tf-brokers/proto"],
    )
}
```

Reuse one `FeedResponse::default()` per socket calling `msg.clear(); msg.merge(frame)?;` (`0` steady-state allocs). Record `.proto` SHA-256 inside `proto_gen/mod.rs` so CI catches stale generated output.

---

## 3. Compression & Exchange Archives — `flate2 = "1.1"`, `quick-xml = "0.37"`, `zip = "9.10.1"`

```toml
# crates/tf-brokers, crates/tf-rms, crates/tf-tax
[dependencies]
flate2    = { version = "1.1", default-features = false, features = ["rust_backend"] }
quick-xml = "0.37"
zip       = { version = "9.10.1", default-features = false, features = ["deflate"] }
```

- **Eliminating `zip 0.6.6`:** Excluding `burn-tch` removed its legacy `zip 0.6.6` dependency and advisory, allowing pure-Rust `zip 9.10.1` (`deflate`-only, zero C `bzip2`/`zstd`).
- **`flate2 1.1` (Fyers zlib frames & archive streams):** Cap inflated output with `.take(4 * 1024 * 1024)` to block malformed frame OOM bombs.
- **`zip 9.10.1` Archives:** Reads NCL `.spn.zip` and Bhavcopy `.csv.zip`; writes C21 8-file CA ZIP `truefill_tax_{pan_masked}_{fy}_v{ver}.zip` (`01_summary_pnl_and_tax_computation.csv` .. `08_reconciliation_diffs_and_sha256_manifest.json`). Always check `entry.enclosed_name().is_some()` on external downloads.
- **`quick-xml 0.37` Streaming NCL `.spn` Parser (`< 20 MB` RSS):**

```rust
use std::io::{BufReader, Read};
use quick_xml::{events::Event, Reader};

pub fn count_span_risk_arrays<R: Read>(zip_r: R) -> Result<usize, Box<dyn std::error::Error>> {
    let mut arc = zip::ZipArchive::new(zip_r)?;
    let bounded = arc.by_index(0)?.take(1024 * 1024 * 1024); // 1 GiB zip-bomb ceiling
    let mut rdr = Reader::from_reader(BufReader::with_capacity(65_536, bounded));
    rdr.config_mut().trim_text(true);
    let (mut buf, mut count) = (Vec::with_capacity(4096), 0_usize);
    loop {
        match rdr.read_event_into(&mut buf)? {
            Event::Start(e) if e.name().as_ref() == b"ra" => count += 1,
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(count)
}
```

---

## 4. Canonical CBOR — `ciborium = "0.2.2"` & Optional `cbor2 = "1.0.6"`

```toml
# crates/tf-strategy/Cargo.toml and crates/tf-governance/Cargo.toml
[dependencies]
ciborium = "0.2.2" # Apache-2.0
serde    = { version = "1.0", features = ["derive"] }
# Optional Spike 1 drop-in with native RFC 8949 §4.2.1 bytewise key ordering:
# cbor2 = "1.0.6"  # MIT (KeyOrder::Bytewise)
```

> **CRITICAL Verified Caveat (`ciborium 0.2.2`):** `ciborium`'s `CanonicalValue` sorts maps by **RFC 8949 §4.2.3 length-first** order, **NOT** **RFC 8949 §4.2.1 bytewise lexicographic** order required for C14 AST dedup hashes (`"z"` = `0x61 0x7A` vs `"aa"` = `0x62 0x61 0x61` sort oppositely). Always sort via `cmp_value_rfc8949` over serialized bytes — or adopt `cbor2 = "1.0.6"` (`MIT`, native `KeyOrder::Bytewise`) if Spike 1 confirms lower allocation overhead.

```rust
use ciborium::value::Value;

pub fn cmp_value_rfc8949(a: &Value, b: &Value) -> std::cmp::Ordering {
    let (mut ba, mut bb) = (Vec::with_capacity(64), Vec::with_capacity(64));
    ciborium::into_writer(a, &mut ba).expect("CBOR encode");
    ciborium::into_writer(b, &mut bb).expect("CBOR encode");
    ba.cmp(&bb) // Strict RFC 8949 §4.2.1 bytewise lexicographic order
}

pub fn encode_canonical_rfc8949(v: &Value) -> Result<Vec<u8>, ciborium::ser::Error<std::io::Error>> {
    fn sort_rec(val: Value) -> Value {
        match val {
            Value::Array(xs) => Value::Array(xs.into_iter().map(sort_rec).collect()),
            Value::Map(mut m) => {
                m = m.into_iter().map(|(k, v)| (sort_rec(k), sort_rec(v))).collect();
                m.sort_by(|(ka, _), (kb, _)| cmp_value_rfc8949(ka, kb));
                m.dedup_by(|(ka, _), (kb, _)| cmp_value_rfc8949(ka, kb).is_eq());
                Value::Map(m)
            }
            other => other,
        }
    }
    let mut out = Vec::new();
    ciborium::into_writer(&sort_rec(v.clone()), &mut out)?;
    Ok(out)
}
```

Forbid floats inside hashed AST nodes (use integer bps) so NaN payloads and `-0.0` never corrupt C14 hashes.

---

## 5. Cryptographic Trust & Identity (`blake3`, `ed25519-dalek`, `totp-rs`, `zeroize`)

```mermaid
flowchart TB
  SEED["OpenBao KV v2 Seed\n(Zeroizing String)"] --> TOTP["totp-rs 6.0.0\nrem < 3s boundary sleep"]
  TOTP --> OB["OpenBao Transit Ed25519\nSign 283B TRUEFILL-CERT-V1"]
  INST["Canonical ID"] --> B1["blake3(\"TF_INST_V1\\0\" || id)[0..8]\nInstrumentKey(u64) LE"]
  PART["Parquet Files"] --> B2["blake3(\"TF_SNAP_LEAF_V1\\0\")\n-> NODE -> ROOT"]
  OB & B2 --> VER["ed25519-dalek 3.0.0\nverify_strict() (no malleability)"]
  VER -->|"Valid & !Revoked"| CACHE["CertCache::authorize()\n(< 200 ns, 0 alloc)"]
  VER -->|"Invalid / Tampered"| P0["HardBlock + C12 P0 Alert"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef hash fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef sec fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class SEED,INST,PART in
  class TOTP,OB sec
  class B1,B2 hash
  class VER gate
  class CACHE ok
  class P0 err
```

### 5.1 `blake3 = "1.8.9"` (`CC0-1.0 OR Apache-2.0`) — Domain Prefixes & Rolling `state_hash`

```toml
[dependencies]
blake3 = "1.8.9" # Do NOT enable rayon inside tf-kernel hot path
```

```rust
use blake3::Hasher;
pub const DOM_INST: &[u8]      = b"TF_INST_V1\0";
pub const DOM_SNAP_LEAF: &[u8] = b"TF_SNAP_LEAF_V1\0";
pub const DOM_SNAP_NODE: &[u8] = b"TF_SNAP_NODE_V1\0";
pub const DOM_SNAP_ROOT: &[u8] = b"TF_SNAP_ROOT_V1\0";

pub fn instrument_key_u64(canonical_id: &str) -> u64 {
    let mut h = Hasher::new();
    h.update(DOM_INST); h.update(canonical_id.as_bytes());
    u64::from_le_bytes(h.finalize().as_bytes()[0..8].try_into().expect("8B"))
}

pub fn merkle_leaf(rel: &str, hex: &str, rows: u64, min_ts: i64, max_ts: i64) -> [u8; 32] {
    let mut h = Hasher::new();
    h.update(DOM_SNAP_LEAF); h.update(rel.as_bytes()); h.update(b"\0");
    h.update(hex.as_bytes()); h.update(b"\0"); h.update(&rows.to_be_bytes());
    h.update(b"\0"); h.update(&min_ts.to_be_bytes()); h.update(b"\0");
    h.update(&max_ts.to_be_bytes());
    *h.finalize().as_bytes()
}

pub fn merkle_node(l: &[u8; 32], r: &[u8; 32]) -> [u8; 32] {
    let mut h = Hasher::new();
    h.update(DOM_SNAP_NODE); h.update(l); h.update(r);
    *h.finalize().as_bytes()
}

pub fn snapshot_root(rules_hex: &str, root: &[u8; 32]) -> [u8; 32] {
    let mut h = Hasher::new();
    h.update(DOM_SNAP_ROOT); h.update(rules_hex.as_bytes()); h.update(b"\0"); h.update(root);
    *h.finalize().as_bytes()
}
```

For C09 rolling `state_hash`, hash `prev_hash || seq_id.to_be_bytes() || event_tag || canonical_delta` (`< 200 ns` SIMD per checkpoint).

### 5.2 `ed25519-dalek = "3.0.0"` (`BSD-3-Clause`) — `Edition 2024` & Mandatory `verify_strict`

```toml
# crates/tf-governance/Cargo.toml — MSRV 1.85+, Edition 2024, default = ["fast", "zeroize"]
[dependencies]
ed25519-dalek = "3.0.0" # SigningKey auto-implements ZeroizeOnDrop
```

Standard `verify()` accepts certain malleable signatures. TrueFill **always** calls `VerifyingKey::verify_strict` over the exact `283 B` `TRUEFILL-CERT-V1` payload:

```rust
use ed25519_dalek::{Signature, VerifyingKey};

pub fn verify_cert_strict(pk: &[u8; 32], payload_283: &[u8; 283], sig_64: &[u8; 64]) -> bool {
    if &payload_283[0..16] != b"TRUEFILL-CERT-V1" { return false; }
    let Ok(vk) = VerifyingKey::from_bytes(pk) else { return false; };
    vk.verify_strict(payload_283, &Signature::from_bytes(sig_64)).is_ok()
}
```

### 5.3 `totp-rs = "6.0.0"` (`MIT`) + `zeroize = "1.9"` (`Apache-2.0 OR MIT`)

```toml
[dependencies]
totp-rs = { version = "6.0.0", default-features = false, features = ["gen_secret"] }
zeroize = { version = "1.9", features = ["derive"] }
```

```rust
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use totp_rs::{Algorithm, Secret, TOTP};
use zeroize::Zeroizing;

pub async fn generate_broker_totp(seed_b32: &str) -> Result<Zeroizing<String>, Box<dyn std::error::Error>> {
    let mut now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let rem = 30 - (now % 30);
    if rem < 3 {
        tokio::time::sleep(Duration::from_secs(rem + 1)).await; // Guard 30 s rollover
        now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    }
    let raw = Secret::Encoded(seed_b32.to_owned()).to_bytes()?;
    let totp = TOTP::new(Algorithm::SHA1, 6, 1, 30, raw)?;
    Ok(Zeroizing::new(totp.generate(now)))
}
```

Seeds live exclusively in OpenBao `secret/truefill/c01/brokers/{broker_account_id}`; `ARCH-10` rejects raw `String` secret fields across the workspace.

---

## 6. `jiff = "1.1.1"` (`MIT OR Unlicense`) — Bundled TZDB & `RUSTSEC-2026-0543`

```toml
# crates/tf-core/Cargo.toml (app-* crates remain on scaffold chrono 0.4)
[dependencies]
jiff = { version = "1.1.1", features = ["tzdb-bundle-always"] }
```

Isolating `jiff` inside `crates/tf-core/src/time.rs` resolves `RUSTSEC-2026-0543` with a bundled IANA TZDB (zero dependency on `/usr/share/zoneinfo` inside scratch Docker containers) for `Asia/Kolkata` FY boundaries and `America/New_York` US-DST MCX close shifts (`23:30 IST` EDT vs `23:55 IST` EST):

```rust
use jiff::{civil::date, tz::TimeZone, Timestamp};

pub fn mcx_close_hhmm_ist(y: i16, m: i8, d: i8) -> (u8, u8) {
    let ist = TimeZone::get("Asia/Kolkata").expect("bundled IST");
    let ny  = TimeZone::get("America/New_York").expect("bundled NY");
    let noon = date(y, m, d).at(12, 0, 0, 0).to_zoned(ist).expect("IST noon");
    let ny_z = noon.with_time_zone(ny);
    if ny_z.time_zone().to_offset_info(ny_z.timestamp()).dst().is_dst() { (23, 30) } else { (23, 55) }
}

pub fn indian_fy_label(utc_ns: i64) -> String {
    let ist = Timestamp::from_nanosecond(utc_ns as i128).expect("ns")
        .to_zoned(TimeZone::get("Asia/Kolkata").expect("bundled IST"));
    let start_y = if ist.month() >= 4 { ist.year() as i32 } else { ist.year() as i32 - 1 };
    format!("FY{start_y}-{:02}", (start_y + 1) % 100)
}
```

---

## 7. Exports, Contract Mocks & AST Guards

### 7.1 `rust_xlsxwriter = "0.107.0"` + `csv = "1.3"` — Formula-Injection Neutralization

```toml
[dependencies]
rust_xlsxwriter = "0.107.0" # MIT OR Apache-2.0
csv             = "1.3"     # Unlicense OR MIT
```

```rust
use std::borrow::Cow;

pub fn sanitize_text_cell(raw: &str) -> Cow<'_, str> {
    if raw.starts_with(['=', '+', '-', '@', '\t', '\r']) { Cow::Owned(format!("'{raw}")) }
    else { Cow::Borrowed(raw) }
}

pub fn write_rfc4180_text_rows<W: std::io::Write>(w: W, rows: &[Vec<String>]) -> csv::Result<()> {
    let mut wtr = csv::WriterBuilder::new().terminator(csv::Terminator::CRLF).from_writer(w);
    for row in rows {
        let safe: Vec<_> = row.iter().map(|s| sanitize_text_cell(s)).collect();
        wtr.write_record(safe.iter().map(|c| c.as_ref()))?;
    }
    wtr.flush()
}
```

Apply `sanitize_text_cell` strictly to **text** columns (never signed monetary columns, which format from integer paise per `ARCH-09`).

### 7.2 `wiremock = "0.6.5"` (`MIT OR Apache-2.0`) — Broker `504` / `429` Contract Mocks

```rust
use wiremock::{matchers::{method, path}, Mock, MockServer, ResponseTemplate};

pub async fn mount_broker_faults() -> MockServer {
    let srv = MockServer::start().await;
    Mock::given(method("POST")).and(path("/v2/orders"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "2"))
        .up_to_n_times(1).mount(&srv).await;
    Mock::given(method("GET")).and(path("/v2/positions"))
        .respond_with(ResponseTemplate::new(504)).mount(&srv).await;
    srv
}
```

Verify `CircuitBreaker::allow_guard()` honors `Retry-After` and marks timed-out `POST /v2/orders` as `Ambiguous` (zero blind retries that duplicate live orders).

### 7.3 `syn = "2.0"` + `quote = "1.0"` — `crates/arch-tests` (`ARCH-01..ARCH-13`)

```toml
# crates/arch-tests/Cargo.toml
[dependencies]
syn   = { version = "2.0", features = ["full", "visit"] }
quote = "1.0"
```

`cargo test -p arch-tests` enforces all 13 compile-time guards: `ARCH-01` (no ambient clock/RNG/`HashMap`/IO in kernel), `ARCH-02` (`unsafe` allowlist limited to `tf-sys-apple` + `tf-shm`), `ARCH-03..08` (`tf-chaos` prod ban, AutoFactory live isolation, `app-pools`, `--dump-openapi`, SQL `CHECK` guards, `Kernel::new` mandatory safety args), `ARCH-09..12` (float-free money, `SecretString` hygiene, Metal `Paise` ban, `cargo deny`), and `ARCH-13` (C22 `ActiveUniverseSnapshot`, `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`, `LiveBrokerAccountState` freshness check, and `host_session_locks` boot guard).

---

## 8. Consolidated Matrix & Traversal

| Crate | Pin | License | Critical Rule / Gotcha |
|---|---|---|---|
| `tokio-tungstenite` | `0.30.0` | `MIT` | `rustls-tls-webpki-roots`, `5_000 ms` zombie cutoff, Close `1000` |
| `prost` / `prost-build` | `0.14.6` | `Apache-2.0` | `xtask` pregenerated `.rs`; zero `protoc` in normal builds |
| `flate2` / `quick-xml` / `zip` | `1.1` / `0.37` / `9.10.1` | `MIT` / `Apache-2.0` | `4 MiB` inflate cap, `< 20 MB` `.spn` RSS, zero `zip 0.6.6` |
| `ciborium` / (`cbor2`) | `0.2.2` / (`1.0.6`) | `Apache-2.0` / `MIT` | §4.2.3 length-first trap; use `cmp_value_rfc8949` or `cbor2` §4.2.1 |
| `blake3` | `1.8.9` | `CC0-1.0 OR Apache-2.0` | `TF_INST_V1\0`, `TF_SNAP_{LEAF,NODE,ROOT}_V1\0`, no `rayon` on kernel |
| `ed25519-dalek` | `3.0.0` | `BSD-3-Clause` | MSRV `1.85+`, default `zeroize`, mandatory `verify_strict()` |
| `totp-rs` / `zeroize` | `6.0.0` / `1.9` | `MIT` / `Apache-2.0 OR MIT` | Sleep if `< 3 s` left in 30 s window; `Zeroizing<T>` custody |
| `jiff` | `1.1.1` | `MIT OR Unlicense` | Bundled TZDB fixes `RUSTSEC-2026-0543` behind `tf-core::time` |
| `rust_xlsxwriter` / `csv` | `0.107.0` / `1.3` | `MIT OR Apache-2.0` | Prefix `=`, `+`, `-`, `@` with `'` on text cells only |
| `wiremock` / `syn` / `quote` | `0.6.5` / `2.0` / `1.0` | `MIT OR Apache-2.0` | `429`/`504` fault mocks + `ARCH-01..ARCH-13` AST fitness gates |
| `lopdf` / `pdf-extract` | Pure-Rust v1 (`MIT`) | `MIT` | `C10` regulatory circular PDF text/table extraction (`JOB_C10_CIRCULAR_PDF_PARSER`; zero Python/Poppler; read-only draft rows) |
| `sntpc` | Pure-Rust v1 (`MIT`) | `MIT` | `60 s` SNTP clock-skew probe (`> 250 ms` `WARN` + `FLAG_CLOCK_SKEW`, `> 1,000 ms` `HARD BLOCK` new live entries `CLOCK_SKEW_BLOCK`) |

- **Siblings & Index:** [Libraries Index](README.md) | [LIB-02: ML, Statistics & Quant Math](LIB_02_ml_statistics_and_quant_math.md)
- **Pillars & Sub-Specs:** [Pillar 4](../RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [C01 Wire Spec](../../components/subspecs/C01_broker_wire_protocols_and_black76_math.md) | [C03 SPAN XML](../../components/subspecs/C03_span_16_scenario_and_indian_charges_tables.md) | [C18/C19 Crypto](../../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) | [C21 CA Pack](../../components/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md) | [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
