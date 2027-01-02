//! `15–30 s` broker REST reconciler detecting all 9 canonical `reconciliation_diffs` kinds
//! with `5_000 ms` in-flight grace, `LiveBrokerAccountState` `> 30 s` fail-closed staleness
//! guard (`BlockReason::StaleBrokerCapital`), and Alerting `P0` routing (`tf-p1-f5-t4`).

use app_notify::dispatcher::{AlertDispatcher, AlertSeverity, ScrubbedAlert};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::str::FromStr;
use tf_core::broker::BrokerId;
use tf_core::codec::BrokerTag18;
use tf_core::fixed_point::{Paise, Price};
use tf_core::instrument::InstrumentKey;
use uuid::Uuid;

/// Default reconciler poll cadence (`TF_BROKER_RECON_INTERVAL_SEC = 20 s`, valid `15..=30 s`).
pub const DEFAULT_RECON_INTERVAL_SECS: u64 = 20;
/// In-flight order grace window (`TF_BROKER_RECON_INFLIGHT_GRACE_MS = 5_000 ms`).
pub const DEFAULT_RECON_INFLIGHT_GRACE_NS: i64 = 5_000_000_000;
/// Maximum permitted age of `LiveBrokerAccountState` (`30 s`) before failing closed.
pub const MAX_BROKER_CAPITAL_AGE_NS: i64 = 30_000_000_000;
/// Maximum permitted pre-order age of `LiveBrokerAccountState` (`5 s`) for Opening/ScaleIn.
pub const PRE_ORDER_CAPITAL_FRESHNESS_NS: i64 = 5_000_000_000;

/// Authoritative broker position snapshot from REST.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokerPosition {
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// Signed net quantity (`> 0` long, `< 0` short).
    pub net_qty: i32,
    /// Average price in `1e-4` INR.
    pub avg_price: Price,
}

/// Authoritative broker CNC holding snapshot from REST (for short-delivery & corp-action checks).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokerHolding {
    /// Target equity instrument key.
    pub instrument_key: InstrumentKey,
    /// Demat ISIN.
    pub isin: String,
    /// Settled + T1 quantity.
    pub total_qty: i32,
}

/// Authoritative live account capital/margin state fetched from broker REST APIs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveBrokerAccountState {
    /// Source broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: BrokerId,
    /// Available unencumbered cash in exact paise.
    pub available_cash_paise: Paise,
    /// Pledged collateral margin in exact paise.
    pub collateral_margin_paise: Paise,
    /// Currently utilized margin in exact paise.
    pub utilized_margin_paise: Paise,
    /// Remaining free margin in exact paise.
    pub free_margin_paise: Paise,
    /// Open broker positions.
    pub live_positions: Vec<BrokerPosition>,
    /// CNC demat holdings.
    pub live_holdings: Vec<BrokerHolding>,
    /// UTC nanosecond timestamp when snapshot was fetched.
    pub fetched_at_ns: i64,
}

/// Freshness classification for [`LiveBrokerAccountState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapitalFreshness {
    /// Fresh (`<= 5 s` old) — cleared for `Opening`/`ScaleIn`.
    PreOrderFresh,
    /// Usable for read-only display (`5 s < age <= 30 s`), refresh before opening.
    NeedsPreOrderRefresh,
    /// Age `> 30 s` — fail closed with `BlockReason::StaleBrokerCapital` & Alerting `P0`.
    StaleBrokerCapital,
}

impl LiveBrokerAccountState {
    /// Evaluate capital freshness against `now_ns` (`<= 5 s` pre-order, `> 30 s` fail-closed).
    #[must_use]
    pub fn freshness(&self, now_ns: i64) -> CapitalFreshness {
        let age = now_ns.saturating_sub(self.fetched_at_ns);
        if age > MAX_BROKER_CAPITAL_AGE_NS {
            CapitalFreshness::StaleBrokerCapital
        } else if age > PRE_ORDER_CAPITAL_FRESHNESS_NS {
            CapitalFreshness::NeedsPreOrderRefresh
        } else {
            CapitalFreshness::PreOrderFresh
        }
    }
}

