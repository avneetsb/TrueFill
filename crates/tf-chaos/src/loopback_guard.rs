//! Loopback-Only DNS-Resolved Endpoint Guard (`tf-p2-f8-t2`, `FR-C20-01`).
//!
//! Guarantees that `tf-chaos` mock clients and drills can NEVER open a TCP socket to any
//! external broker, public IP, or `https://`/`wss://` production endpoint:
//! 1. Rejects `https://`, `wss://`, and any non-`http://`/`ws://` scheme immediately.
//! 2. Resolves the host:port via OS DNS (`ToSocketAddrs`) and rejects if ANY resolved
//!    `IpAddr` fails `ip.is_loopback()` (exit code `4` on `tf-chaos-runner`).

use std::net::{SocketAddr, ToSocketAddrs};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Typed error returned whenever a chaos endpoint violates loopback-only isolation (`CI exit 4`).
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum LoopbackViolationError {
    /// Forbidden scheme (`https://` / `wss://` or missing `http://`/`ws://`).
    #[error(
        "loopback violation: forbidden scheme in endpoint '{endpoint}' (only http:// or ws:// allowed)"
    )]
    ForbiddenScheme {
        /// Rejected endpoint string.
        endpoint: String,
    },
    /// Malformed host/port authority.
    #[error("loopback violation: malformed authority in endpoint '{endpoint}'")]
    MalformedAuthority {
        /// Rejected endpoint string.
        endpoint: String,
    },
    /// DNS resolution failed or returned zero addresses.
    #[error("loopback violation: failed to resolve host '{host}': {detail}")]
    ResolutionFailed {
        /// Unresolvable host.
        host: String,
        /// OS error detail.
        detail: String,
    },
    /// At least one DNS-resolved IP address was NOT loopback (`!ip.is_loopback()`).
    #[error("loopback violation: endpoint '{endpoint}' resolved to non-loopback address {addr}")]
    NonLoopbackAddress {
        /// Rejected endpoint string.
        endpoint: String,
        /// Offending non-loopback socket address.
        addr: SocketAddr,
    },
}

/// Verified loopback-only endpoint guaranteed to resolve strictly to `127.0.0.0/8` or `::1`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoopbackOnlyEndpoint {
    raw: String,
    resolved: SocketAddr,
}

impl LoopbackOnlyEndpoint {
    /// Parse `raw` (`http://...` or `ws://...`), resolve via OS DNS, and verify EVERY resolved
    /// IP satisfies `ip.is_loopback()` BEFORE any socket connection can occur.
    pub fn parse_and_resolve(raw: &str) -> Result<Self, LoopbackViolationError> {
        let trimmed = raw.trim();
        let rest = if let Some(r) = trimmed.strip_prefix("http://") {
            r
        } else if let Some(r) = trimmed.strip_prefix("ws://") {
            r
        } else {
            return Err(LoopbackViolationError::ForbiddenScheme {
                endpoint: trimmed.to_string(),
            });
        };

        let authority = rest.split('/').next().unwrap_or("");
        if authority.is_empty() || authority.contains('@') {
            return Err(LoopbackViolationError::MalformedAuthority {
                endpoint: trimmed.to_string(),
            });
        }

        let host_port = if authority.contains(':')
            && !(authority.starts_with('[') && authority.ends_with(']'))
        {
            authority.to_string()
        } else {
            format!("{authority}:80")
        };

        let addrs: Vec<SocketAddr> = host_port
            .to_socket_addrs()
            .map_err(|e| LoopbackViolationError::ResolutionFailed {
                host: host_port.clone(),
                detail: e.to_string(),
            })?
            .collect();

        if addrs.is_empty() {
            return Err(LoopbackViolationError::ResolutionFailed {
                host: host_port,
                detail: "no addresses returned".to_string(),
            });
        }

        for addr in &addrs {
            if !addr.ip().is_loopback() {
                return Err(LoopbackViolationError::NonLoopbackAddress {
                    endpoint: trimmed.to_string(),
                    addr: *addr,
                });
            }
        }

        Ok(Self {
            raw: trimmed.to_string(),
            resolved: addrs[0],
        })
    }

    /// Borrow the verified loopback endpoint URL string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.raw
    }

    /// Return the verified loopback socket address.
    #[must_use]
    pub const fn socket_addr(&self) -> SocketAddr {
        self.resolved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_guard_accepts_127_0_0_1_and_rejects_public_ips_and_https_broker_urls() {
        let ok_http = LoopbackOnlyEndpoint::parse_and_resolve("http://127.0.0.1:19101/orders")
            .expect("127.0.0.1 http ok");
        assert!(ok_http.socket_addr().ip().is_loopback());

        let ok_ws = LoopbackOnlyEndpoint::parse_and_resolve("ws://127.0.0.1:19102/ws")
            .expect("127.0.0.1 ws ok");
        assert!(ok_ws.socket_addr().ip().is_loopback());

        // Reject external https:// production broker URL immediately!
        assert!(matches!(
            LoopbackOnlyEndpoint::parse_and_resolve("https://api.kite.trade/orders"),
            Err(LoopbackViolationError::ForbiddenScheme { .. })
        ));
        assert!(matches!(
            LoopbackOnlyEndpoint::parse_and_resolve("wss://api-feed.dhan.co"),
            Err(LoopbackViolationError::ForbiddenScheme { .. })
        ));

        // Reject external public IP 8.8.8.8 before opening any TCP socket!
        assert!(matches!(
            LoopbackOnlyEndpoint::parse_and_resolve("http://8.8.8.8:80/orders"),
            Err(LoopbackViolationError::NonLoopbackAddress { .. })
        ));
    }
}
