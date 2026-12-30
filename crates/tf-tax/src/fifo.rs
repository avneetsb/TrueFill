//! Cross-broker `(pan_entity_id, isin)` FIFO lot matcher, `LiveFillOnly` guard, and exact `i128`
//! corporate-action adjustments (`tf-p4-f6-t2`, `tf-p4-f6-t4`, `ARCH-09` 100% float-free).

use std::collections::{BTreeMap, VecDeque};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::math::{
    TaxMathError, consume_fifo_tranche, is_valid_indian_isin, round_half_even_i128,
    split_demerger_cost, unit_price_1e4_from_cost_paise, value_paise_from_price_1e4,
};

/// Allowed production brokers for C21 Indian tax ledger (`m0019` `CHECK (broker_id IN (1, 2, 3))`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum TaxBrokerId {
    /// DhanHQ (`broker_id = 1`).
    Dhan = 1,
    /// Zerodha Kite (`broker_id = 2`).
    Zerodha = 2,
    /// Fyers (`broker_id = 3`).
    Fyers = 3,
}

impl TaxBrokerId {
    /// Validates a numeric broker id strictly in `{1, 2, 3}` (rejects `Sim=255`).
    ///
    /// # Errors
    /// Returns [`FifoError::ForbiddenBrokerId`] on any id outside `{1, 2, 3}`.
    pub const fn try_from_u8(id: u8) -> Result<Self, FifoError> {
        match id {
            1 => Ok(Self::Dhan),
            2 => Ok(Self::Zerodha),
            3 => Ok(Self::Fyers),
            other => Err(FifoError::ForbiddenBrokerId(other)),
        }
    }

    /// Returns canonical numeric broker id (`1`, `2`, `3`).
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Market segment matching `m0019` `tax_trade_fills.segment`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BrokerSegment {
    /// Cash equity delivery (`CNC`, requires valid Indian ISIN).
    EqDelivery,
    /// Cash equity intraday (`MIS`, speculative business income).
    EqIntraday,
    /// NSE/BSE Equity Futures (non-speculative business income).
    FoFut,
    /// NSE/BSE Equity Options (non-speculative business income).
    FoOpt,
    /// MCX Commodity Futures.
    McxFut,
    /// MCX Commodity Options.
    McxOpt,
}

/// Trade side (`BUY` or `SELL`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TaxSide {
    /// Opening/buy leg.
    Buy,
    /// Disposal/sell leg.
    Sell,
}

/// Gain holding classification (`m0019` `tax_matched_disposals.gain_class`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GainClass {
    /// Listed equity held `<= 12` calendar months (`Sec 111A`).
    Stcg111a,
    /// Listed equity held `> 12` calendar months (`Sec 112A`).
    Ltcg112a,
}

/// Errors raised by `LiveFillOnly` validation, FIFO matching, or corporate-action transforms.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum FifoError {
    /// Rejected non-`LIVE` mode (`PAPER`, `SHADOW`, `BACKTEST`, ...).
    #[error("C21_PAPER_CONTAMINATION_ATTEMPT: non-LIVE mode '{0}' rejected")]
    NonLiveMode(String),
    /// Rejected internal virtual STP netting fill (`is_virtual_netting == true`).
    #[error("C21_PAPER_CONTAMINATION_ATTEMPT: virtual-netting fill rejected")]
    VirtualNettingRejected,
    /// Rejected forbidden broker id (e.g. `Sim = 255`).
    #[error("C21_PAPER_CONTAMINATION_ATTEMPT: forbidden broker_id {0} (must be 1, 2, or 3)")]
    ForbiddenBrokerId(u8),
    /// Invalid or missing Indian ISIN on `EQ_DELIVERY`.
    #[error("EQ_DELIVERY fill requires valid 12-char Indian ISIN, got {0:?}")]
    InvalidIsin(Option<String>),
    /// Non-positive fill quantity or negative price.
    #[error("invalid fill qty={qty} or price_1e4={price_1e4}")]
    InvalidFillAmounts {
        /// Quantity.
        qty: i64,
        /// Price in `1e-4` INR.
        price_1e4: i64,
    },
    /// Invalid corporate action ratio or demerger allocation.
    #[error("invalid corporate action parameters: {0}")]
    InvalidCorpAction(String),
    /// Exact integer arithmetic failure.
    #[error(transparent)]
    Math(#[from] TaxMathError),
}