/// All 9 canonical `reconciliation_diffs.diff_kind` classifications (`m0008` CHECK constraint).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReconciliationDiffKind {
    /// Broker reports `FILLED` / higher `filled_qty` not yet observed over WebSocket.
    MissedWsFill,
    /// Broker reports `REJECTED` or `CANCELLED` while local OMS still thinks order is open.
    MissedWsRejectOrCancel,
    /// Local order older than `5 s` in-flight grace does not exist in broker order book.
    GhostLocalOrder,
    /// Broker order lacks a valid 18-char `TF{L|P|B|O}...` tag (manual mobile/web app order).
    ExternalManualOrder,
    /// Broker triggered RMS auto-square-off (`MIS` cutoff or margin call).
    BrokerAutoSqoff,
    /// Broker net position quantity differs from local position book.
    PositionQtyDrift,
    /// Broker net position average price differs from local average price beyond tolerance.
    PositionAvgPriceDrift,
    /// Broker free/utilized margin diverges from local margin expectation beyond threshold.
    MarginMismatch,
    /// CNC demat holdings quantity differs from local ledger (split/bonus/corporate action drift).
    HoldingsCorporateDrift,
}

impl ReconciliationDiffKind {
    /// Exact SQL `CHECK` constraint string in `m0008` `reconciliation_diffs`.
    #[must_use]
    pub const fn as_sql(self) -> &'static str {
        match self {
            Self::MissedWsFill => "MISSED_WS_FILL",
            Self::MissedWsRejectOrCancel => "MISSED_WS_REJECT_OR_CANCEL",
            Self::GhostLocalOrder => "GHOST_LOCAL_ORDER",
            Self::ExternalManualOrder => "EXTERNAL_MANUAL_ORDER",
            Self::BrokerAutoSqoff => "BROKER_AUTO_SQOFF",
            Self::PositionQtyDrift => "POSITION_QTY_DRIFT",
            Self::PositionAvgPriceDrift => "POSITION_AVG_PRICE_DRIFT",
            Self::MarginMismatch => "MARGIN_MISMATCH",
            Self::HoldingsCorporateDrift => "HOLDINGS_CORPORATE_DRIFT",
        }
    }

    /// Default alerting severity assigned to this diff kind.
    #[must_use]
    pub const fn default_severity(self) -> AlertSeverity {
        match self {
            Self::GhostLocalOrder
            | Self::ExternalManualOrder
            | Self::PositionQtyDrift
            | Self::BrokerAutoSqoff => AlertSeverity::P0,
            Self::MissedWsFill
            | Self::MissedWsRejectOrCancel
            | Self::MarginMismatch
            | Self::HoldingsCorporateDrift => AlertSeverity::P1,
            Self::PositionAvgPriceDrift => AlertSeverity::P2,
        }
    }
}

/// Normalized order status compared during REST reconciliation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReconOrderStatus {
    /// Active working order.
    Open,
    /// Fully filled order.
    Filled,
    /// Cancelled order.
    Cancelled,
    /// Rejected order.
    Rejected,
}

/// Local OMS order record fed into reconciliation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalOrderSnapshot {
    /// Canonical 22-char `ClientOrderId`.
    pub client_order_id: String,
    /// 18-char `BrokerTag18`.
    pub broker_tag: String,
    /// Optional broker-assigned order ID.
    pub broker_order_id: Option<String>,
    /// Instrument key.
    pub instrument_key: InstrumentKey,
    /// Local OMS status.
    pub status: ReconOrderStatus,
    /// Local cumulative filled quantity.
    pub filled_qty: u32,
    /// UTC nanosecond submission timestamp (used for `5_000 ms` in-flight grace).
    pub submitted_at_ns: i64,
}

