//! JetStream ledger consumer (`tf-p3-f6-t3`, Conservation Law 7).
//!
//! - Coalesces skipped signal bursts via [`SkipBurstCoalescer`] while preserving `100%` of `taken = true`.
//! - Persists idempotently (`ON CONFLICT DO NOTHING` / unique `(decision_id, seq_no)`).
//! - Quarantines invalid `EQ_DELIVERY` `ISIN` rows to `tf.ledger.dlq` and emits a `P1` alert.
//! - Emits [`LiveTaxFillEvent`] strictly on `tf.ledger.tax.live_fills` ONLY when
//!   `mode == LIVE && !is_virtual_netting && (1..=5).contains(&broker_id)`.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use app_cache::CacheStore;
use app_core::{AppError, AppResult};
use app_events::EventPublisher;
use tf_ledger::ingestion::ring_emitter::{
    LedgerPersistEvent, LiveTaxFillEvent, SUBJECT_LEDGER_DLQ, SUBJECT_LIVE_TAX_FILLS,
    extract_live_tax_fill, is_valid_indian_isin,
};
use tf_ledger::ingestion::skip_coalescer::{CoalesceAction, SkipBurstCoalescer};
use uuid::Uuid;

/// Alert subject for P1 quarantine alerts (invalid ISIN or spill high-water).
pub const SUBJECT_ALERTS_P1: &str = "tf.alerts.emit.p1";

/// Outcome returned by [`LedgerConsumer::process_event`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LedgerConsumeOutcome {
    /// Persisted decision/action (or coalesced skip); optional tax fill emitted on `tf.ledger.tax.live_fills`.
    Persisted {
        /// True if a new row was inserted (false when idempotently deduplicated).
        inserted: bool,
        /// Optional tax fill emitted strictly for `LIVE && !is_virtual_netting && broker_id in 1..=5`.
        emitted_tax_fill: Option<LiveTaxFillEvent>,
    },
    /// Duplicate skip coalesced in place into existing `60 s` bucket.
    CoalescedSkipIncremented {
        /// Coalesce bucket key.
        coalesce_key: String,
        /// Updated cumulative skip count.
        new_skip_count: u32,
    },
    /// Skipped signal dropped due to daily `50_000/day` cap.
    DroppedDailySkipCap,
    /// Invalid `EQ_DELIVERY` ISIN quarantined to `tf.ledger.dlq` + `P1` alert emitted.
    QuarantinedInvalidIsin {
        /// Offending ISIN value (or `"<missing>"`).
        isin: String,
    },
}

/// idempotent ledger consumer enforcing Conservation Law 7 tax purity.
pub struct LedgerConsumer {
    coalescer: Mutex<SkipBurstCoalescer>,
    seen_keys: Mutex<BTreeSet<(Uuid, u32)>>,
    cache: Arc<dyn CacheStore>,
    publisher: Arc<dyn EventPublisher>,
    db: Option<tf_ledger::pg_store::LedgerPgRepository>,
}

impl LedgerConsumer {
    /// Build a consumer backed by scaffold [`CacheStore`] and [`EventPublisher`].
    #[must_use]
    pub fn new(cache: Arc<dyn CacheStore>, publisher: Arc<dyn EventPublisher>) -> Self {
        Self {
            coalescer: Mutex::new(SkipBurstCoalescer::default()),
            seen_keys: Mutex::new(BTreeSet::new()),
            cache,
            publisher,
            db: None,
        }
    }

    /// Attach a durable PostgreSQL repository (`decision_ledger` + `trade_actions`).
    #[must_use]
    pub fn with_db(mut self, db: tf_ledger::pg_store::LedgerPgRepository) -> Self {
        self.db = Some(db);
        self
    }

