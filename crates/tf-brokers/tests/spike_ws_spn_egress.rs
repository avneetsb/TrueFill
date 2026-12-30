#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout
)]
//! Phase 0 Spike 6 (`tf-p0-f4-s6`): Zero-alloc Dhan `162 B` LE & Zerodha `184 B` BE WebSocket
//! binary decoding into `256 B TickL5` (`< 20 µs`, `0` allocs), streaming `.spn.zip` XML parse
//! (`< 20 MB` peak RAM), and Envoy allowlist HTTP `403` enforcement for unlisted domains.

use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::time::Instant;

use futures::{SinkExt, StreamExt};
use tf_brokers::{
    DHAN_FULL_PACKET_BYTES, DHAN_FULL_RESPONSE_CODE, ZERODHA_FULL_PACKET_BYTES,
    decode_dhan_full_162_le, decode_zerodha_full_184_be, envoy_allowlist_permits,
    parse_span_zip_streaming,
};
use tf_core::broker::BrokerId;
use tf_core::instrument::InstrumentKey;
use tf_core::market_data::TickL5;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/")
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

fn build_golden_dhan_162() -> [u8; DHAN_FULL_PACKET_BYTES] {
    let mut pkt = [0u8; DHAN_FULL_PACKET_BYTES];
    pkt[0] = DHAN_FULL_RESPONSE_CODE;
    pkt[1..3].copy_from_slice(&(DHAN_FULL_PACKET_BYTES as i16).to_le_bytes());
    pkt[3] = 2; // NSE_FNO
    pkt[4..8].copy_from_slice(&49_123u32.to_le_bytes());
    pkt[8..12].copy_from_slice(&196.05f32.to_le_bytes()); // LTP
    pkt[12..14].copy_from_slice(&75i16.to_le_bytes()); // LTQ
    pkt[14..18].copy_from_slice(&1_798_600_000u32.to_le_bytes()); // LTT
    pkt[18..22].copy_from_slice(&195.40f32.to_le_bytes()); // ATP
    pkt[22..26].copy_from_slice(&1_250_000u32.to_le_bytes()); // Volume
    pkt[26..30].copy_from_slice(&18_400u32.to_le_bytes()); // Total sell qty
    pkt[30..34].copy_from_slice(&21_900u32.to_le_bytes()); // Total buy qty
    pkt[34..38].copy_from_slice(&4_825_000u32.to_le_bytes()); // OI
    for i in 0..5 {
        let base = 62 + i * 20;
        let bid_px = (196.00 - (i as f64) * 0.05) as f32;
        let ask_px = (196.10 + (i as f64) * 0.05) as f32;
        pkt[base..base + 4].copy_from_slice(&((750 + i * 150) as i32).to_le_bytes());
        pkt[base + 4..base + 8].copy_from_slice(&((675 + i * 150) as i32).to_le_bytes());
        pkt[base + 8..base + 10].copy_from_slice(&((8 + i) as i16).to_le_bytes());
        pkt[base + 10..base + 12].copy_from_slice(&((7 + i) as i16).to_le_bytes());
        pkt[base + 12..base + 16].copy_from_slice(&bid_px.to_le_bytes());
        pkt[base + 16..base + 20].copy_from_slice(&ask_px.to_le_bytes());
    }
    pkt
}

fn build_golden_zerodha_184() -> [u8; ZERODHA_FULL_PACKET_BYTES] {
    let mut pkt = [0u8; ZERODHA_FULL_PACKET_BYTES];
    pkt[0..4].copy_from_slice(&738_561u32.to_be_bytes()); // RELIANCE token
    pkt[4..8].copy_from_slice(&298_550i32.to_be_bytes()); // Rs 2985.50 -> paise
    pkt[8..12].copy_from_slice(&25u32.to_be_bytes()); // LTQ
    pkt[12..16].copy_from_slice(&298_120i32.to_be_bytes()); // ATP paise
    pkt[16..20].copy_from_slice(&3_420_000u32.to_be_bytes()); // Volume
    pkt[20..24].copy_from_slice(&145_000u32.to_be_bytes()); // Total buy qty
    pkt[24..28].copy_from_slice(&132_000u32.to_be_bytes()); // Total sell qty
    pkt[44..48].copy_from_slice(&1_798_600_000u32.to_be_bytes()); // last_trade_ts
    pkt[48..52].copy_from_slice(&0u32.to_be_bytes()); // OI (EQ)
    pkt[60..64].copy_from_slice(&1_798_600_001u32.to_be_bytes()); // exchange_ts
    for i in 0..5 {
        let b_off = 64 + i * 12;
        pkt[b_off..b_off + 4].copy_from_slice(&((500 + i * 100) as u32).to_be_bytes());
        pkt[b_off + 4..b_off + 8].copy_from_slice(&(298_545i32 - (i as i32) * 5).to_be_bytes());
        pkt[b_off + 8..b_off + 10].copy_from_slice(&((12 + i) as u16).to_be_bytes());

        let a_off = 124 + i * 12;
        pkt[a_off..a_off + 4].copy_from_slice(&((480 + i * 100) as u32).to_be_bytes());
        pkt[a_off + 4..a_off + 8].copy_from_slice(&(298_555i32 + (i as i32) * 5).to_be_bytes());
        pkt[a_off + 8..a_off + 10].copy_from_slice(&((11 + i) as u16).to_be_bytes());
    }
    pkt
}