/// Raw unvalidated fill input passed to [`LiveFillOnly::try_new`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveFillInput {
    /// Primary fill UUID.
    pub tax_fill_id: Uuid,
    /// Monotonic fill sequence breaking ties on identical timestamps.
    pub fill_seq: i64,
    /// Owning PAN entity UUID (`m0019` `pan_entity_id`).
    pub pan_entity_id: Uuid,
    /// Execution mode string — MUST strictly equal `"LIVE"`.
    pub mode: String,
    /// Internal virtual-netting flag — MUST strictly equal `false`.
    pub is_virtual_netting: bool,
    /// Validated production broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: TaxBrokerId,
    /// Segment (`EQ_DELIVERY`, `EQ_INTRADAY`, `FO_FUT`, ...).
    pub segment: BrokerSegment,
    /// Canonical instrument identifier.
    pub instrument_id: String,
    /// 12-char Indian ISIN (mandatory for `EQ_DELIVERY`).
    pub isin: Option<String>,
    /// Trade side (`Buy` or `Sell`).
    pub side: TaxSide,
    /// Positive traded quantity.
    pub qty: i64,
    /// Execution price in `1e-4` INR (`₹1,400.00 = 14_000_000`).
    pub price_1e4: i64,
    /// Transfer expenses **excluding STT** (brokerage + exchange txn + SEBI + stamp + IPFT + DP + GST).
    pub transfer_exp_excl_stt_paise: i64,
    /// STT/CTT paid on this leg (strictly non-deductible for Schedule CG, allowed for Business Income).
    pub stt_paise: i64,
    /// Civil IST trading date.
    pub trade_date_ist: NaiveDate,
    /// UTC execution timestamp in seconds.
    pub trade_ts_utc_secs: i64,
    /// Optional Jan 31, 2018 grandfathered FMV (`1e-4` INR) for pre-2018-02-01 holdings.
    pub fmv_2018_01_31_1e4: Option<i64>,
}

/// Compile-time/construction-boundary newtype guaranteeing a fill is strictly `LIVE`,
/// non-virtual (`!is_virtual_netting`), from a real broker (`1 | 2 | 3`), and ISIN-valid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveFillOnly(LiveFillInput);

impl LiveFillOnly {
    /// Validates and wraps a raw fill into [`LiveFillOnly`].
    ///
    /// # Errors
    /// Returns [`FifoError`] if `mode != "LIVE"`, `is_virtual_netting == true`, `qty <= 0`,
    /// `price_1e4 < 0`, or `EQ_DELIVERY` lacks a valid Indian ISIN.
    pub fn try_new(input: LiveFillInput) -> Result<Self, FifoError> {
        if input.mode != "LIVE" {
            return Err(FifoError::NonLiveMode(input.mode));
        }
        if input.is_virtual_netting {
            return Err(FifoError::VirtualNettingRejected);
        }
        if input.qty <= 0 || input.price_1e4 < 0 {
            return Err(FifoError::InvalidFillAmounts {
                qty: input.qty,
                price_1e4: input.price_1e4,
            });
        }
        if input.segment == BrokerSegment::EqDelivery {
            let valid = input.isin.as_deref().is_some_and(is_valid_indian_isin);
            if !valid {
                return Err(FifoError::InvalidIsin(input.isin));
            }
        }
        Ok(Self(input))
    }

    /// Helper validating numeric `broker_id_raw` (rejects `Sim = 255`) before constructing [`LiveFillOnly`].
    ///
    /// # Errors
    /// Returns [`FifoError::ForbiddenBrokerId`] on `broker_id_raw` outside `{1, 2, 3}`, or other
    /// [`LiveFillOnly::try_new`] validation failures.
    #[allow(clippy::too_many_arguments)]
    pub fn try_from_raw_broker(
        tax_fill_id: Uuid,
        fill_seq: i64,
        pan_entity_id: Uuid,
        mode: &str,
        is_virtual_netting: bool,
        broker_id_raw: u8,
        segment: BrokerSegment,
        instrument_id: impl Into<String>,
        isin: Option<String>,
        side: TaxSide,
        qty: i64,
        price_1e4: i64,
        transfer_exp_excl_stt_paise: i64,
        stt_paise: i64,
        trade_date_ist: NaiveDate,
        trade_ts_utc_secs: i64,
        fmv_2018_01_31_1e4: Option<i64>,
    ) -> Result<Self, FifoError> {
        let broker_id = TaxBrokerId::try_from_u8(broker_id_raw)?;
        Self::try_new(LiveFillInput {
            tax_fill_id,
            fill_seq,
            pan_entity_id,
            mode: mode.to_owned(),
            is_virtual_netting,
            broker_id,
            segment,
            instrument_id: instrument_id.into(),
            isin,
            side,
            qty,
            price_1e4,
            transfer_exp_excl_stt_paise,
            stt_paise,
            trade_date_ist,
            trade_ts_utc_secs,
            fmv_2018_01_31_1e4,
        })
    }

    /// Read-only view of the validated fill fields.
    #[must_use]
    pub const fn inner(&self) -> &LiveFillInput {
        &self.0
    }
}