    /// Process a single [`LedgerPersistEvent`] idempotently.
    pub async fn process_event(&self, ev: LedgerPersistEvent) -> AppResult<LedgerConsumeOutcome> {
        // 1. Validate EQ_DELIVERY ISIN before persistence; quarantine invalid rows to DLQ + P1.
        if let Some(fill) = &ev.fill
            && fill.segment == "EQ_DELIVERY"
        {
            let valid = fill.isin.as_deref().is_some_and(is_valid_indian_isin);
            if !valid {
                let bad_isin = fill.isin.clone().unwrap_or_else(|| "<missing>".to_string());
                let dlq_payload = serde_json::to_vec(&ev)
                    .map_err(|e| AppError::Internal(format!("encode dlq payload: {e}")))?;
                let _ = self
                    .publisher
                    .publish_raw(SUBJECT_LEDGER_DLQ, dlq_payload)
                    .await;
                let alert = serde_json::json!({
                    "code": "LEDGER_INVALID_EQ_DELIVERY_ISIN",
                    "decision_id": ev.decision_id,
                    "isin": bad_isin,
                    "severity": "P1",
                });
                let _ = self
                    .publisher
                    .publish_raw(
                        SUBJECT_ALERTS_P1,
                        serde_json::to_vec(&alert).unwrap_or_default(),
                    )
                    .await;
                return Ok(LedgerConsumeOutcome::QuarantinedInvalidIsin { isin: bad_isin });
            }
        }

        // 2. Apply 60s skip burst coalescer (taken=true ALWAYS passes through untouched).
        let action = {
            let mut guard = self
                .coalescer
                .lock()
                .map_err(|_| AppError::Internal("coalescer lock poisoned".to_string()))?;
            guard.ingest(ev)
        };

        let persist_ev = match action {
            CoalesceAction::PassThroughTaken(e) | CoalesceAction::InsertCoalescedSkip(e) => e,
            CoalesceAction::IncrementExistingSkip {
                coalesce_key,
                new_skip_count,
                ..
            } => {
                let _ = self
                    .cache
                    .set_raw(&coalesce_key, &new_skip_count.to_string(), 60)
                    .await;
                return Ok(LedgerConsumeOutcome::CoalescedSkipIncremented {
                    coalesce_key,
                    new_skip_count,
                });
            }
            CoalesceAction::DroppedDailyCap { .. } => {
                return Ok(LedgerConsumeOutcome::DroppedDailySkipCap);
            }
        };

        // 3. Idempotent persistence guard (`ON CONFLICT DO NOTHING` on `(decision_id, seq_no)`).
        let seq_no = persist_ev.fill.as_ref().map_or(0, |f| f.seq_no);
        let inserted = if let Some(db) = &self.db {
            db.insert_decision_and_action(&persist_ev).await?
        } else {
            let mut seen = self
                .seen_keys
                .lock()
                .map_err(|_| AppError::Internal("seen_keys lock poisoned".to_string()))?;
            if seen.len() > 50_000 {
                seen.clear();
            }
            seen.insert((persist_ev.decision_id, seq_no))
        };

        // 4. Conservation Law 7: emit strictly LIVE && !is_virtual_netting && broker_id in 1..=3.
        let mut emitted_tax_fill = None;
        if inserted && let Some(tax_ev) = extract_live_tax_fill(&persist_ev) {
            let payload = serde_json::to_vec(&tax_ev)
                .map_err(|e| AppError::Internal(format!("encode tax fill: {e}")))?;
            self.publisher
                .publish_raw(SUBJECT_LIVE_TAX_FILLS, payload)
                .await?;
            emitted_tax_fill = Some(tax_ev);
        }
        if inserted && persist_ev.taken {
            let ev_payload = serde_json::to_vec(&serde_json::json!({
                "decision_id": persist_ev.decision_id,
                "strategy_id": persist_ev.strategy_id,
            }))
            .unwrap_or_default();
            let _ = self
                .publisher
                .publish_raw("tf.journal.rollups.updated", ev_payload)
                .await;
        }

        Ok(LedgerConsumeOutcome::Persisted {
            inserted,
            emitted_tax_fill,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_cache::InMemoryCache;
    use app_events::RecordingPublisher;
    use tf_ledger::ingestion::ring_emitter::{LedgerFillRecord, LedgerMode};

    #[tokio::test]
    async fn ledger_consumer_quarantines_bad_isin_dedups_and_isolates_live_tax_fills() {
        let cache = Arc::new(InMemoryCache::default());
        let pub_rec = Arc::new(RecordingPublisher::default());
        let consumer = LedgerConsumer::new(cache, Arc::clone(&pub_rec) as Arc<dyn EventPublisher>);

        // 1. Bad EQ_DELIVERY ISIN -> quarantined to tf.ledger.dlq + P1 alert, zero tax fill
        let bad_isin = LedgerPersistEvent::new_v7(
            1_767_100_000_000_000_000,
            LedgerMode::Live,
            true,
            "NONE",
            "strat-eq",
            10,
            "RELIANCE",
            Some(LedgerFillRecord {
                seq_no: 1,
                action_kind: "ENTRY_FILL".to_string(),
                broker_id: 2,
                is_virtual_netting: false,
                segment: "EQ_DELIVERY".to_string(),
                isin: Some("INVALID123".to_string()),
                side: 1,
                qty: 5,
                fill_price_1e4: 13_000_000,
                statutory_fee_paise: 1_200,
                exchange_trade_id: Some("E1".to_string()),
                broker_order_id: Some("B1".to_string()),
            }),
        );
        let out_bad = consumer.process_event(bad_isin).await.expect("process");
        assert!(matches!(
            out_bad,
            LedgerConsumeOutcome::QuarantinedInvalidIsin { .. }
        ));

        // 2. Valid LIVE non-virtual broker fill -> persisted + emitted on tf.ledger.tax.live_fills
        let live_ev = LedgerPersistEvent::new_v7(
            1_767_100_000_000_000_000,
            LedgerMode::Live,
            true,
            "NONE",
            "strat-eq",
            10,
            "RELIANCE",
            Some(LedgerFillRecord {
                seq_no: 1,
                action_kind: "ENTRY_FILL".to_string(),
                broker_id: 2,
                is_virtual_netting: false,
                segment: "EQ_DELIVERY".to_string(),
                isin: Some("INE002A01018".to_string()),
                side: 1,
                qty: 5,
                fill_price_1e4: 13_000_000,
                statutory_fee_paise: 1_200,
                exchange_trade_id: Some("E2".to_string()),
                broker_order_id: Some("B2".to_string()),
            }),
        );
        let out_live = consumer
            .process_event(live_ev.clone())
            .await
            .expect("process live");
        assert!(matches!(
            out_live,
            LedgerConsumeOutcome::Persisted {
                inserted: true,
                emitted_tax_fill: Some(_),
            }
        ));

        // 3. Replaying identical event is idempotent (inserted=false, zero duplicate tax event)
        let out_dup = consumer.process_event(live_ev).await.expect("process dup");
        assert!(matches!(
            out_dup,
            LedgerConsumeOutcome::Persisted {
                inserted: false,
                emitted_tax_fill: None,
            }
        ));

        // 4. Virtual netting or PAPER fill NEVER emits tax event
        let vnet = LedgerPersistEvent::new_v7(
            1_767_100_000_000_000_000,
            LedgerMode::Live,
            true,
            "NONE",
            "strat-fno",
            20,
            "NIFTYFUT",
            Some(LedgerFillRecord {
                seq_no: 1,
                action_kind: "ENTRY_FILL".to_string(),
                broker_id: 1,
                is_virtual_netting: true,
                segment: "FUT".to_string(),
                isin: None,
                side: 1,
                qty: 50,
                fill_price_1e4: 245_000_000,
                statutory_fee_paise: 0,
                exchange_trade_id: None,
                broker_order_id: None,
            }),
        );
        let out_vnet = consumer.process_event(vnet).await.expect("process vnet");
        assert!(matches!(
            out_vnet,
            LedgerConsumeOutcome::Persisted {
                inserted: true,
                emitted_tax_fill: None,
            }
        ));

        let published = pub_rec.events.lock().await;
        let tax_msgs = published
            .iter()
            .filter(|(subj, _)| subj == SUBJECT_LIVE_TAX_FILLS)
            .count();
        let dlq_msgs = published
            .iter()
            .filter(|(subj, _)| subj == SUBJECT_LEDGER_DLQ)
            .count();
        assert_eq!(tax_msgs, 1);
        assert_eq!(dlq_msgs, 1);
    }
}