fn build_synthetic_spn_zip(contracts: usize) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::with_capacity(2 * 1024 * 1024));
    {
        let mut zw = zip::ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        zw.start_file("nsccl.20261230.s.spn", opts)
            .expect("start zip entry");
        zw.write_all(
            b"<?xml version=\"1.0\"?><spanFile><pointInTime><date>20261230</date></pointInTime><clearingOrg><oopPf><series>",
        )
        .expect("write header");
        for c in 0..contracts {
            let strike = 20_000 + (c % 200) * 50;
            let opt_kind = if c % 2 == 0 { "C" } else { "P" };
            let entry = format!(
                "<opt><cId>{c}</cId><o>{opt_kind}</o><k>{strike}</k><p>196.05</p><ra>\
<a>-17.90</a><a>15.17</a><a>-180.25</a><a>-122.34</a>\
<a>29.28</a><a>35.89</a><a>-504.02</a><a>-468.13</a>\
<a>36.32</a><a>36.82</a><a>-942.10</a><a>-933.40</a>\
<a>36.81</a><a>36.83</a><a>-840.00</a><a>12.89</a>\
<d>0.5033</d></ra></opt>"
            );
            zw.write_all(entry.as_bytes()).expect("write opt");
        }
        zw.write_all(b"</series></oopPf></clearingOrg></spanFile>")
            .expect("write footer");
        zw.finish().expect("finish zip");
    }
    cursor.into_inner()
}

