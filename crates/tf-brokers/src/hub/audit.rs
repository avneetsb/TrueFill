//! Scrubbed append-only `broker_auth_audit_events` repository (`tf-p5-f3-t03`).

use std::sync::{
    Arc, RwLock,
    atomic::{AtomicU64, Ordering},
};

use app_notify::scrubber::SecretScrubber;
use chrono::Utc;
use uuid::Uuid;

use crate::hub::types::BrokerAuditEventDto;

/// Thread-safe append-only in-memory mirror / repository for `broker_auth_audit_events`.
#[derive(Clone, Default)]
pub struct BrokerAuditLog {
    seq: Arc<AtomicU64>,
    events: Arc<RwLock<Vec<BrokerAuditEventDto>>>,
}

impl BrokerAuditLog {
    /// Record a new redacted broker auth audit event (never stores unredacted credentials).
    pub fn record(
        &self,
        broker_account_id: Option<Uuid>,
        action: impl Into<String>,
        actor_session_id: Option<Uuid>,
        result_code: impl Into<String>,
        detail: impl AsRef<str>,
    ) -> BrokerAuditEventDto {
        let id = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        let scrubbed = SecretScrubber::scrub(detail.as_ref()).to_string();
        let ev = BrokerAuditEventDto {
            event_id: id,
            broker_account_id,
            action: action.into(),
            actor_session_id,
            result_code: result_code.into(),
            detail_redacted: scrubbed,
            created_at: Utc::now(),
        };
        if let Ok(mut guard) = self.events.write() {
            guard.push(ev.clone());
            if guard.len() > 2_000 {
                let overflow = guard.len() - 2_000;
                guard.drain(0..overflow);
            }
        }
        ev
    }

    /// Return most recent `limit` redacted audit events (newest first).
    #[must_use]
    pub fn list_recent(&self, limit: usize) -> Vec<BrokerAuditEventDto> {
        let Ok(guard) = self.events.read() else {
            return Vec::new();
        };
        guard
            .iter()
            .rev()
            .take(limit.clamp(1, 500))
            .cloned()
            .collect()
    }
}
