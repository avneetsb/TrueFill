//! Non-blocking `< 1.0 µs` `outbound_persist` `SpscRing128` sink (`32_768` slots) and strict
//! `LiveTaxFillEvent` filter (`tf-p3-f6-t3`, Conservation Law 7).

use serde::{Deserialize, Serialize};
use tf_compute::{SpscConsumer128, SpscProducer128, SpscRing128};
use uuid::Uuid;

/// Exact SPSC ring capacity (`32_768` slots = `2^15`).
pub const OUTBOUND_PERSIST_RING_CAP: usize = 32_768;
/// Ring utilization threshold (`85%`) firing `P1` warning alert.
pub const RING_WARN_UTIL_PCT: usize = 85;
/// Ring utilization threshold (`98%`) activating immediate NVMe spill (`tf-p3-f6-t4`).
pub const RING_SPILL_UTIL_PCT: usize = 98;
/// NATS JetStream subject for authoritative live tax fills (`decision ledger -> Tax engine`).
pub const SUBJECT_LIVE_TAX_FILLS: &str = "tf.ledger.tax.live_fills";
/// NATS JetStream DLQ subject for quarantined invalid ledger records (e.g. bad EQ_DELIVERY ISIN).
pub const SUBJECT_LEDGER_DLQ: &str = "tf.ledger.dlq";

/// Execution mode matching `m0016` `decision_ledger.mode` check constraint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LedgerMode {
    /// Real-money live broker execution.
    Live,
    /// Paper simulation mode.
    Paper,
    /// Shadow dry-run mode.
    Shadow,
}

impl LedgerMode {
    /// Canonical uppercase SQL string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Live => "LIVE",
            Self::Paper => "PAPER",
            Self::Shadow => "SHADOW",
        }
    }
}

/// Authoritative fill payload carried inside a [`LedgerPersistEvent`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerFillRecord {
    /// Monotonic action sequence number within the decision (`>= 1`).
    pub seq_no: u32,
    /// Action kind (`ENTRY_FILL`, `FINAL_EXIT_FILL`, etc.).
    pub action_kind: String,
    /// Broker ID (`1..=5` live brokers, `255` simulator).
    pub broker_id: u8,
    /// True for internal STP netting fills (NEVER forwarded to tax!).
    pub is_virtual_netting: bool,
    /// Segment code (`EQ_DELIVERY`, `EQ_INTRADAY`, `FUT`, `OPT`, `MCX`).
    pub segment: String,
    /// Optional ISIN (mandatory `^IN[A-Z0-9]{10}$` for `EQ_DELIVERY`).
    pub isin: Option<String>,
    /// Signed direction (`+1` buy, `-1` sell).
    pub side: i8,
    /// Executed quantity.
    pub qty: u64,
    /// Realized execution price (`1e-4` INR).
    pub fill_price_1e4: i64,
    /// Exact statutory fee (`paise >= 0`).
    pub statutory_fee_paise: i64,
    /// Exchange trade ID (present on broker fills).
    pub exchange_trade_id: Option<String>,
    /// Broker order ID.
    pub broker_order_id: Option<String>,
}

/// Single event pushed non-blockingly from `tf-kernel` into `outbound_persist`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerPersistEvent {
    /// Globally unique time-ordered UUIDv7 decision identifier.
    pub decision_id: Uuid,
    /// Execution timestamp (UTC epoch nanoseconds).
    pub signal_ts_ns: i64,
    /// Execution mode (`LIVE`, `PAPER`, `SHADOW`).
    pub mode: LedgerMode,
    /// True if signal became a live/paper/shadow order; false if blocked/skipped.
    pub taken: bool,
    /// Non-empty block reason (`NONE` when `taken == true`).
    pub block_reason: String,
    /// Coalesced skip count (`>= 1`).
    pub skip_count: u32,
    /// Deterministic coalesce key for skipped bursts (`None` for taken trades).
    pub skip_coalesce_key: Option<String>,
    /// Strategy identifier.
    pub strategy_id: String,
    /// Canonical `InstrumentKey` numeric identifier.
    pub instrument_key: i64,
    /// Instrument display symbol.
    pub instrument_id: String,
    /// Optional fill record for `trade_actions` persistence & tax filtering.
    pub fill: Option<LedgerFillRecord>,
}

impl LedgerPersistEvent {
    /// Construct a new event with a fresh UUIDv7 `decision_id`.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn new_v7(
        signal_ts_ns: i64,
        mode: LedgerMode,
        taken: bool,
        block_reason: impl Into<String>,
        strategy_id: impl Into<String>,
        instrument_key: i64,
        instrument_id: impl Into<String>,
        fill: Option<LedgerFillRecord>,
    ) -> Self {
        Self {
            decision_id: Uuid::now_v7(),
            signal_ts_ns,
            mode,
            taken,
            block_reason: block_reason.into(),
            skip_count: 1,
            skip_coalesce_key: None,
            strategy_id: strategy_id.into(),
            instrument_key,
            instrument_id: instrument_id.into(),
            fill,
        }
    }
}

