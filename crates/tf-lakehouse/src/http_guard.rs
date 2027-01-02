//! Seam `S8` external HTTP / ZIP extraction hardening (`tf-p1-f7-t1`):
//! - Dial-time SSRF DNS pinning reusing [`app_pools::validate_external_url_with_proxy`] and
//!   [`app_pools::HttpClientPool::external_client`] (rejecting RFC 1918, loopback, link-local,
//!   multicast, and CGNAT IPs)
//! - Safe ZIP archive extraction using `zip 9.10.1` + `path.ancestors()` canonical containment
//!   (rejecting `..`, absolute paths, and symlinks — `zip-slip` immunity) + [`app_storage::LocalFsBlobStore`]
//! - RAII [`CircuitProbeGuard`] half-open release reusing [`app_resilience::CircuitBreaker::allow_guard`]
//! - Explicit HTTP `408` / `429` (`Retry-After`) retryable classification.

use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::net::IpAddr;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use app_core::{AppError, AppResult};
use app_pools::{HttpClientPool, validate_external_url_with_proxy};
use app_resilience::{CircuitBreaker, CircuitProbeGuard};
use app_storage::{BlobStore, LocalFsBlobStore};
use zip::ZipArchive;

/// Default maximum extracted ZIP entry size (`64 MiB`) preventing decompression bombs.
pub const MAX_EXTRACTED_ENTRY_BYTES: usize = 64 * 1024 * 1024;
/// Default maximum extracted archive file count (`2_048`).
pub const MAX_EXTRACTED_ENTRIES: usize = 2_048;

/// Check whether `ip` belongs to a forbidden internal/reserved range (loopback, RFC 1918,
/// link-local/metadata, multicast, unspecified, broadcast, CGNAT `100.64.0.0/10`, IPv6 ULA).
#[must_use]
pub fn is_blocked_ssrf_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_unspecified()
                || v4.is_multicast()
                || (v4.octets()[0] == 100 && (v4.octets()[1] & 0b1100_0000) == 64)
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_blocked_ssrf_ip(IpAddr::V4(mapped));
            }
            let seg0 = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg0 & 0xfe00) == 0xfc00
                || (seg0 & 0xffc0) == 0xfe80
        }
    }
}