/// Broker REST order book record fed into reconciliation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrokerOrderSnapshot {
    /// Broker order ID.
    pub broker_order_id: String,
    /// Optional broker tag echoed by exchange/broker.
    pub broker_tag: Option<String>,
    /// Instrument key.
    pub instrument_key: InstrumentKey,
    /// Broker status.
    pub status: ReconOrderStatus,
    /// Broker cumulative filled quantity.
    pub filled_qty: u32,
    /// `true` if broker metadata indicates exchange/RMS auto-square-off.
    pub is_broker_auto_sqoff: bool,
}

/// Full local state snapshot compared against [`LiveBrokerAccountState`] and broker orders.
#[derive(Debug, Clone, Default)]
pub struct LocalReconState {
    /// Local working/recent orders.
    pub orders: Vec<LocalOrderSnapshot>,
    /// Local net positions.
    pub positions: Vec<BrokerPosition>,
    /// Local CNC holdings.
    pub holdings: Vec<BrokerHolding>,
    /// Expected free margin in exact paise.
    pub expected_free_margin_paise: Paise,
}

/// Detected reconciliation discrepancy persisted to `m0008` `reconciliation_diffs`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconciliationDiff {
    /// Owning broker account UUID.
    pub broker_account_id: Uuid,
    /// One of the 9 canonical diff kinds.
    pub diff_kind: ReconciliationDiffKind,
    /// Associated instrument key, if any.
    pub instrument_key: Option<InstrumentKey>,
    /// Broker order ID, if order-scoped.
    pub broker_order_id: Option<String>,
    /// Local 22-char `client_order_id`, if known.
    pub client_order_id: Option<String>,
    /// 18-char `broker_tag`, if known.
    pub broker_tag: Option<String>,
    /// Assigned alerting severity (`P0`, `P1`, or `P2`).
    pub severity: AlertSeverity,
    /// Summary detail (strictly non-secret).
    pub detail: String,
}

/// Check whether `tag` is a valid TrueFill 18-char `TF{L|P|B|O}` broker tag.
#[must_use]
pub fn is_valid_truefill_broker_tag(tag: Option<&str>) -> bool {
    let Some(raw) = tag else {
        return false;
    };
    let Ok(parsed) = BrokerTag18::from_str(raw) else {
        return false;
    };
    let mode_byte = parsed.as_str().as_bytes().get(2).copied().unwrap_or(0);
    matches!(mode_byte, b'L' | b'P' | b'B' | b'O')
}

/// Stateless deterministic reconciler producing `reconciliation_diffs` without ever silently
/// overwriting local positions or orders.
#[derive(Debug, Clone, Copy)]
pub struct BrokerReconciler {
    /// Grace period in nanoseconds before flagging missing local orders as `GHOST_LOCAL_ORDER`.
    pub inflight_grace_ns: i64,
    /// Margin mismatch tolerance in exact paise (default `₹100.00 = 10_000` paise).
    pub margin_tolerance_paise: i64,
    /// Average price drift tolerance in `1e-4` INR (default `₹0.05 = 500`).
    pub avg_price_tolerance_1e4: i64,
}

impl Default for BrokerReconciler {
    fn default() -> Self {
        Self {
            inflight_grace_ns: DEFAULT_RECON_INFLIGHT_GRACE_NS,
            margin_tolerance_paise: 10_000,
            avg_price_tolerance_1e4: 500,
        }
    }
}