/// Strictly isolated tax event emitted ONLY on `tf.ledger.tax.live_fills` (Conservation Law 7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveTaxFillEvent {
    /// Parent decision UUIDv7.
    pub decision_id: Uuid,
    /// Action sequence number.
    pub seq_no: u32,
    /// Live broker ID (`1..=3` strictly: Dhan=1, Zerodha=2, Fyers=3).
    pub broker_id: u8,
    /// Instrument symbol.
    pub instrument_id: String,
    /// Market segment.
    pub segment: String,
    /// Optional validated ISIN.
    pub isin: Option<String>,
    /// Signed direction (`+1` buy, `-1` sell).
    pub side: i8,
    /// Filled quantity.
    pub qty: u64,
    /// Execution price (`1e-4` INR).
    pub fill_price_1e4: i64,
    /// Statutory fee (`paise`).
    pub statutory_fee_paise: i64,
    /// Execution timestamp (UTC ns).
    pub ts_ns: i64,
}

/// Validate Indian ISIN format `^IN[A-Z0-9]{10}$` without regex runtime overhead.
#[must_use]
pub fn is_valid_indian_isin(isin: &str) -> bool {
    let bytes = isin.as_bytes();
    if bytes.len() != 12 || bytes[0] != b'I' || bytes[1] != b'N' {
        return false;
    }
    bytes[2..]
        .iter()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// Strict Conservation Law 7 filter: returns `Some(LiveTaxFillEvent)` ONLY when
/// `mode == LIVE && !is_virtual_netting && (1..=3).contains(&broker_id)`
/// (Dhan=1, Zerodha=2, Fyers=3 strictly; legacy AngelOne=4 and Upstox=5 permanently removed).
#[must_use]
pub fn extract_live_tax_fill(ev: &LedgerPersistEvent) -> Option<LiveTaxFillEvent> {
    if !ev.taken || ev.mode != LedgerMode::Live {
        return None;
    }
    let fill = ev.fill.as_ref()?;
    if fill.is_virtual_netting || !(1..=3).contains(&fill.broker_id) {
        return None;
    }
    Some(LiveTaxFillEvent {
        decision_id: ev.decision_id,
        seq_no: fill.seq_no,
        broker_id: fill.broker_id,
        instrument_id: ev.instrument_id.clone(),
        segment: fill.segment.clone(),
        isin: fill.isin.clone(),
        side: fill.side,
        qty: fill.qty,
        fill_price_1e4: fill.fill_price_1e4,
        statutory_fee_paise: fill.statutory_fee_paise,
        ts_ns: ev.signal_ts_ns,
    })
}

/// Outcome of a non-blocking `try_emit` push into the `outbound_persist` ring.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EmitOutcome {
    /// Event enqueued cleanly below 85% utilization.
    Enqueued {
        /// Current ring utilization percentage (`0..=100`).
        util_pct: usize,
    },
    /// Event enqueued, but ring hit `>= 85%` -> caller should emit Alerting `P1` warning.
    Warn85Enqueued {
        /// Current ring utilization percentage (`85..=97`).
        util_pct: usize,
    },
    /// Ring reached `>= 98%` or full -> caller MUST route `event` directly to NVMe spill WAL.
    SpillRequired {
        /// Current ring utilization percentage (`98..=100`).
        util_pct: usize,
        /// Un-enqueued event returned to caller for lossless spill.
        event: Box<LedgerPersistEvent>,
    },
}

/// Non-blocking `< 1.0 µs` SPSC emitter owned by the hot-path kernel shard.
pub struct OutboundPersistSink {
    producer: SpscProducer128<LedgerPersistEvent>,
    capacity: usize,
}

impl OutboundPersistSink {
    /// Create a paired producer sink and consumer with exact capacity (`32_768` by default).
    #[must_use]
    pub fn channel_with_capacity(capacity: usize) -> (Self, SpscConsumer128<LedgerPersistEvent>) {
        let cap = capacity.max(16);
        let (producer, consumer) = SpscRing128::channel(cap);
        (
            Self {
                producer,
                capacity: cap,
            },
            consumer,
        )
    }

    /// Create the canonical `32_768`-slot `outbound_persist` SPSC channel.
    #[must_use]
    pub fn channel() -> (Self, SpscConsumer128<LedgerPersistEvent>) {
        Self::channel_with_capacity(OUTBOUND_PERSIST_RING_CAP)
    }