/// Validate a relative archive member path against `zip-slip` (`..`, absolute paths, root prefixes,
/// null bytes, Windows backslashes, or symlink ancestor escapes beneath `dest_root`).
pub fn validate_archive_member_path(dest_root: &Path, entry_name: &str) -> AppResult<PathBuf> {
    if entry_name.trim().is_empty()
        || entry_name.contains('\0')
        || entry_name.contains('\\')
        || entry_name.starts_with('/')
    {
        return Err(AppError::Validation(format!(
            "zip-slip rejected invalid archive entry path: {entry_name}"
        )));
    }
    let rel = Path::new(entry_name);
    let mut clean = PathBuf::new();
    for comp in rel.components() {
        match comp {
            Component::Normal(seg) => clean.push(seg),
            _ => {
                return Err(AppError::Validation(format!(
                    "zip-slip rejected path traversal segment in: {entry_name}"
                )));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(AppError::Validation("empty archive member path".into()));
    }
    let target = dest_root.join(&clean);
    let root_canon = fs::canonicalize(dest_root).unwrap_or_else(|_| dest_root.to_path_buf());
    for anc in target.ancestors() {
        if anc.exists() {
            if let Ok(meta) = fs::symlink_metadata(anc)
                && meta.file_type().is_symlink()
            {
                return Err(AppError::Validation(format!(
                    "zip-slip rejected symlink ancestor: {}",
                    anc.display()
                )));
            }
            let canon = fs::canonicalize(anc).map_err(|e| {
                AppError::Internal(format!("archive ancestor canonicalize failed: {e}"))
            })?;
            if !canon.starts_with(&root_canon) {
                return Err(AppError::Validation(format!(
                    "zip-slip target escapes extraction root: {entry_name}"
                )));
            }
            break;
        }
        if anc == dest_root {
            break;
        }
    }
    Ok(clean)
}

/// Safely extract a ZIP archive buffer into `dest_root` backed by [`LocalFsBlobStore`], enforcing
/// `path.ancestors()` containment, symlink rejection, and decompression bomb ceilings.
pub async fn extract_zip_safe(
    zip_bytes: &[u8],
    dest_root: &Path,
    max_entry_bytes: usize,
) -> AppResult<Vec<String>> {
    fs::create_dir_all(dest_root)
        .map_err(|e| AppError::Internal(format!("create zip extraction root failed: {e}")))?;
    let store = LocalFsBlobStore::new(dest_root).with_max_blob_bytes(max_entry_bytes);
    let mut archive = ZipArchive::new(Cursor::new(zip_bytes))
        .map_err(|e| AppError::Validation(format!("invalid zip archive: {e}")))?;
    if archive.len() > MAX_EXTRACTED_ENTRIES {
        return Err(AppError::Validation(format!(
            "zip archive exceeds max entry count ({MAX_EXTRACTED_ENTRIES})"
        )));
    }

    let mut extracted = Vec::new();
    for idx in 0..archive.len() {
        let mut entry = archive
            .by_index(idx)
            .map_err(|e| AppError::Validation(format!("zip entry {idx} read failed: {e}")))?;
        if entry.is_dir() {
            continue;
        }
        let entry_name = entry
            .name()
            .map_err(|e| AppError::Validation(format!("zip entry name decode failed: {e}")))?
            .into_owned();
        if entry.is_symlink() {
            return Err(AppError::Validation(format!(
                "zip-slip rejected symlink entry: {entry_name}"
            )));
        }
        let clean_rel = validate_archive_member_path(dest_root, &entry_name)?;
        let mut buf = Vec::new();
        let mut limited = (&mut entry).take((max_entry_bytes as u64).saturating_add(1));
        limited
            .read_to_end(&mut buf)
            .map_err(|e| AppError::Validation(format!("zip entry decompress failed: {e}")))?;
        if buf.len() > max_entry_bytes {
            return Err(AppError::Validation(format!(
                "zip entry exceeds {max_entry_bytes} byte limit"
            )));
        }
        let rel_key = clean_rel.to_string_lossy().replace('\\', "/");
        store.put(&rel_key, buf).await?;
        extracted.push(rel_key);
    }
    Ok(extracted)
}

/// Outcome of classifying an external HTTP feed response under seam `S8`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExternalHttpOutcome {
    /// Successful 2xx payload.
    Ok,
    /// Retryable timeout (`408`) or rate limit (`429`) honoring `Retry-After` seconds.
    RetryAfter {
        /// HTTP status code (`408` or `429`).
        status: u16,
        /// Retry delay seconds honored from `Retry-After` header (or default backoff).
        retry_after_secs: u64,
    },
    /// Upstream forbidden (`403`) — route to Silver fallback + Alerting `P1` (zero CAPTCHA bypass).
    ForbiddenFallback,
    /// Not yet published (`404`) — schedule job engine retry.
    NotYetPublished,
    /// Non-retryable upstream failure.
    UpstreamError(u16),
}

/// Classify HTTP status & optional `Retry-After` header per seam `S8`.
#[must_use]
pub fn classify_external_http_status(
    status: u16,
    retry_after_header: Option<&str>,
) -> ExternalHttpOutcome {
    match status {
        200..=299 => ExternalHttpOutcome::Ok,
        408 | 429 => {
            let secs = retry_after_header
                .and_then(|raw| raw.trim().parse::<u64>().ok())
                .unwrap_or(5)
                .clamp(1, 300);
            ExternalHttpOutcome::RetryAfter {
                status,
                retry_after_secs: secs,
            }
        }
        403 => ExternalHttpOutcome::ForbiddenFallback,
        404 => ExternalHttpOutcome::NotYetPublished,
        other => ExternalHttpOutcome::UpstreamError(other),
    }
}

/// SSRF-hardened external feed downloader combining [`HttpClientPool`],
/// [`validate_external_url_with_proxy`], and [`CircuitBreaker::allow_guard`] (`CircuitProbeGuard`).
#[derive(Clone)]
pub struct GuardedExternalFetcher {
    http: HttpClientPool,
    breaker: CircuitBreaker,
    require_https: bool,
    allowlisted_hosts: Vec<String>,
}

impl GuardedExternalFetcher {
    /// Build a guarded fetcher bound to `http` pool and `breaker`.
    #[must_use]
    pub fn new(
        http: HttpClientPool,
        breaker: CircuitBreaker,
        require_https: bool,
        allowlisted_hosts: Vec<String>,
    ) -> Self {
        Self {
            http,
            breaker,
            require_https,
            allowlisted_hosts,
        }
    }

    /// Acquire a Half-Open-safe [`CircuitProbeGuard`] directly from the underlying breaker.
    pub async fn acquire_probe_guard(&self) -> AppResult<CircuitProbeGuard> {
        self.breaker.allow_guard().await
    }

    /// Validate `raw_url` against Envoy host allowlist AND dial-time SSRF rules.
    pub async fn validate_url(&self, raw_url: &str) -> AppResult<reqwest::Url> {
        let parsed =
            validate_external_url_with_proxy(raw_url, self.require_https, self.http.is_proxied())
                .await?;
        if !self.allowlisted_hosts.is_empty() {
            let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
            let allowed = self
                .allowlisted_hosts
                .iter()
                .any(|h| h.eq_ignore_ascii_case(&host));
            if !allowed {
                return Err(AppError::Forbidden(format!(
                    "outbound host '{host}' is not in Envoy allowlist"
                )));
            }
        }
        Ok(parsed)
    }

    /// Fetch bytes from `raw_url` under [`CircuitProbeGuard`], tripping breaker on `408`/`429`/`5xx`
    /// and honoring `Retry-After`.
    pub async fn fetch_bytes(&self, raw_url: &str) -> AppResult<(ExternalHttpOutcome, Vec<u8>)> {
        let url = self.validate_url(raw_url).await?;
        let mut probe_guard = self.breaker.allow_guard().await?;
        let resp = match self.http.external_client().get(url).send().await {
            Ok(r) => r,
            Err(err) => {
                self.breaker.record_failure().await;
                probe_guard.disarm();
                return Err(AppError::Unavailable(format!(
                    "external fetch failed: {err}"
                )));
            }
        };
        let status = resp.status().as_u16();
        let retry_after = resp
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let outcome = classify_external_http_status(status, retry_after.as_deref());
        match outcome {
            ExternalHttpOutcome::Ok => {
                let bytes = resp
                    .bytes()
                    .await
                    .map_err(|e| AppError::Unavailable(format!("body read failed: {e}")))?
                    .to_vec();
                self.breaker.record_success().await;
                probe_guard.disarm();
                Ok((outcome, bytes))
            }
            ExternalHttpOutcome::RetryAfter { .. } | ExternalHttpOutcome::UpstreamError(_) => {
                self.breaker.record_failure().await;
                probe_guard.disarm();
                Ok((outcome, Vec::new()))
            }
            ExternalHttpOutcome::ForbiddenFallback | ExternalHttpOutcome::NotYetPublished => {
                self.breaker.record_success().await;
                probe_guard.disarm();
                Ok((outcome, Vec::new()))
            }
        }
    }
}

/// Ensure a local archive file opened by path has zero symlink components.
pub fn open_non_symlink_file(path: &Path) -> AppResult<File> {
    let meta = fs::symlink_metadata(path)
        .map_err(|e| AppError::NotFound(format!("stat failed for {}: {e}", path.display())))?;
    if meta.file_type().is_symlink() {
        return Err(AppError::Validation("symlink file rejected".into()));
    }
    File::open(path).map_err(|e| AppError::Internal(format!("open failed: {e}")))
}

/// Default circuit cooldown used by external updater fetchers.
pub const DEFAULT_EXTERNAL_BREAKER_COOLDOWN: Duration = Duration::from_secs(30);

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use app_config::AppConfig;
    use std::io::Write;
    use uuid::Uuid;
    use zip::write::SimpleFileOptions;

    fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut cursor);
            let opts = SimpleFileOptions::default();
            for (name, data) in entries {
                zw.start_file(*name, opts).expect("start zip entry");
                zw.write_all(data).expect("write zip entry");
            }
            zw.finish().expect("finish zip");
        }
        cursor.into_inner()
    }

    #[tokio::test]
    pub async fn ssrf_zip_slip_and_probe_drop() {
        // 1. SSRF IP blocks: loopback, RFC 1918, AWS metadata link-local, CGNAT 100.64/10, multicast.
        for blocked in [
            "127.0.0.1",
            "10.0.0.5",
            "172.16.1.1",
            "192.168.1.10",
            "169.254.169.254",
            "100.64.0.1",
            "224.0.0.1",
            "::1",
            "fe80::1",
        ] {
            let ip: IpAddr = blocked.parse().expect("ip");
            assert!(is_blocked_ssrf_ip(ip), "must block {blocked}");
        }
        let public_ip: IpAddr = "1.1.1.1".parse().expect("ip");
        assert!(!is_blocked_ssrf_ip(public_ip));

        let cfg = AppConfig::for_tests();
        let http = HttpClientPool::build(&cfg).expect("http pool");
        let breaker = CircuitBreaker::new(1, Duration::from_millis(25));
        let fetcher = GuardedExternalFetcher::new(
            http,
            breaker.clone(),
            true,
            vec!["archives.nseindia.com".to_string()],
        );
        assert!(
            fetcher
                .validate_url("http://169.254.169.254/latest/meta-data")
                .await
                .is_err()
        );
        assert!(
            fetcher
                .validate_url("https://127.0.0.1/secret")
                .await
                .is_err()
        );
        assert!(
            fetcher
                .validate_url("https://evil.example.com/file.zip")
                .await
                .is_err()
        );

        // 2. Zip-slip protection via zip 9.10.1 + LocalFsBlobStore + path.ancestors().
        let root = std::env::temp_dir().join(format!("tf-zipslip-{}", Uuid::now_v7()));
        fs::create_dir_all(&root).expect("mkdir");
        let evil_zip = build_zip(&[("../../etc/evil.txt", b"pwned")]);
        let err = extract_zip_safe(&evil_zip, &root, 1024)
            .await
            .expect_err("must reject zip-slip traversal");
        assert!(err.to_string().contains("zip-slip"));

        let good_zip = build_zip(&[("bhavcopy/nse_20261230.csv", b"SYM,CLOSE\nNIFTY,24500\n")]);
        let extracted = extract_zip_safe(&good_zip, &root, 1024)
            .await
            .expect("safe zip extracts");
        assert_eq!(extracted, vec!["bhavcopy/nse_20261230.csv".to_string()]);
        assert!(root.join("bhavcopy/nse_20261230.csv").exists());

        // 3. RAII CircuitProbeGuard releases half-open slot automatically on early Drop!
        breaker.record_failure().await;
        tokio::time::sleep(Duration::from_millis(30)).await;
        {
            let _guard = fetcher
                .acquire_probe_guard()
                .await
                .expect("first half-open probe");
            assert!(
                fetcher.acquire_probe_guard().await.is_err(),
                "second concurrent probe blocked while guard held"
            );
        }
        // Dropping guard immediately freed the Half-Open probe slot without waiting another cooldown.
        assert!(fetcher.acquire_probe_guard().await.is_ok());

        // 4. HTTP 408 / 429 classification honors Retry-After.
        assert_eq!(
            classify_external_http_status(429, Some("17")),
            ExternalHttpOutcome::RetryAfter {
                status: 429,
                retry_after_secs: 17
            }
        );
        assert_eq!(
            classify_external_http_status(408, None),
            ExternalHttpOutcome::RetryAfter {
                status: 408,
                retry_after_secs: 5
            }
        );

        let _ = fs::remove_dir_all(&root);
    }
}