impl BrokerReconciler {
    /// Compare `local` state against authoritative `broker_orders` and `broker_state` at `now_ns`.
    #[must_use]
    pub fn reconcile(
        &self,
        broker_account_id: Uuid,
        now_ns: i64,
        local: &LocalReconState,
        broker_orders: &[BrokerOrderSnapshot],
        broker_state: &LiveBrokerAccountState,
    ) -> Vec<ReconciliationDiff> {
        let mut diffs = Vec::new();

        // Index broker orders by broker_tag and broker_order_id.
        let mut broker_by_tag: HashMap<&str, &BrokerOrderSnapshot> = HashMap::new();
        let mut broker_by_id: HashMap<&str, &BrokerOrderSnapshot> = HashMap::new();
        for bo in broker_orders {
            broker_by_id.insert(bo.broker_order_id.as_str(), bo);
            if let Some(ref tag) = bo.broker_tag {
                broker_by_tag.insert(tag.as_str(), bo);
            }
        }

        // 1. Inspect every broker order for BROKER_AUTO_SQOFF and EXTERNAL_MANUAL_ORDER.
        for bo in broker_orders {
            if bo.is_broker_auto_sqoff {
                diffs.push(ReconciliationDiff {
                    broker_account_id,
                    diff_kind: ReconciliationDiffKind::BrokerAutoSqoff,
                    instrument_key: Some(bo.instrument_key),
                    broker_order_id: Some(bo.broker_order_id.clone()),
                    client_order_id: None,
                    broker_tag: bo.broker_tag.clone(),
                    severity: ReconciliationDiffKind::BrokerAutoSqoff.default_severity(),
                    detail: "broker RMS auto-square-off detected".to_string(),
                });
                continue;
            }
            if !is_valid_truefill_broker_tag(bo.broker_tag.as_deref()) {
                diffs.push(ReconciliationDiff {
                    broker_account_id,
                    diff_kind: ReconciliationDiffKind::ExternalManualOrder,
                    instrument_key: Some(bo.instrument_key),
                    broker_order_id: Some(bo.broker_order_id.clone()),
                    client_order_id: None,
                    broker_tag: bo.broker_tag.clone(),
                    severity: ReconciliationDiffKind::ExternalManualOrder.default_severity(),
                    detail: "broker order lacks valid 18-char TF{L|P|B|O} tag".to_string(),
                });
            }
        }

        // 2. Inspect every local order against broker book (honoring 5 s in-flight grace).
        for lo in &local.orders {
            let matched = lo
                .broker_order_id
                .as_deref()
                .and_then(|id| broker_by_id.get(id).copied())
                .or_else(|| broker_by_tag.get(lo.broker_tag.as_str()).copied());

            match matched {
                None => {
                    let age_ns = now_ns.saturating_sub(lo.submitted_at_ns);
                    if lo.status == ReconOrderStatus::Open && age_ns >= self.inflight_grace_ns {
                        diffs.push(ReconciliationDiff {
                            broker_account_id,
                            diff_kind: ReconciliationDiffKind::GhostLocalOrder,
                            instrument_key: Some(lo.instrument_key),
                            broker_order_id: lo.broker_order_id.clone(),
                            client_order_id: Some(lo.client_order_id.clone()),
                            broker_tag: Some(lo.broker_tag.clone()),
                            severity: ReconciliationDiffKind::GhostLocalOrder.default_severity(),
                            detail: "local open order absent from broker book past 5s grace"
                                .to_string(),
                        });
                    }
                }
                Some(bo) => {
                    if bo.filled_qty > lo.filled_qty
                        || (bo.status == ReconOrderStatus::Filled
                            && lo.status != ReconOrderStatus::Filled)
                    {
                        diffs.push(ReconciliationDiff {
                            broker_account_id,
                            diff_kind: ReconciliationDiffKind::MissedWsFill,
                            instrument_key: Some(lo.instrument_key),
                            broker_order_id: Some(bo.broker_order_id.clone()),
                            client_order_id: Some(lo.client_order_id.clone()),
                            broker_tag: Some(lo.broker_tag.clone()),
                            severity: ReconciliationDiffKind::MissedWsFill.default_severity(),
                            detail: format!(
                                "broker filled_qty={} exceeds local filled_qty={}",
                                bo.filled_qty, lo.filled_qty
                            ),
                        });
                    } else if lo.status == ReconOrderStatus::Open
                        && matches!(
                            bo.status,
                            ReconOrderStatus::Rejected | ReconOrderStatus::Cancelled
                        )
                    {
                        diffs.push(ReconciliationDiff {
                            broker_account_id,
                            diff_kind: ReconciliationDiffKind::MissedWsRejectOrCancel,
                            instrument_key: Some(lo.instrument_key),
                            broker_order_id: Some(bo.broker_order_id.clone()),
                            client_order_id: Some(lo.client_order_id.clone()),
                            broker_tag: Some(lo.broker_tag.clone()),
                            severity: ReconciliationDiffKind::MissedWsRejectOrCancel
                                .default_severity(),
                            detail: format!("broker reports {:?} while local is OPEN", bo.status),
                        });
                    }
                }
            }
        }

        // 3. Compare net positions (POSITION_QTY_DRIFT & POSITION_AVG_PRICE_DRIFT).
        let local_pos: HashMap<InstrumentKey, &BrokerPosition> = local
            .positions
            .iter()
            .map(|p| (p.instrument_key, p))
            .collect();
        let broker_pos: HashMap<InstrumentKey, &BrokerPosition> = broker_state
            .live_positions
            .iter()
            .map(|p| (p.instrument_key, p))
            .collect();

        for (&inst, bp) in &broker_pos {
            match local_pos.get(&inst) {
                None if bp.net_qty != 0 => {
                    diffs.push(ReconciliationDiff {
                        broker_account_id,
                        diff_kind: ReconciliationDiffKind::PositionQtyDrift,
                        instrument_key: Some(inst),
                        broker_order_id: None,
                        client_order_id: None,
                        broker_tag: None,
                        severity: ReconciliationDiffKind::PositionQtyDrift.default_severity(),
                        detail: format!("broker net_qty={} missing locally", bp.net_qty),
                    });
                }
                Some(lp) if lp.net_qty != bp.net_qty => {
                    diffs.push(ReconciliationDiff {
                        broker_account_id,
                        diff_kind: ReconciliationDiffKind::PositionQtyDrift,
                        instrument_key: Some(inst),
                        broker_order_id: None,
                        client_order_id: None,
                        broker_tag: None,
                        severity: ReconciliationDiffKind::PositionQtyDrift.default_severity(),
                        detail: format!(
                            "local net_qty={} vs broker net_qty={}",
                            lp.net_qty, bp.net_qty
                        ),
                    });
                }
                Some(lp)
                    if (lp.avg_price.0 - bp.avg_price.0).abs() > self.avg_price_tolerance_1e4 =>
                {
                    diffs.push(ReconciliationDiff {
                        broker_account_id,
                        diff_kind: ReconciliationDiffKind::PositionAvgPriceDrift,
                        instrument_key: Some(inst),
                        broker_order_id: None,
                        client_order_id: None,
                        broker_tag: None,
                        severity: ReconciliationDiffKind::PositionAvgPriceDrift.default_severity(),
                        detail: format!(
                            "local avg_price={} vs broker avg_price={}",
                            lp.avg_price.0, bp.avg_price.0
                        ),
                    });
                }
                _ => {}
            }
        }
        for (&inst, lp) in &local_pos {
            if !broker_pos.contains_key(&inst) && lp.net_qty != 0 {
                diffs.push(ReconciliationDiff {
                    broker_account_id,
                    diff_kind: ReconciliationDiffKind::PositionQtyDrift,
                    instrument_key: Some(inst),
                    broker_order_id: None,
                    client_order_id: None,
                    broker_tag: None,
                    severity: ReconciliationDiffKind::PositionQtyDrift.default_severity(),
                    detail: format!("local net_qty={} absent at broker", lp.net_qty),
                });
            }
        }

        // 4. Compare free margin (`MARGIN_MISMATCH`).
        let margin_delta =
            (local.expected_free_margin_paise.0 - broker_state.free_margin_paise.0).abs();
        if margin_delta > self.margin_tolerance_paise {
            diffs.push(ReconciliationDiff {
                broker_account_id,
                diff_kind: ReconciliationDiffKind::MarginMismatch,
                instrument_key: None,
                broker_order_id: None,
                client_order_id: None,
                broker_tag: None,
                severity: ReconciliationDiffKind::MarginMismatch.default_severity(),
                detail: format!("free margin divergence {} paise", margin_delta),
            });
        }

        // 5. Compare CNC holdings (`HOLDINGS_CORPORATE_DRIFT`).
        let local_hold: HashMap<InstrumentKey, i32> = local
            .holdings
            .iter()
            .map(|h| (h.instrument_key, h.total_qty))
            .collect();
        for bh in &broker_state.live_holdings {
            let lq = local_hold.get(&bh.instrument_key).copied().unwrap_or(0);
            if lq != bh.total_qty {
                diffs.push(ReconciliationDiff {
                    broker_account_id,
                    diff_kind: ReconciliationDiffKind::HoldingsCorporateDrift,
                    instrument_key: Some(bh.instrument_key),
                    broker_order_id: None,
                    client_order_id: None,
                    broker_tag: None,
                    severity: ReconciliationDiffKind::HoldingsCorporateDrift.default_severity(),
                    detail: format!(
                        "ISIN {} local qty={} vs broker qty={}",
                        bh.isin, lq, bh.total_qty
                    ),
                });
            }
        }

        diffs
    }