    /// Current approximate ring utilization in `[0, 100]`.
    #[inline]
    #[must_use]
    pub fn utilization_pct(&self) -> usize {
        let free = self.producer.slots();
        let used = self.capacity.saturating_sub(free);
        (used.saturating_mul(100)) / self.capacity.max(1)
    }

    /// Non-blocking `try_push` (`0` SQL/file IO, `< 1.0 µs`).
    #[inline]
    pub fn try_emit(&mut self, event: LedgerPersistEvent) -> EmitOutcome {
        let util_before = self.utilization_pct();
        if util_before >= RING_SPILL_UTIL_PCT {
            return EmitOutcome::SpillRequired {
                util_pct: util_before,
                event: Box::new(event),
            };
        }
        match self.producer.try_push(event) {
            Ok(()) => {
                let util_after = self.utilization_pct();
                if util_after >= RING_WARN_UTIL_PCT {
                    EmitOutcome::Warn85Enqueued {
                        util_pct: util_after,
                    }
                } else {
                    EmitOutcome::Enqueued {
                        util_pct: util_after,
                    }
                }
            }
            Err(returned) => EmitOutcome::SpillRequired {
                util_pct: 100,
                event: Box::new(returned),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_event(
        mode: LedgerMode,
        taken: bool,
        broker_id: u8,
        virtual_net: bool,
    ) -> LedgerPersistEvent {
        LedgerPersistEvent::new_v7(
            1_767_100_000_000_000_000,
            mode,
            taken,
            if taken { "NONE" } else { "RMS_SPREAD_WIDE" },
            "strat-01",
            101,
            "NIFTY26JANFUT",
            Some(LedgerFillRecord {
                seq_no: 1,
                action_kind: "ENTRY_FILL".to_string(),
                broker_id,
                is_virtual_netting: virtual_net,
                segment: "FUT".to_string(),
                isin: None,
                side: 1,
                qty: 50,
                fill_price_1e4: 245_000_000,
                statutory_fee_paise: 2_360,
                exchange_trade_id: Some("EX123".to_string()),
                broker_order_id: Some("BO123".to_string()),
            }),
        )
    }

    #[test]
    fn ring_emitter_thresholds_warn_at_85_and_spill_at_98() {
        let (mut sink, mut rx) = OutboundPersistSink::channel_with_capacity(100);
        let mut saw_warn = false;
        let mut saw_spill = false;
        for _ in 0..105 {
            match sink.try_emit(sample_event(LedgerMode::Live, true, 1, false)) {
                EmitOutcome::Enqueued { .. } => {}
                EmitOutcome::Warn85Enqueued { util_pct } => {
                    assert!(util_pct >= RING_WARN_UTIL_PCT);
                    saw_warn = true;
                }
                EmitOutcome::SpillRequired { util_pct, .. } => {
                    assert!(util_pct >= RING_SPILL_UTIL_PCT);
                    saw_spill = true;
                }
            }
        }
        assert!(saw_warn, "expected >=85% warning threshold");
        assert!(saw_spill, "expected >=98% spill activation");
        assert!(rx.try_pop().is_some());
    }

    #[test]
    fn tax_filter_emits_strictly_live_non_virtual_real_broker_fills() {
        assert!(extract_live_tax_fill(&sample_event(LedgerMode::Live, true, 1, false)).is_some());
        assert!(extract_live_tax_fill(&sample_event(LedgerMode::Live, true, 2, false)).is_some());
        assert!(extract_live_tax_fill(&sample_event(LedgerMode::Live, true, 3, false)).is_some());
        // Reject removed legacy brokers (AngelOne=4, Upstox=5), Paper, Shadow, Sim=255, Virtual Netting, and Skipped
        assert!(extract_live_tax_fill(&sample_event(LedgerMode::Live, true, 4, false)).is_none());
        assert!(extract_live_tax_fill(&sample_event(LedgerMode::Live, true, 5, false)).is_none());
        assert!(extract_live_tax_fill(&sample_event(LedgerMode::Paper, true, 1, false)).is_none());
        assert!(extract_live_tax_fill(&sample_event(LedgerMode::Shadow, true, 1, false)).is_none());
        assert!(extract_live_tax_fill(&sample_event(LedgerMode::Live, true, 255, false)).is_none());
        assert!(extract_live_tax_fill(&sample_event(LedgerMode::Live, true, 1, true)).is_none());
        assert!(extract_live_tax_fill(&sample_event(LedgerMode::Live, false, 1, false)).is_none());
    }

    #[test]
    fn valid_indian_isin_format_enforced() {
        assert!(is_valid_indian_isin("INE002A01018"));
        assert!(!is_valid_indian_isin("US0378331005"));
        assert!(!is_valid_indian_isin("INE002A"));
        assert!(!is_valid_indian_isin("ine002a01018"));
    }
}