/// One open equity delivery FIFO lot (`m0019` `tax_fifo_lots`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FifoLot {
    /// Lot UUID.
    pub lot_id: Uuid,
    /// Owning PAN entity UUID.
    pub pan_entity_id: Uuid,
    /// Current ISIN of this lot.
    pub isin: String,
    /// Originating buy fill UUID.
    pub origin_fill_id: Uuid,
    /// Originating broker id (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub origin_broker_id: TaxBrokerId,
    /// Acquisition date in IST (preserved on splits/demergers/mergers; allotment date on bonus).
    pub buy_date_ist: NaiveDate,
    /// UTC timestamp in seconds for strict FIFO ordering.
    pub buy_ts_utc_secs: i64,
    /// Monotonic fill sequence breaking same-second ties.
    pub fill_seq: i64,
    /// Original lot quantity (post-adjustment).
    pub original_qty: i64,
    /// Remaining unconsumed quantity.
    pub remaining_qty: i64,
    /// Remaining exact integer total cost basis in paise (guarantees `0 Paise` conservation).
    pub remaining_cost_paise: i64,
    /// Current adjusted unit cost in `1e-4` INR (derived from `remaining_cost_paise / remaining_qty`).
    pub adjusted_unit_cost_1e4: i64,
    /// Optional adjusted Jan 31, 2018 FMV in `1e-4` INR (adjusted identically by splits/demergers).
    pub fmv_2018_01_31_1e4: Option<i64>,
    /// Audit trail of corporate actions applied to this lot.
    pub corp_action_lineage: Vec<String>,
}

/// One matched equity delivery FIFO disposal (`m0019` `tax_matched_disposals`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchedDisposal {
    /// Deterministic disposal UUID.
    pub disposal_id: Uuid,
    /// Owning PAN entity UUID.
    pub pan_entity_id: Uuid,
    /// Sell fill UUID.
    pub sell_fill_id: Uuid,
    /// Consumed buy lot UUID.
    pub buy_lot_id: Uuid,
    /// Originating buy broker id.
    pub buy_broker_id: TaxBrokerId,
    /// Disposing sell broker id.
    pub sell_broker_id: TaxBrokerId,
    /// ISIN disposed.
    pub isin: String,
    /// Matched quantity.
    pub matched_qty: i64,
    /// Acquisition date (IST).
    pub buy_date_ist: NaiveDate,
    /// Disposal date (IST).
    pub sell_date_ist: NaiveDate,
    /// Exact calendar holding days (`sell_date_ist - buy_date_ist`).
    pub holding_days: i32,
    /// Holding-period class (`STCG_111A` vs `LTCG_112A`, > 12 calendar months = LTCG).
    pub gain_class: GainClass,
    /// Gross sale consideration in paise.
    pub sale_value_paise: i64,
    /// Exact consumed historical cost basis in paise (before Sec 112A grandfathering).
    pub actual_cost_basis_paise: i64,
    /// Optional Jan 31, 2018 grandfathered FMV per share (`1e-4` INR) if bought `< 2018-02-01`.
    pub fmv_2018_01_31_1e4: Option<i64>,
    /// Pro-rata sell transfer expenses excluding STT (paise).
    pub transfer_exp_excl_stt_paise: i64,
    /// Pro-rata STT paid on sell leg (excluded from CG deduction per IT Act Sec 48).
    pub stt_excluded_paise: i64,
}

/// Reconciliation diff emitted when sell quantity exceeds open FIFO lots (`MISSING_OPENING_LOT`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingOpeningLotDiff {
    /// Owning PAN entity UUID.
    pub pan_entity_id: Uuid,
    /// Sell fill UUID that lacked opening inventory.
    pub sell_fill_id: Uuid,
    /// Broker id of the sell fill.
    pub broker_id: TaxBrokerId,
    /// ISIN with missing buy lot.
    pub isin: String,
    /// Unmatched shortfall quantity (`> 0`).
    pub shortfall_qty: i64,
    /// Sell date (IST).
    pub sell_date_ist: NaiveDate,
    /// Explicit diff kind constant (`"MISSING_OPENING_LOT"`).
    pub diff_kind: String,
}

/// Outcome of applying one [`LiveFillOnly`] to the [`FifoEngine`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FillMatchOutcome {
    /// Newly created buy lot (when `side == Buy`).
    pub opened_lot: Option<FifoLot>,
    /// Matched disposals produced (when `side == Sell`).
    pub disposals: Vec<MatchedDisposal>,
    /// Unmatched shortfall alerts (`MISSING_OPENING_LOT`, never invents ₹0 cost).
    pub missing_opening_lots: Vec<MissingOpeningLotDiff>,
}