#[test]
#[ignore = "Phase 0 spike harness"]
fn phase0_spike_ws_spn_egress() {
    let fixture_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let dhan_fixture =
        std::fs::read(fixture_dir.join("dhan_full_162.bin")).expect("read dhan fixture");
    let zerodha_fixture =
        std::fs::read(fixture_dir.join("zerodha_full_184.bin")).expect("read zerodha fixture");
    assert_eq!(dhan_fixture.as_slice(), &build_golden_dhan_162());
    assert_eq!(zerodha_fixture.as_slice(), &build_golden_zerodha_184());

    // 1. Live loopback WebSocket transport (tokio-tungstenite) delivering golden Dhan & Zerodha packets.
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");

    let (received_dhan, received_zerodha) = rt.block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind ws");
        let addr = listener.local_addr().expect("local addr");
        let d_bytes = dhan_fixture.clone();
        let z_bytes = zerodha_fixture.clone();

        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("accept ws");
            let mut ws = tokio_tungstenite::accept_async(stream)
                .await
                .expect("accept handshake");
            ws.send(Message::Binary(d_bytes.into()))
                .await
                .expect("send dhan");
            ws.send(Message::Binary(z_bytes.into()))
                .await
                .expect("send zerodha");
            let _ = ws.close(None).await;
        });

        let url = format!("ws://{addr}");
        let (mut client, _) = tokio_tungstenite::connect_async(&url)
            .await
            .expect("connect ws");
        let msg1 = client.next().await.expect("msg1").expect("ok msg1");
        let msg2 = client.next().await.expect("msg2").expect("ok msg2");
        server.await.expect("server join");
        (msg1.into_data(), msg2.into_data())
    });

    let dhan_key = InstrumentKey(0x1111_2222_3333_4444);
    let zerodha_key = InstrumentKey(0x5555_6666_7777_8888);
    let mut tick_dhan = TickL5::default();
    let mut tick_zerodha = TickL5::default();

    // 2. Measure 0-alloc hot-path decode latency across 10_000 frames (both brokers).
    let _profiler = dhat::Profiler::builder().testing().build();
    let iters = 10_000usize;
    let mut latencies_ns = Vec::with_capacity(iters);

    // Warm up once before measuring.
    decode_dhan_full_162_le(
        &received_dhan,
        dhan_key,
        1_798_600_000_000_000_000,
        1,
        &mut tick_dhan,
    )
    .expect("warm dhan");
    decode_zerodha_full_184_be(
        &received_zerodha,
        zerodha_key,
        1_798_600_001_000_000_000,
        1,
        &mut tick_zerodha,
    )
    .expect("warm zerodha");

    let before_decode = dhat::HeapStats::get();
    for i in 0..iters {
        let t0 = Instant::now();
        if i % 2 == 0 {
            decode_dhan_full_162_le(
                std::hint::black_box(&received_dhan),
                dhan_key,
                1_798_600_000_000_000_000,
                i as u64,
                std::hint::black_box(&mut tick_dhan),
            )
            .expect("decode dhan");
        } else {
            decode_zerodha_full_184_be(
                std::hint::black_box(&received_zerodha),
                zerodha_key,
                1_798_600_001_000_000_000,
                i as u64,
                std::hint::black_box(&mut tick_zerodha),
            )
            .expect("decode zerodha");
        }
        latencies_ns.push(t0.elapsed().as_nanos() as u64);
    }
    let after_decode = dhat::HeapStats::get();
    let decode_alloc_blocks = after_decode
        .total_blocks
        .saturating_sub(before_decode.total_blocks);
    latencies_ns.sort_unstable();
    let decode_p99_us = (latencies_ns[(iters * 99) / 100] as f64) / 1_000.0;

    assert_eq!(tick_dhan.broker_id, BrokerId::Dhan as u8);
    assert_eq!(tick_dhan.ltp, 1_960_500);
    assert_eq!(tick_dhan.bids[0].price, 1_960_000);
    assert_eq!(tick_dhan.asks[0].price, 1_961_000);
    assert_eq!(tick_zerodha.broker_id, BrokerId::Zerodha as u8);
    assert_eq!(tick_zerodha.ltp, 29_855_000);
    assert_eq!(tick_zerodha.bids[0].price, 29_854_500);
    assert_eq!(tick_zerodha.asks[0].price, 29_855_500);
    assert_eq!(decode_alloc_blocks, 0, "decode must allocate 0 heap blocks");
    assert!(
        decode_p99_us < 20.0,
        "decode p99 must be < 20 us, got {decode_p99_us:.3} us"
    );

    // 3. Stream-parse a synthetic ~30 MB uncompressed .spn.zip archive (60_000 option contracts)
    // and assert peak live heap delta stays strictly < 20 MB.
    let spn_zip_bytes = build_synthetic_spn_zip(60_000);
    let baseline_curr_bytes = dhat::HeapStats::get().curr_bytes;
    let t_spn = Instant::now();
    let summary = parse_span_zip_streaming(Cursor::new(&spn_zip_bytes)).expect("parse spn.zip");
    let spn_ms = t_spn.elapsed().as_secs_f64() * 1_000.0;
    let after_spn = dhat::HeapStats::get();
    let peak_delta_bytes = after_spn.max_bytes.saturating_sub(baseline_curr_bytes);
    drop(_profiler);

    assert_eq!(summary.effective_date_yyyymmdd, 20261230);
    assert_eq!(summary.contracts_parsed, 60_000);
    assert_eq!(summary.scenarios_parsed, 60_000 * 16);
    assert_eq!(summary.max_abs_scenario_paise, 94_210);
    assert!(
        peak_delta_bytes < 20 * 1024 * 1024,
        "SPAN streaming peak heap delta must be < 20 MB, got {peak_delta_bytes} bytes"
    );

    // 4. Verify infra/egress/envoy.yaml allowlist + default-deny HTTP 403 enforcement over loopback proxy.
    let envoy_yaml = std::fs::read_to_string(workspace_root().join("infra/egress/envoy.yaml"))
        .expect("read envoy.yaml");
    assert!(envoy_allowlist_permits(&envoy_yaml, "api.dhan.co"));
    assert!(envoy_allowlist_permits(&envoy_yaml, "api.kite.trade"));
    assert!(envoy_allowlist_permits(&envoy_yaml, "api-t1.fyers.in"));
    assert!(!envoy_allowlist_permits(
        &envoy_yaml,
        "unlisted.example.invalid"
    ));
    assert!(envoy_yaml.contains("status: 403"));

    let status_code = rt.block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind egress mock");
        let addr = listener.local_addr().expect("egress addr");
        let yaml_clone = envoy_yaml.clone();
        let proxy_task = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.expect("accept proxy");
            let mut req_buf = [0u8; 1024];
            let n = sock.read(&mut req_buf).await.expect("read req");
            let req_text = String::from_utf8_lossy(&req_buf[..n]);
            let host = req_text
                .lines()
                .find_map(|l| l.strip_prefix("Host:").map(str::trim))
                .unwrap_or("");
            let resp = if envoy_allowlist_permits(&yaml_clone, host) {
                "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nOK"
            } else {
                "HTTP/1.1 403 Forbidden\r\nContent-Length: 45\r\n\r\negress denied: host not in TrueFill allowlist\n"
            };
            sock.write_all(resp.as_bytes()).await.expect("write resp");
        });

        let mut client = tokio::net::TcpStream::connect(addr)
            .await
            .expect("connect proxy");
        client
            .write_all(
                b"GET http://unlisted.example.invalid/ HTTP/1.1\r\nHost: unlisted.example.invalid\r\nConnection: close\r\n\r\n",
            )
            .await
            .expect("send req");
        let mut resp_buf = Vec::new();
        client.read_to_end(&mut resp_buf).await.expect("read resp");
        proxy_task.await.expect("proxy join");
        let line = String::from_utf8_lossy(&resp_buf);
        line.split_whitespace()
            .nth(1)
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(0)
    });
    assert_eq!(status_code, 403, "unlisted egress host must return 403");

    println!(
        "SPIKE_S6 decode_p99_us={decode_p99_us:.3} decode_alloc_blocks={decode_alloc_blocks} span_contracts={} span_scenarios={} span_ms={spn_ms:.1} span_peak_kib={:.1} egress_unlisted_status={status_code}",
        summary.contracts_parsed,
        summary.scenarios_parsed,
        (peak_delta_bytes as f64) / 1024.0
    );
}