    /// Emit `P0` alerts for critical reconciliation diffs (never mutating local state).
    pub async fn notify_p0_diffs(
        &self,
        dispatcher: &AlertDispatcher,
        diffs: &[ReconciliationDiff],
    ) {
        for diff in diffs.iter().filter(|d| d.severity == AlertSeverity::P0) {
            let alert = ScrubbedAlert::from_raw(
                "BROKER_POS_MISMATCH",
                "BROKER",
                AlertSeverity::P0,
                Some(format!(
                    "recon:{}:{}",
                    diff.broker_account_id,
                    diff.diff_kind.as_sql()
                )),
                true,
                &format!("Broker reconciliation P0: {}", diff.diff_kind.as_sql()),
                &diff.detail,
            );
            let _ = dispatcher.dispatch(alert, false).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_nine_diff_kinds_and_5s_grace() {
        let acct = Uuid::now_v7();
        let now_ns = 1_735_000_100_000_000_000_i64;
        let recon = BrokerReconciler::default();

        // In-flight local order submitted 2 s ago (< 5 s grace) MUST NOT trigger GHOST_LOCAL_ORDER.
        let local = LocalReconState {
            orders: vec![
                // Young in-flight (< 5 s) -> suppressed
                LocalOrderSnapshot {
                    client_order_id: "TF-L-20456-01-00000001".to_string(),
                    broker_tag: "TFL204560100000001".to_string(),
                    broker_order_id: None,
                    instrument_key: InstrumentKey(1),
                    status: ReconOrderStatus::Open,
                    filled_qty: 0,
                    submitted_at_ns: now_ns - 2_000_000_000,
                },
                // Old missing local order (> 5 s) -> GHOST_LOCAL_ORDER
                LocalOrderSnapshot {
                    client_order_id: "TF-L-20456-01-00000002".to_string(),
                    broker_tag: "TFL204560100000002".to_string(),
                    broker_order_id: Some("BRK-GHOST".to_string()),
                    instrument_key: InstrumentKey(2),
                    status: ReconOrderStatus::Open,
                    filled_qty: 0,
                    submitted_at_ns: now_ns - 10_000_000_000,
                },
                // Broker filled while local still Open -> MISSED_WS_FILL
                LocalOrderSnapshot {
                    client_order_id: "TF-L-20456-01-00000003".to_string(),
                    broker_tag: "TFL204560100000003".to_string(),
                    broker_order_id: Some("BRK-FILL".to_string()),
                    instrument_key: InstrumentKey(3),
                    status: ReconOrderStatus::Open,
                    filled_qty: 0,
                    submitted_at_ns: now_ns - 8_000_000_000,
                },
                // Broker rejected while local still Open -> MISSED_WS_REJECT_OR_CANCEL
                LocalOrderSnapshot {
                    client_order_id: "TF-L-20456-01-00000004".to_string(),
                    broker_tag: "TFL204560100000004".to_string(),
                    broker_order_id: Some("BRK-REJ".to_string()),
                    instrument_key: InstrumentKey(4),
                    status: ReconOrderStatus::Open,
                    filled_qty: 0,
                    submitted_at_ns: now_ns - 8_000_000_000,
                },
            ],
            positions: vec![
                BrokerPosition {
                    instrument_key: InstrumentKey(10),
                    net_qty: 50,
                    avg_price: Price(1_000_000),
                },
                BrokerPosition {
                    instrument_key: InstrumentKey(11),
                    net_qty: 75,
                    avg_price: Price(2_000_000),
                },
            ],
            holdings: vec![BrokerHolding {
                instrument_key: InstrumentKey(20),
                isin: "INE002A01018".to_string(),
                total_qty: 10,
            }],
            expected_free_margin_paise: Paise(5_000_000),
        };

        let broker_orders = vec![
            BrokerOrderSnapshot {
                broker_order_id: "BRK-FILL".to_string(),
                broker_tag: Some("TFL204560100000003".to_string()),
                instrument_key: InstrumentKey(3),
                status: ReconOrderStatus::Filled,
                filled_qty: 50,
                is_broker_auto_sqoff: false,
            },
            BrokerOrderSnapshot {
                broker_order_id: "BRK-REJ".to_string(),
                broker_tag: Some("TFL204560100000004".to_string()),
                instrument_key: InstrumentKey(4),
                status: ReconOrderStatus::Rejected,
                filled_qty: 0,
                is_broker_auto_sqoff: false,
            },
            // Missing valid TF tag -> EXTERNAL_MANUAL_ORDER
            BrokerOrderSnapshot {
                broker_order_id: "BRK-MOBILE".to_string(),
                broker_tag: Some("KITE-MOBILE-APP".to_string()),
                instrument_key: InstrumentKey(5),
                status: ReconOrderStatus::Filled,
                filled_qty: 25,
                is_broker_auto_sqoff: false,
            },
            // Broker RMS auto-square-off -> BROKER_AUTO_SQOFF
            BrokerOrderSnapshot {
                broker_order_id: "BRK-SQOFF".to_string(),
                broker_tag: None,
                instrument_key: InstrumentKey(6),
                status: ReconOrderStatus::Filled,
                filled_qty: 25,
                is_broker_auto_sqoff: true,
            },
        ];

        let broker_state = LiveBrokerAccountState {
            broker_id: BrokerId::Zerodha,
            available_cash_paise: Paise(4_500_000),
            collateral_margin_paise: Paise(0),
            utilized_margin_paise: Paise(500_000),
            free_margin_paise: Paise(4_500_000), // ₹5,000 divergence -> MARGIN_MISMATCH
            live_positions: vec![
                // Qty drift -> POSITION_QTY_DRIFT
                BrokerPosition {
                    instrument_key: InstrumentKey(10),
                    net_qty: 100,
                    avg_price: Price(1_000_000),
                },
                // Avg price drift -> POSITION_AVG_PRICE_DRIFT
                BrokerPosition {
                    instrument_key: InstrumentKey(11),
                    net_qty: 75,
                    avg_price: Price(2_005_000),
                },
            ],
            live_holdings: vec![BrokerHolding {
                instrument_key: InstrumentKey(20),
                isin: "INE002A01018".to_string(),
                total_qty: 20, // 1:1 bonus share drift -> HOLDINGS_CORPORATE_DRIFT
            }],
            fetched_at_ns: now_ns - 35_000_000_000, // 35 s stale!
        };

        // Verify LiveBrokerAccountState staleness fail-closed (> 30 s).
        assert_eq!(
            broker_state.freshness(now_ns),
            CapitalFreshness::StaleBrokerCapital
        );

        let diffs = recon.reconcile(acct, now_ns, &local, &broker_orders, &broker_state);
        // Young in-flight order #1 was NOT flagged as ghost.
        assert!(
            !diffs
                .iter()
                .any(|d| d.client_order_id.as_deref() == Some("TF-L-20456-01-00000001"))
        );

        let kinds: HashSet<ReconciliationDiffKind> = diffs.iter().map(|d| d.diff_kind).collect();
        assert_eq!(
            kinds.len(),
            9,
            "expected all 9 canonical reconciliation diff kinds, got {kinds:?}"
        );
    }
}