/// Corporate action transform applied across open lots for `(pan_entity_id, isin)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaxCorporateAction {
    /// Face-value split (`ratio_num : ratio_den`, e.g., `2:1` doubles qty, halves unit cost, 0 paise drift).
    Split {
        /// New shares per `ratio_den` held shares (e.g. `2` for 2:1 split).
        ratio_num: i64,
        /// Existing shares base (e.g. `1` for 2:1 split).
        ratio_den: i64,
        /// Ex-date (IST).
        ex_date_ist: NaiveDate,
    },
    /// Bonus issue (`bonus_num : held_den`): creates NEW zero-cost lot with `buy_date_ist = allotment_date_ist`.
    Bonus {
        /// Bonus shares issued per `held_den` shares held.
        bonus_num: i64,
        /// Existing shares base.
        held_den: i64,
        /// Allotment date (IST) — statutory holding period starts here.
        allotment_date_ist: NaiveDate,
    },
    /// Tax-neutral Section 47(vid) demerger: moves `demerged_cost_bps` to `resulting_isin`, preserving `buy_date_ist`.
    Demerger {
        /// Resulting company ISIN.
        resulting_isin: String,
        /// Basis points (`0..=10_000`) of parent cost basis allocated to `resulting_isin`.
        demerged_cost_bps: u16,
        /// Share exchange ratio numerator for resulting company (`qty_new = round(qty * ratio_num / ratio_den)`).
        ratio_num: i64,
        /// Share exchange ratio denominator.
        ratio_den: i64,
        /// Ex-date (IST).
        ex_date_ist: NaiveDate,
    },
    /// Tax-neutral Section 47(vii) merger: migrates lots into `target_isin` at swap ratio, preserving `buy_date_ist` and total cost.
    Merger {
        /// Acquiring company ISIN.
        target_isin: String,
        /// Swap ratio numerator.
        ratio_num: i64,
        /// Swap ratio denominator.
        ratio_den: i64,
        /// Effective date (IST).
        ex_date_ist: NaiveDate,
    },
    /// Ticker/ISIN lineage rename preserving lots, dates, and cost basis identically.
    SymbolRename {
        /// New ISIN (or identical ISIN if only ticker changed).
        new_isin: String,
        /// Effective date (IST).
        ex_date_ist: NaiveDate,
        /// Human note (e.g. `"ZOMATO->ETERNAL"`).
        note: String,
    },
}

/// Checks whether a listed Indian equity holding qualifies as LTCG under Section 112A
/// (strictly greater than 12 calendar months from `buy_date_ist`, i.e., `sell_date_ist > add_12_months(buy_date_ist)`).
#[must_use]
pub fn classify_equity_holding(buy_date_ist: NaiveDate, sell_date_ist: NaiveDate) -> GainClass {
    let anniversary = buy_date_ist
        .checked_add_months(chrono::Months::new(12))
        .unwrap_or(buy_date_ist);
    if sell_date_ist > anniversary {
        GainClass::Ltcg112a
    } else {
        GainClass::Stcg111a
    }
}

/// Deterministic cross-broker FIFO lot engine keyed strictly by `(pan_entity_id, isin)`.
#[derive(Clone, Debug, Default)]
pub struct FifoEngine {
    lots: BTreeMap<(Uuid, String), VecDeque<FifoLot>>,
    disposal_seq: u128,
}

impl FifoEngine {
    /// Creates an empty cross-broker FIFO matcher.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            lots: BTreeMap::new(),
            disposal_seq: 0,
        }
    }

    /// Processes a batch of validated `LIVE` fills in strict FIFO order
    /// `(trade_ts_utc_secs ASC, fill_seq ASC)`.
    ///
    /// # Errors
    /// Propagates arithmetic or invariant errors.
    pub fn apply_fills_sorted(
        &mut self,
        fills: &[LiveFillOnly],
    ) -> Result<FillMatchOutcome, FifoError> {
        let mut indices: Vec<usize> = (0..fills.len()).collect();
        indices.sort_by_key(|&i| {
            (
                fills[i].inner().trade_ts_utc_secs,
                fills[i].inner().fill_seq,
            )
        });

        let mut agg = FillMatchOutcome::default();
        for idx in indices {
            let out = self.apply_fill(&fills[idx])?;
            if let Some(lot) = out.opened_lot {
                agg.opened_lot = Some(lot);
            }
            agg.disposals.extend(out.disposals);
            agg.missing_opening_lots.extend(out.missing_opening_lots);
        }
        Ok(agg)
    }

    /// Applies one validated `LIVE` fill to the `(pan_entity_id, isin)` FIFO queue.
    ///
    /// Non-`EQ_DELIVERY` fills (intraday/F&O/MCX) are handled by `crate::business` and return
    /// an empty [`FillMatchOutcome`] here.
    ///
    /// # Errors
    /// Returns [`FifoError`] on invalid arithmetic or missing ISIN.
    pub fn apply_fill(&mut self, fill: &LiveFillOnly) -> Result<FillMatchOutcome, FifoError> {
        let f = fill.inner();
        if f.segment != BrokerSegment::EqDelivery {
            return Ok(FillMatchOutcome::default());
        }
        let isin = f.isin.clone().ok_or(FifoError::InvalidIsin(None))?;

        match f.side {
            TaxSide::Buy => {
                // Cost basis includes buy-side transfer charges EXCLUDING STT (Sec 48 proviso).
                let gross_paise = value_paise_from_price_1e4(f.qty, f.price_1e4)?;
                let total_cost_paise = gross_paise
                    .checked_add(f.transfer_exp_excl_stt_paise)
                    .ok_or(TaxMathError::Overflow)?;
                let unit_cost_1e4 = unit_price_1e4_from_cost_paise(total_cost_paise, f.qty)?;
                let lot = FifoLot {
                    lot_id: f.tax_fill_id,
                    pan_entity_id: f.pan_entity_id,
                    isin: isin.clone(),
                    origin_fill_id: f.tax_fill_id,
                    origin_broker_id: f.broker_id,
                    buy_date_ist: f.trade_date_ist,
                    buy_ts_utc_secs: f.trade_ts_utc_secs,
                    fill_seq: f.fill_seq,
                    original_qty: f.qty,
                    remaining_qty: f.qty,
                    remaining_cost_paise: total_cost_paise,
                    adjusted_unit_cost_1e4: unit_cost_1e4,
                    fmv_2018_01_31_1e4: f.fmv_2018_01_31_1e4,
                    corp_action_lineage: Vec::new(),
                };
                let queue = self.lots.entry((f.pan_entity_id, isin)).or_default();
                // Maintain strict (buy_ts_utc_secs ASC, fill_seq ASC) ordering even if out-of-order.
                if queue.back().is_none_or(|b| {
                    (b.buy_ts_utc_secs, b.fill_seq) <= (lot.buy_ts_utc_secs, lot.fill_seq)
                }) {
                    queue.push_back(lot.clone());
                } else {
                    let pos = queue.partition_point(|existing| {
                        (existing.buy_ts_utc_secs, existing.fill_seq)
                            <= (lot.buy_ts_utc_secs, lot.fill_seq)
                    });
                    queue.insert(pos, lot.clone());
                }
                Ok(FillMatchOutcome {
                    opened_lot: Some(lot),
                    disposals: Vec::new(),
                    missing_opening_lots: Vec::new(),
                })
            }
            TaxSide::Sell => {
                let mut remaining_to_sell = f.qty;
                let mut remaining_sale_paise = value_paise_from_price_1e4(f.qty, f.price_1e4)?;
                let mut remaining_exp_paise = f.transfer_exp_excl_stt_paise;
                let mut remaining_stt_paise = f.stt_paise;
                let mut disposals = Vec::new();
                let mut missing = Vec::new();

                if let Some(queue) = self.lots.get_mut(&(f.pan_entity_id, isin.clone())) {
                    while remaining_to_sell > 0 {
                        let Some(front) = queue.front_mut() else {
                            break;
                        };
                        let matched_qty = remaining_to_sell.min(front.remaining_qty);
                        let (cost_paise, leftover_lot_cost) = consume_fifo_tranche(
                            front.remaining_cost_paise,
                            front.remaining_qty,
                            matched_qty,
                        )?;
                        let (sale_slice, leftover_sale) = consume_fifo_tranche(
                            remaining_sale_paise,
                            remaining_to_sell,
                            matched_qty,
                        )?;
                        let (exp_slice, leftover_exp) = consume_fifo_tranche(
                            remaining_exp_paise,
                            remaining_to_sell,
                            matched_qty,
                        )?;
                        let (stt_slice, leftover_stt) = consume_fifo_tranche(
                            remaining_stt_paise,
                            remaining_to_sell,
                            matched_qty,
                        )?;

                        let holding_days = i32::try_from(
                            f.trade_date_ist
                                .signed_duration_since(front.buy_date_ist)
                                .num_days()
                                .max(0),
                        )
                        .unwrap_or(i32::MAX);
                        let gain_class =
                            classify_equity_holding(front.buy_date_ist, f.trade_date_ist);

                        self.disposal_seq = self.disposal_seq.saturating_add(1);
                        let disposal = MatchedDisposal {
                            disposal_id: Uuid::from_u128(
                                0x0195_C210_0000_7000_8000_0000_0000_0000 | self.disposal_seq,
                            ),
                            pan_entity_id: f.pan_entity_id,
                            sell_fill_id: f.tax_fill_id,
                            buy_lot_id: front.lot_id,
                            buy_broker_id: front.origin_broker_id,
                            sell_broker_id: f.broker_id,
                            isin: isin.clone(),
                            matched_qty,
                            buy_date_ist: front.buy_date_ist,
                            sell_date_ist: f.trade_date_ist,
                            holding_days,
                            gain_class,
                            sale_value_paise: sale_slice,
                            actual_cost_basis_paise: cost_paise,
                            fmv_2018_01_31_1e4: front.fmv_2018_01_31_1e4,
                            transfer_exp_excl_stt_paise: exp_slice,
                            stt_excluded_paise: stt_slice,
                        };
                        disposals.push(disposal);

                        front.remaining_qty -= matched_qty;
                        front.remaining_cost_paise = leftover_lot_cost;
                        if front.remaining_qty > 0 {
                            front.adjusted_unit_cost_1e4 = unit_price_1e4_from_cost_paise(
                                front.remaining_cost_paise,
                                front.remaining_qty,
                            )?;
                        } else {
                            queue.pop_front();
                        }

                        remaining_to_sell -= matched_qty;
                        remaining_sale_paise = leftover_sale;
                        remaining_exp_paise = leftover_exp;
                        remaining_stt_paise = leftover_stt;
                    }
                }

                // NEVER invent ₹0 cost basis when sell exceeds open FIFO lots!
                if remaining_to_sell > 0 {
                    missing.push(MissingOpeningLotDiff {
                        pan_entity_id: f.pan_entity_id,
                        sell_fill_id: f.tax_fill_id,
                        broker_id: f.broker_id,
                        isin,
                        shortfall_qty: remaining_to_sell,
                        sell_date_ist: f.trade_date_ist,
                        diff_kind: "MISSING_OPENING_LOT".to_owned(),
                    });
                }

                Ok(FillMatchOutcome {
                    opened_lot: None,
                    disposals,
                    missing_opening_lots: missing,
                })
            }
        }
    }

    /// Applies an exact `i128` corporate-action transform across all open lots for `(pan_entity_id, isin)`
    /// held strictly before `ex_date_ist`, conserving total cost basis to `0 Paise` drift.
    ///
    /// # Errors
    /// Returns [`FifoError`] on invalid ratios, invalid ISINs, or arithmetic overflow.
    pub fn apply_corporate_action(
        &mut self,
        pan_entity_id: Uuid,
        isin: &str,
        action: &TaxCorporateAction,
    ) -> Result<usize, FifoError> {
        match action {
            TaxCorporateAction::Split {
                ratio_num,
                ratio_den,
                ex_date_ist,
            } => {
                if *ratio_num <= 0 || *ratio_den <= 0 {
                    return Err(FifoError::InvalidCorpAction(format!(
                        "split ratio must be positive: {ratio_num}/{ratio_den}"
                    )));
                }
                let Some(queue) = self.lots.get_mut(&(pan_entity_id, isin.to_owned())) else {
                    return Ok(0);
                };
                let mut touched = 0_usize;
                for lot in queue.iter_mut() {
                    if lot.buy_date_ist >= *ex_date_ist || lot.remaining_qty <= 0 {
                        continue;
                    }
                    let new_qty = round_half_even_i128(
                        i128::from(lot.remaining_qty) * i128::from(*ratio_num),
                        i128::from(*ratio_den),
                    )?;
                    if new_qty <= 0 {
                        return Err(FifoError::InvalidCorpAction(
                            "split yielded non-positive qty".to_owned(),
                        ));
                    }
                    // Total remaining_cost_paise is UNCHANGED (0 Paise drift)!
                    lot.remaining_qty = new_qty;
                    lot.original_qty = round_half_even_i128(
                        i128::from(lot.original_qty) * i128::from(*ratio_num),
                        i128::from(*ratio_den),
                    )?;
                    lot.adjusted_unit_cost_1e4 = unit_price_1e4_from_cost_paise(
                        lot.remaining_cost_paise,
                        lot.remaining_qty,
                    )?;
                    if let Some(fmv) = lot.fmv_2018_01_31_1e4 {
                        lot.fmv_2018_01_31_1e4 = Some(round_half_even_i128(
                            i128::from(fmv) * i128::from(*ratio_den),
                            i128::from(*ratio_num),
                        )?);
                    }
                    lot.corp_action_lineage
                        .push(format!("SPLIT {ratio_num}:{ratio_den} @{ex_date_ist}"));
                    touched += 1;
                }
                Ok(touched)
            }
            TaxCorporateAction::Bonus {
                bonus_num,
                held_den,
                allotment_date_ist,
            } => {
                if *bonus_num <= 0 || *held_den <= 0 {
                    return Err(FifoError::InvalidCorpAction(format!(
                        "bonus ratio must be positive: {bonus_num}/{held_den}"
                    )));
                }
                let Some(queue) = self.lots.get_mut(&(pan_entity_id, isin.to_owned())) else {
                    return Ok(0);
                };
                let mut total_eligible_qty = 0_i64;
                let mut sample_broker = TaxBrokerId::Zerodha;
                let mut sample_fill = Uuid::nil();
                let mut max_seq = 0_i64;
                for lot in queue.iter() {
                    if lot.buy_date_ist < *allotment_date_ist && lot.remaining_qty > 0 {
                        total_eligible_qty = total_eligible_qty
                            .checked_add(lot.remaining_qty)
                            .ok_or(TaxMathError::Overflow)?;
                        sample_broker = lot.origin_broker_id;
                        sample_fill = lot.origin_fill_id;
                        max_seq = max_seq.max(lot.fill_seq);
                    }
                }
                if total_eligible_qty <= 0 {
                    return Ok(0);
                }
                // Statutory Indian rule: bonus shares are integer floor(eligible * bonus_num / held_den),
                // cost = 0 Paise, buy_date_ist = allotment_date_ist (original lot cost unchanged!).
                let bonus_qty = i64::try_from(
                    (i128::from(total_eligible_qty) * i128::from(*bonus_num))
                        / i128::from(*held_den),
                )
                .map_err(|_| TaxMathError::Overflow)?;
                if bonus_qty <= 0 {
                    return Ok(0);
                }
                self.disposal_seq = self.disposal_seq.saturating_add(1);
                let allotment_ts = allotment_date_ist
                    .and_hms_opt(0, 0, 0)
                    .map_or(0, |dt| dt.and_utc().timestamp());
                queue.push_back(FifoLot {
                    lot_id: Uuid::from_u128(
                        0x0195_B005_0000_7000_8000_0000_0000_0000 | self.disposal_seq,
                    ),
                    pan_entity_id,
                    isin: isin.to_owned(),
                    origin_fill_id: sample_fill,
                    origin_broker_id: sample_broker,
                    buy_date_ist: *allotment_date_ist,
                    buy_ts_utc_secs: allotment_ts,
                    fill_seq: max_seq + 1,
                    original_qty: bonus_qty,
                    remaining_qty: bonus_qty,
                    remaining_cost_paise: 0,
                    adjusted_unit_cost_1e4: 0,
                    fmv_2018_01_31_1e4: None,
                    corp_action_lineage: vec![format!(
                        "BONUS {bonus_num}:{held_den} @{allotment_date_ist}"
                    )],
                });
                Ok(1)
            }
            TaxCorporateAction::Demerger {
                resulting_isin,
                demerged_cost_bps,
                ratio_num,
                ratio_den,
                ex_date_ist,
            } => {
                if !is_valid_indian_isin(resulting_isin) {
                    return Err(FifoError::InvalidIsin(Some(resulting_isin.clone())));
                }
                if *ratio_num <= 0 || *ratio_den <= 0 {
                    return Err(FifoError::InvalidCorpAction(format!(
                        "demerger ratio must be positive: {ratio_num}/{ratio_den}"
                    )));
                }
                let mut new_resulting_lots = Vec::new();
                if let Some(queue) = self.lots.get_mut(&(pan_entity_id, isin.to_owned())) {
                    for lot in queue.iter_mut() {
                        if lot.buy_date_ist >= *ex_date_ist || lot.remaining_qty <= 0 {
                            continue;
                        }
                        let (parent_cost, resulting_cost) =
                            split_demerger_cost(lot.remaining_cost_paise, *demerged_cost_bps)?;
                        let resulting_qty = round_half_even_i128(
                            i128::from(lot.remaining_qty) * i128::from(*ratio_num),
                            i128::from(*ratio_den),
                        )?;
                        if resulting_qty <= 0 {
                            return Err(FifoError::InvalidCorpAction(
                                "demerger yielded non-positive resulting qty".to_owned(),
                            ));
                        }
                        lot.remaining_cost_paise = parent_cost;
                        lot.adjusted_unit_cost_1e4 =
                            unit_price_1e4_from_cost_paise(parent_cost, lot.remaining_qty)?;
                        lot.corp_action_lineage.push(format!(
                            "DEMERGER -> {resulting_isin} ({demerged_cost_bps} bps) @{ex_date_ist}"
                        ));

                        let resulting_fmv = if let Some(fmv) = lot.fmv_2018_01_31_1e4 {
                            let res_fmv = round_half_even_i128(
                                i128::from(fmv) * i128::from(*demerged_cost_bps),
                                10_000,
                            )?;
                            lot.fmv_2018_01_31_1e4 = Some(fmv - res_fmv);
                            Some(res_fmv)
                        } else {
                            None
                        };

                        self.disposal_seq = self.disposal_seq.saturating_add(1);
                        let mut lineage = lot.corp_action_lineage.clone();
                        lineage.push(format!(
                            "DEMERGED_FROM {isin} ({demerged_cost_bps} bps) @{ex_date_ist}"
                        ));
                        new_resulting_lots.push(FifoLot {
                            lot_id: Uuid::from_u128(
                                0x0195_DE00_0000_7000_8000_0000_0000_0000 | self.disposal_seq,
                            ),
                            pan_entity_id,
                            isin: resulting_isin.clone(),
                            origin_fill_id: lot.origin_fill_id,
                            origin_broker_id: lot.origin_broker_id,
                            // Sec 47(vid): original acquisition date preserved!
                            buy_date_ist: lot.buy_date_ist,
                            buy_ts_utc_secs: lot.buy_ts_utc_secs,
                            fill_seq: lot.fill_seq,
                            original_qty: resulting_qty,
                            remaining_qty: resulting_qty,
                            remaining_cost_paise: resulting_cost,
                            adjusted_unit_cost_1e4: unit_price_1e4_from_cost_paise(
                                resulting_cost,
                                resulting_qty,
                            )?,
                            fmv_2018_01_31_1e4: resulting_fmv,
                            corp_action_lineage: lineage,
                        });
                    }
                }
                let touched = new_resulting_lots.len();
                let target_q = self
                    .lots
                    .entry((pan_entity_id, resulting_isin.clone()))
                    .or_default();
                for lot in new_resulting_lots {
                    target_q.push_back(lot);
                }
                Ok(touched)
            }
            TaxCorporateAction::Merger {
                target_isin,
                ratio_num,
                ratio_den,
                ex_date_ist,
            } => {
                if !is_valid_indian_isin(target_isin) {
                    return Err(FifoError::InvalidIsin(Some(target_isin.clone())));
                }
                if *ratio_num <= 0 || *ratio_den <= 0 {
                    return Err(FifoError::InvalidCorpAction(format!(
                        "merger ratio must be positive: {ratio_num}/{ratio_den}"
                    )));
                }
                let Some(mut source_q) = self.lots.remove(&(pan_entity_id, isin.to_owned())) else {
                    return Ok(0);
                };
                let mut migrated = Vec::new();
                let mut kept = VecDeque::new();
                while let Some(mut lot) = source_q.pop_front() {
                    if lot.buy_date_ist >= *ex_date_ist || lot.remaining_qty <= 0 {
                        kept.push_back(lot);
                        continue;
                    }
                    let new_qty = round_half_even_i128(
                        i128::from(lot.remaining_qty) * i128::from(*ratio_num),
                        i128::from(*ratio_den),
                    )?;
                    if new_qty <= 0 {
                        return Err(FifoError::InvalidCorpAction(
                            "merger yielded non-positive qty".to_owned(),
                        ));
                    }
                    lot.isin.clone_from(target_isin);
                    lot.remaining_qty = new_qty;
                    lot.adjusted_unit_cost_1e4 = unit_price_1e4_from_cost_paise(
                        lot.remaining_cost_paise,
                        lot.remaining_qty,
                    )?;
                    if let Some(fmv) = lot.fmv_2018_01_31_1e4 {
                        lot.fmv_2018_01_31_1e4 = Some(round_half_even_i128(
                            i128::from(fmv) * i128::from(*ratio_den),
                            i128::from(*ratio_num),
                        )?);
                    }
                    lot.corp_action_lineage.push(format!(
                        "MERGER {isin}->{target_isin} {ratio_num}:{ratio_den} @{ex_date_ist}"
                    ));
                    migrated.push(lot);
                }
                if !kept.is_empty() {
                    self.lots.insert((pan_entity_id, isin.to_owned()), kept);
                }
                let count = migrated.len();
                let target_q = self
                    .lots
                    .entry((pan_entity_id, target_isin.clone()))
                    .or_default();
                for lot in migrated {
                    let pos = target_q.partition_point(|e| {
                        (e.buy_ts_utc_secs, e.fill_seq) <= (lot.buy_ts_utc_secs, lot.fill_seq)
                    });
                    target_q.insert(pos, lot);
                }
                Ok(count)
            }
            TaxCorporateAction::SymbolRename {
                new_isin,
                ex_date_ist,
                note,
            } => {
                if !is_valid_indian_isin(new_isin) {
                    return Err(FifoError::InvalidIsin(Some(new_isin.clone())));
                }
                if new_isin == isin {
                    let Some(q) = self.lots.get_mut(&(pan_entity_id, isin.to_owned())) else {
                        return Ok(0);
                    };
                    for lot in q.iter_mut() {
                        lot.corp_action_lineage
                            .push(format!("RENAME {note} @{ex_date_ist}"));
                    }
                    return Ok(q.len());
                }
                let Some(mut src_q) = self.lots.remove(&(pan_entity_id, isin.to_owned())) else {
                    return Ok(0);
                };
                let count = src_q.len();
                let dst_q = self
                    .lots
                    .entry((pan_entity_id, new_isin.clone()))
                    .or_default();
                while let Some(mut lot) = src_q.pop_front() {
                    lot.isin.clone_from(new_isin);
                    lot.corp_action_lineage
                        .push(format!("RENAME {note} @{ex_date_ist}"));
                    dst_q.push_back(lot);
                }
                Ok(count)
            }
        }
    }

    /// Returns total open quantity for `(pan_entity_id, isin)`.
    #[must_use]
    pub fn open_qty(&self, pan_entity_id: Uuid, isin: &str) -> i64 {
        self.lots
            .get(&(pan_entity_id, isin.to_owned()))
            .map_or(0, |q| q.iter().map(|l| l.remaining_qty).sum())
    }

    /// Returns exact total remaining cost basis in paise for `(pan_entity_id, isin)`.
    #[must_use]
    pub fn open_cost_paise(&self, pan_entity_id: Uuid, isin: &str) -> i64 {
        self.lots
            .get(&(pan_entity_id, isin.to_owned()))
            .map_or(0, |q| q.iter().map(|l| l.remaining_cost_paise).sum())
    }

    /// Returns a snapshot of all open FIFO lots for `(pan_entity_id, isin)`.
    #[must_use]
    pub fn open_lots(&self, pan_entity_id: Uuid, isin: &str) -> Vec<FifoLot> {
        self.lots
            .get(&(pan_entity_id, isin.to_owned()))
            .map_or_else(Vec::new, |q| q.iter().cloned().collect())
    }

    /// Returns all open lots across every ISIN belonging strictly to `pan_entity_id`.
    #[must_use]
    pub fn all_open_lots_for_entity(&self, pan_entity_id: Uuid) -> Vec<FifoLot> {
        let mut out = Vec::new();
        for ((entity, _), q) in &self.lots {
            if *entity == pan_entity_id {
                out.extend(q.iter().cloned());
            }
        }
        out
    }
}
