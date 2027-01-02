# C02 Sub-Spec — OMS 11-State FSM, L5 Simulator & STP Proofs

[Home](../../README.md) | [Parent Spec](../components/C02_oms_l5_simulator.md) | [Architecture](../../ARCHITECTURE.md) | [Glossary](../../GLOSSARY.md)

| Metadata | Value |
|---|---|
| **Parent Component** | [C02 — TrueFill OMS & Self-Calibrating L5 Simulator](../components/C02_oms_l5_simulator.md) \| Coupled: [C03/C16 Pre-Market Risk, MIS Short Margins & Top-20 Allocator](C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) |
| **Implementation Plans & Beads** | [P2 — C02 OMS, C03 RMS & C16 Policy](../../implementation_plan/phase2/P2_f1_c02_oms_and_l5_sim.md) (`tf-p2-f1`) \| [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Scope** | 11-state FSM formal proofs, bijective 22↔18 char order-ID codec, worked L5 simulator & calibration math, SEBI STP Cancel-Before-Net & virtual netting conservation proofs |
| **Target Crates** | `crates/tf-oms` (`fsm.rs`, `id.rs`, `stp.rs`, `simulator/{book_walk,queue,rtt_queue,calibrate}.rs`) |
| **North Star** | Zero duplicate orders, zero SEBI wash trades, and `< 15%` median slippage error protecting consistent net profitability |

---

## 1. Formal Proofs for the 11-State Order FSM & Orthogonal `InflightOp`

### 1.1 State Partial Order & Orthogonal `InflightOp` Decomposition
`crates/tf-oms/src/fsm.rs` models every order as a product state $(s,\; f_{\text{qty}},\; \text{op})$ where:
- $s \in \text{OrderState} = \{\text{Created}(0), \text{RiskChecked}(1), \text{PendingApproval}(2), \text{Submitted}(3), \text{Ambiguous}(4), \text{Acked}(5), \text{PartiallyFilled}(6), \text{Filled}(7), \text{Cancelled}(8), \text{Rejected}(9), \text{Expired}(10)\}$.
- $f_{\text{qty}} \in [0, \text{qty}]$ is cumulative filled quantity (`f_qty % lot_size == 0`).
- $\text{op} \in \text{Option<InflightOp>} = \{\text{None},\; \text{PendingModify}\{\text{new\_limit}, \text{new\_qty}, \text{req\_ts\_ns}\},\; \text{PendingCancel}\{\text{req\_ts\_ns}\}\}$, valid ONLY when $s \in \{\text{Acked}, \text{PartiallyFilled}\}$.

Define the topological rank function $\rho: \text{OrderState} \to \{0..7\}$:
- $\rho(\text{Created}) = 0$, $\rho(\text{RiskChecked}) = 1$, $\rho(\text{PendingApproval}) = 2$, $\rho(\text{Submitted}) = 3$, $\rho(\text{Ambiguous}) = 4$, $\rho(\text{Acked}) = 5$, $\rho(\text{PartiallyFilled}) = 6$, and $\rho(\text{Filled}) = \rho(\text{Cancelled}) = \rho(\text{Rejected}) = \rho(\text{Expired}) = 7$ (all four terminal absorbing states share rank `7`).

### 1.2 Complete 11-State Formal Transition Proof Table
| From State (`rank`) | Input Event | Guard Predicate | To State (`rank'`) | Rank Delta $\Delta\rho$ | Orthogonal `inflight_op` Effect | Proof Obligation Preserved |
|---|---|---|---|---|---|---|
| `Created (0)` | `GatesPassed` | C19, C16, C03, C18 pass | `RiskChecked (1)` | `+1` | `None -> None` | `reserved_margin >= 0`, `f_qty == 0` |
| `Created (0)` | `GateFailed` | Any hard gate rejects | `Rejected (7)` | `+7` | `None -> None` | Terminal; `reserved_margin == 0` |
| `RiskChecked (1)` | `RequiresApproval` | `SEMI_AUTO` or `notional > cap` | `PendingApproval (2)` | `+1` | `None -> None` | TTL timer armed; `broker_id == None` |
| `RiskChecked (1)` | `AutoDispatch` | Auto eligible & WAL synced | `Submitted (3)` | `+2` | `None -> None` | WAL persisted before C01 socket write |
| `PendingApproval (2)` | `OperatorApproved` | `now <= deadline` & fresh collar | `Submitted (3)` | `+1` | `None -> None` | Re-verified C03/C16/C18/C19 & WAL |
| `PendingApproval (2)` | `OperatorRejected` | Operator clicks Reject | `Cancelled (7)` | `+5` | `None -> None` | Terminal; margin released (`0`) |
| `PendingApproval (2)` | `ApprovalTimedOut` | `now > deadline` | `Expired (7)` | `+5` | `None -> None` | Terminal; margin released (`0`) |
| `Submitted (3)` | `TransportTimeout` | C01 EOF / HTTP 504 | `Ambiguous (4)` | `+1` | `None -> None` | Retries frozen; recon poll scheduled |
| `Submitted (3)` | `BrokerAck(bid)` | Valid `broker_order_id` | `Acked (5)` | `+2` | `None -> None` | `broker_order_id == Some(bid)` |
| `Submitted (3)` | `BrokerReject` | Broker/exchange reject | `Rejected (7)` | `+4` | `None -> None` | Terminal; margin released (`0`) |
| `Submitted (3)` | `Fill(fid, dq)` | `fid` unseen & `0 < dq < qty` | `PartiallyFilled (6)` | `+3` | `None -> None` | Monotonic skip; `f_qty' = dq` |
| `Submitted (3)` | `Fill(fid, dq)` | `fid` unseen & `dq == qty` | `Filled (7)` | `+4` | `None -> None` | Monotonic skip; `f_qty' == qty` |
| `Ambiguous (4)` | `ReconOpen(bid)` | Found OPEN in `order_book` | `Acked (5)` | `+1` | `None -> None` | `broker_order_id == Some(bid)` |
| `Ambiguous (4)` | `ReconPartial(f)` | Found PARTIAL in `trade_book` | `PartiallyFilled (6)` | `+2` | `None -> None` | Reconciled fills deduped by `fid` |
| `Ambiguous (4)` | `ReconFilled(f)` | Found COMPLETE in `trade_book` | `Filled (7)` | `+3` | `None -> None` | Terminal; exact `f_qty == qty` |
| `Ambiguous (4)` | `ReconCancelled` | Found CANCELLED | `Cancelled (7)` | `+3` | `None -> None` | Terminal; unused margin released |
| `Ambiguous (4)` | `ReconAbsentOrRej` | Absent `3×` in `order+trade_book` | `Rejected (7)` | `+3` | `None -> None` | Terminal; zero blind retry proved |
| `Acked (5)` | `ModifyReq / CancelReq` | `inflight_op.is_none()` | `Acked (5)` | `0` | `None -> Some(op)` | Orthogonal latch; working order intact |
| `Acked (5)` | `ModifyAck` | `PendingModify` active | `Acked (5)` | `0` | `Some -> None` | Atomic update of `(limit_price, qty)` |
| `Acked (5)` | `ModifyReject` | `PendingModify` active | `Acked (5)` | `0` | `Some -> None` | Old `(limit_price, qty)` preserved intact |
| `Acked (5)` | `Fill(fid, dq)` | `fid` unseen & `dq < qty` | `PartiallyFilled (6)` | `+1` | Preserved unless `qty` hit | `0 < f_qty' < qty` |
| `Acked (5)` | `Fill(fid, dq)` | `fid` unseen & `dq == qty` | `Filled (7)` | `+2` | `Any -> None` | Terminal; `f_qty' == qty` |
| `Acked (5)` | `CancelAck` | Broker confirms cancel | `Cancelled (7)` | `+2` | `Any -> None` | Terminal; margin released (`0`) |
| `Acked (5)` | `SessionOrIocExpire` | IOC/DAY session close | `Expired (7)` | `+2` | `Any -> None` | Terminal; margin released (`0`) |
| `PartiallyFilled (6)` | `Fill(fid, dq)` | `fid` unseen & `f_qty + dq < qty` | `PartiallyFilled (6)` | `0` (`f_qty` ↑) | Preserved | Strictly monotone `f_qty' > f_qty` |
| `PartiallyFilled (6)` | `Fill(fid, dq)` | `fid` unseen & `f_qty + dq == qty` | `Filled (7)` | `+1` | `Any -> None` | Terminal; `f_qty' == qty` |
| `PartiallyFilled (6)` | `ModifyAck / Reject` | `PendingModify` active | `PartiallyFilled (6)` | `0` | `Some -> None` | Reject preserves working remainder |
| `PartiallyFilled (6)` | `CancelAck / Expire` | Remainder closed | `Cancelled/Expired (7)` | `+1` | `Any -> None` | Terminal; filled lots retained intact |

### 1.3 Formal Theorems: Zero Backward Transitions & Zero Duplicate Fills
- **Theorem 1 (Strict Acyclicity & Zero Backward Transitions):** Define lexicographic potential $\Phi(s, f_{\text{qty}}, \text{op}) = (\rho(s),\; f_{\text{qty}})$. Across all `28` valid transitions in Section 1.2, every state-changing transition strictly increases $\rho(s)$ ($\Delta\rho \ge 1$), and every fill self-loop on `PartiallyFilled` strictly increases $f_{\text{qty}}$ by $\ge \text{lot\_size} > 0$. Terminal states (`rank = 7`) have zero outgoing transitions. Every event proposing $\rho(s') < \rho(s)$ (for example, late `BrokerAck` arriving when $s = \text{Filled}$) is classified as stale: if it is a known earlier WS/REST echo of a progressed order, it is dropped idempotently (`tf_oms_stale_event_dropped_total += 1`); otherwise it returns `Err(OmsError::IllegalTransition)` and fires C12 `P1`. Therefore no execution path can ever transition backward or cycle infinitely. $\blacksquare$
- **Theorem 2 (Zero Duplicate Fills Under Arbitrary Shuffled WS + REST Delivery):** Let $\mathcal{F} \subseteq \text{Mode} \times \text{Account} \times \text{BrokerFillId}$ be the set of persisted fill keys (enforced in-memory by `FxHashSet<BrokerFillId>` on `OrderRecord` and durably by PostgreSQL `UNIQUE (mode, broker_account_id, broker_fill_id)` on `oms_fills`). Consider any permutation $\pi$ of an arbitrary sequence of broker WebSocket messages and 20-second C01 REST `trade_book` replays containing duplicates and out-of-order `Ack`/`PartialFill`/`Fill` frames:
  1. Every duplicate delivery of `fid` satisfies `fid in F` and is a mathematical no-op (`f_qty' = f_qty`, `vpos' = vpos`, `charges' = charges`).
  2. Because `Submitted -> PartiallyFilled` and `Submitted -> Filled` monotonic skips are allowed, receiving `Fill` before `Ack` updates $f_{\text{qty}}$ once, and the delayed `Ack` hits `rank(Acked) = 5 < rank(s)` and is dropped idempotently.
  3. Because addition of unique fill quantities $\sum_{e \in \mathcal{F}} dq_e$ and value-weighted sums $\sum_{e \in \mathcal{F}} (dq_e \cdot p_e)$ are commutative and associative over integers (`i128`), final `(filled_qty, avg_fill_price, vpos)` is strictly invariant to message arrival order. $\blacksquare$

---

## 2. Bijective `client_order_id` ↔ `broker_tag` Codec Proof & Collision Bounds

### 2.1 Exact Wire Formats & Broker Tag Cap Compatibility
Indian brokers impose narrow character limits on client tags echoed in `order_book()` (Zerodha `20`, Dhan `25`/`30`, Fyers `30` alphanumeric-only). TrueFill defines two fixed-width representations:
- **Canonical `client_order_id` (`[u8; 22]`):** `TF-{mode_1}-{epoch_day_5}-{shard_2}-{seq_8}` (e.g., `TF-L-20456-01-00000042`).
- **Wire `broker_tag` (`[u8; 18]`):** `TF{mode_1}{epoch_day_5}{shard_2}{seq_8}` (e.g., `TFL204560100000042`, strictly `18 <= 20` ASCII alphanumeric `[A-Z0-9]`).

| Field | Offset in `client_order_id` (22 B) | Offset in `broker_tag` (18 B) | Domain & Alphabet | Cardinality |
|---|---|---|---|---|
| Prefix `"TF"` | `0..2` (`"TF"`) | `0..2` (`"TF"`) | Constant ASCII `"TF"` | `1` |
| `mode_1` | `3` (after `'-'` at `2`) | `2` | `{'L','P','B','O'}` (`Live\|Paper\|Backtest\|Optimize`) | `4` |
| `epoch_day_5` | `5..10` (after `'-'` at `4`) | `3..8` | Zero-padded `unix_secs / 86_400` (`00000..99999`) | `100_000` (`273.79 yr`: 1970–2243) |
| `shard_2` | `11..13` (after `'-'` at `10`) | `8..10` | Zero-padded C09 shard ID (`00..99`) | `100` |
| `seq_8` | `14..22` (after `'-'` at `13`) | `10..18` | Zero-padded monotonic sequence (`00000001..99999999`) | `99_999_999` / day / shard |

### 2.2 Bijection Proof & Zero-Collision Bound
Define $\phi: \mathcal{D}_{22} \to \mathcal{D}_{18}$ by stripping bytes at indices $\{2, 4, 10, 13\}$ (all guaranteed `b'-'`), and $\psi: \mathcal{D}_{18} \to \mathcal{D}_{22}$ by inserting `b'-'` before indices $\{2, 3, 8, 10\}$ of `broker_tag`.
1. **Left Inverse ($\psi(\phi(c)) = c$):** Every $c \in \mathcal{D}_{22}$ has fixed hyphen delimiters at $\{2, 4, 10, 13\}$; removing and reinserting `b'-'` at those exact positions reconstructs $c$ byte-for-byte. Hence $\phi$ is **injective**.
2. **Right Inverse ($\phi(\psi(t)) = t$):** Every $t \in \mathcal{D}_{18}$ matches `^TF[LPBO][0-9]{15}$`; inserting four hyphens and stripping them reconstructs $t$ byte-for-byte. Hence $\phi$ is **surjective**.
3. **Zero Collision Bound ($P_{\text{coll}} = 0$):** Because $\phi$ is a deterministic structured bijection rather than a truncated hash, the probability of two distinct orders colliding is **strictly zero** ($P_{\text{coll}} = 0$) across the entire domain size $|\mathcal{D}_{18}| = 4 \times 10^5 \times 10^2 \times (10^8 - 1) \approx 4.0 \times 10^{15}$. On crash restart, C02 restores `seq_8 = max(persisted_seq_8, broker_today_max_seq) + 1`, and reaching `seq_8 == 99_999_999` triggers C19 `HALT_NEW_ENTRIES` before wrap-around is possible. $\blacksquare$

### 2.3 Zero-Allocation Rust Codec & Broker Header Matrix
```rust
/// Zero-allocation bijective projection: 22-byte client_order_id <-> 18-byte broker_tag.
/// Invariant: decode_broker_tag(&encode_broker_tag(&cid)?) == Ok(cid).
pub fn encode_broker_tag(cid: &[u8; 22]) -> Result<[u8; 18], CodecError> {
    if &cid[0..2] != b"TF" || cid[2] != b'-' || cid[4] != b'-' || cid[10] != b'-' || cid[13] != b'-' {
        return Err(CodecError::MalformedClientOrderId);
    }
    if !matches!(cid[3], b'L' | b'P' | b'B' | b'O') { return Err(CodecError::InvalidMode); }
    let mut tag = [0u8; 18];
    tag[0..2].copy_from_slice(&cid[0..2]);   // "TF"
    tag[2] = cid[3];                         // mode_1
    tag[3..8].copy_from_slice(&cid[5..10]);  // epoch_day_5
    tag[8..10].copy_from_slice(&cid[11..13]);// shard_2
    tag[10..18].copy_from_slice(&cid[14..22]);// seq_8
    if !tag[3..18].iter().all(u8::is_ascii_digit) { return Err(CodecError::NonDigitPayload); }
    Ok(tag)
}

pub fn decode_broker_tag(tag: &[u8; 18]) -> Result<[u8; 22], CodecError> {
    if &tag[0..2] != b"TF" || !matches!(tag[2], b'L' | b'P' | b'B' | b'O')
        || !tag[3..18].iter().all(u8::is_ascii_digit) {
        return Err(CodecError::MalformedBrokerTag);
    }
    let mut cid = [b'-'; 22];
    cid[0..2].copy_from_slice(&tag[0..2]);
    cid[3] = tag[2];
    cid[5..10].copy_from_slice(&tag[3..8]);
    cid[11..13].copy_from_slice(&tag[8..10]);
    cid[14..22].copy_from_slice(&tag[10..18]);
    Ok(cid)
}
```

| Broker (`BrokerId`) | Wire Tag Field | Broker Max Len | Alphabet Allowed | Fits 18-Char `broker_tag`? | Startup Check (`PRE-C02-01`) |
|---|---|---|---|---|---|
| **Dhan (`1`)** | `correlationId` | `30` (REST `25` legacy) | ASCII alphanumeric | Yes (`18 <= 25`) | `supports_client_tag == true` |
| **Zerodha (`2`)** | `tag` | `20` | ASCII alphanumeric | Yes (`18 <= 20`) | `supports_client_tag == true` |
| **Fyers (`3`)** | `orderTag` | `30` | Strictly `[A-Za-z0-9]` | Yes (zero hyphens!) | `supports_client_tag == true` |

---

## 3. Smart Execution Primitives: Formal Safety Proofs (`FR-C02-03`)

### 3.1 `PlaceSmartOrder`, `SplitOrder` & `OptionsOrder` Integer Proofs
1. **`PlaceSmartOrder` Anti-Overshoot Proof:** Define `effective_qty = filled_net_qty + working_net_qty` where `working_net_qty = sum(sign(o.side) * (o.qty - o.filled_qty))` over active orders (`Submitted|Ambiguous|Acked|PartiallyFilled`). Let `delta = target_net_qty - effective_qty`. If `delta == 0`, return `NoOp`. Whenever any working order opposes `delta` or causes `|filled + working| > |target|`, C02 cancels conflicting working orders FIRST, awaits `Cancelled` confirmation, recomputes `delta = target_net_qty - filled_net_qty`, enforces `abs(delta) % lot_size == 0`, and emits one net order. Because no new order dispatches while opposing working qty remains active, worst-case position strictly satisfies `min(old, target) <= net_pos <= max(old, target)`.
2. **`SplitOrder` Freeze-Qty Slicing & OPS Pacing Proof:** Given NIFTY option order `total_qty = 5_400`, C10 `lot = 75`, `freeze = 1_800`, Zerodha `broker_ops_cap = 10/s`, `oms.split.min_pace_ms = 120`, `oms.split.safety_margin_ms = 20`:
   - `max_slice = (min(1_800, u32::MAX) / 75) * 75 = 1_800`
   - Slice count `K = ceil(5_400 / 1_800) = 3` slices of `[1_800, 1_800, 1_800]` (every slice strictly `<= freeze` and divisible by `75`).
   - Inter-slice pace: `pace_ms = max(120, ceil(1000 / 10) + 20) = max(120, 120) = 120 ms` (peak burst `8.33/s < 10/s`, leaving `20%` C01 emergency OPS headroom untouched). If slice `1` rejects with `InsufficientMargin` or `CircuitLocked`, slice `2` aborts immediately.
3. **`OptionsOrder` Exact Integer Half-Up Strike Rounding (`1e-4` INR):**
   `atm_strike = ((ref_px.0 + strike_step.0 / 2) / strike_step.0) * strike_step.0`

| Underlying | `strike_step` (`1e-4`) | `ref_px` (`FUT_MID`) | Exact `atm_strike` | `CE OTM(2)` | `CE ITM(1)` | `PE OTM(2)` | `PE ITM(1)` |
|---|---|---|---|---|---|---|---|
| **NIFTY** | `500_000` (`₹50`) | `245_250_000` (`₹24,525.00`) | `245_500_000` (`24550`, half-up!) | `24650 CE` | `24500 CE` | `24450 PE` | `24600 PE` |
| **BANKNIFTY** | `1_000_000` (`₹100`) | `518_499_900` (`₹51,849.99`) | `518_000_000` (`51800`) | `52000 CE` | `51700 CE` | `51600 PE` | `51900 PE` |
| **SENSEX** | `1_000_000` (`₹100`) | `802_500_000` (`₹80,250.00`) | `803_000_000` (`80300`, half-up!) | `80500 CE` | `80200 CE` | `80100 PE` | `80400 PE` |

### 3.2 `HedgeFirstBasket` Proportional Floor-Scaling Proof (Zero Naked Excess)
**Worked Example (5-Lot NIFTY Iron Condor, `lot_size = 75`, `requested_qty = 375` per leg):**
- **Tier 1 (Long Hedges):** `BUY 375` `25500 CE` fills `375/375` (`100%`), `BUY 375` `23500 PE` fills `150/375` (`40%`) when `oms.hedge.confirm_timeout_ms = 3_000 ms` fires.
- Cancel unfilled `225` qty on `23500 PE`. Compute exact rational minimum hedge ratio:
  $$\frac{r_{\text{num}}}{r_{\text{den}}} = \min\left(\frac{375}{375},\; \frac{150}{375}\right) = \frac{150}{375} = \frac{2}{5}$$
- **Tier 2 (Short Legs, strictly integer floor — NEVER round up):**
  `scaled_lots = (L_s * r_num) / r_den = (5 * 2) / 5 = 2` lots (`scaled_qty = 2 * 75 = 150` qty on both `25000 CE` and `24000 PE`).
- **Zero-Naked Proof:** Because `floor(L_s * (filled_h / req_h)) <= L_s * (filled_h / req_h)` for every hedge $h \in \text{Tier 1}$, the ratio of short lots to protective hedge lots NEVER exceeds the intended `1:1` hedge ratio (`150 short <= 150 long PE` and `150 short <= 375 long CE`). On `CloseAll` / basket unwind, C02 reverses the order: close Tier 2 short legs (`BUY`-to-close) FIRST, await confirmation, then close Tier 1 hedges scaled by exact integer floor of closed short ratio. $\blacksquare$

---

## 4. TrueFill L5 Matching Simulator: Complete Mathematical Walkthrough

### 4.1 Simulator Execution Pipeline & Seeded RTT Min-Heap
```mermaid
flowchart LR
  CMD["Order Command\n(Submit / Modify / Cancel)"] --> RTT["Seeded RTT Min-Heap\nKey: (arrival_ts_ns, seq_id)\nFIXED or EMPIRICAL_HISTOGRAM"]
  RTT -->|"tick.exchange_ts_ns >= arrival_ts_ns"| GRD["Exchange & Circuit Guard\n(C10 tick/lot/freeze;\nasks[0].qty==0 blocks BUY)"]
  GRD -->|"Invalid"| REJ["Sim Reject / Resting Wait\n(0 Phantom Fills)"]
  GRD -->|"Market / Aggressive Limit"| WALK["L5 Book Walk (Levels 0..4)\navail_i = floor_lot(qty_i * alpha_liq)"]
  WALK -->|"rem_qty > 0 on MARKET"| OVF["Convex Overflow Impact\nslip = base + k*(ovf/avg_l5)^gamma\nFlag: OVERFLOW_L5_EST"]
  GRD -->|"Passive Limit"| QMOD["Passive Queue Model (q_ahead)\nTrade Depletion + p_cancel_ahead\nPrice-Through Immediate Fill"]
  WALK --> FILL["Deterministic SimFill\n-> C03 Fees & C08 Ledger"]
  OVF --> FILL
  QMOD --> FILL
  FILL -. "Sat 06:00 IST (28d Live Window)" .-> CAL["Weekly Huber Self-Calibration\nBounds + 25% Max Step Cap\n-> PENDING_REVIEW Version"]

  classDef data fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef kern fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef synth fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef risk fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef neutral fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class CMD,RTT data
  class GRD warn
  class REJ risk
  class WALK,OVF,QMOD synth
  class FILL kern
  class CAL neutral
```

**Deterministic RTT Min-Heap:** Every command submitted at `submit_ts_ns` computes `arrival_ts_ns = submit_ts_ns + sampled_rtt_ns` (minimum `1 ms = 1_000_000 ns`; `0 ms` is forbidden by `oms.sim.fixed_rtt_ms` range `[1..2000]`). In `EMPIRICAL_HISTOGRAM` mode, `sampled_rtt_ns` draws $u \sim \mathcal{U}[0, 1)$ from C09's seeded `ChaCha8Rng` and linearly interpolates the frozen C01 broker RTT empirical CDF (`[5 ms .. 2000 ms]`). Commands pop from the min-heap keyed by `(arrival_ts_ns, seq_id)` strictly before matching ticks with `tick.exchange_ts_ns >= arrival_ts_ns`, proving zero look-ahead.

### 4.2 Worked Example A — Aggressive `BUY MARKET` Walking All 5 Ask Levels + Convex Overflow
**Contract:** Thin OTM option `NSE:NIFTY:FNO:20261231:252000000:CE`, `lot_size = 75`, `tick_size = 500` (`₹0.05`), `upper_circuit = 1_500_000` (`₹150.00`).
**Signal Snapshot at `arrival_ts_ns`:** `best_bid = ₹41.80` (`418_000`), `best_ask = ₹42.00` (`420_000`), `l5_mid_at_sig = ₹41.90` (`419_000`).
**Calibration Parameters:** `alpha_liq = 0.85`, `base_bps = 5.0`, `k = 12.0`, `gamma = 1.5`, `max_overflow_slippage_bps = 500.0`.
**Candidate Order:** `BUY MARKET`, `qty = 1_200` (`16` lots).

| Ask Level `i` | Displayed `ask_px` (`Price`) | Displayed `qty` | Scaled `floor(qty * 0.85)` | Lot-Aligned `avail_i` (`mult 75`) | Filled `take_i` | Remaining `rem_qty` | Level Notional (`₹`) |
|---|---|---|---|---|---|---|---|
| `0` | `₹42.00` (`420_000`) | `150` | `127` | `75` | `75` | `1_125` | `3,150.00` |
| `1` | `₹42.10` (`421_000`) | `225` | `191` | `150` | `150` | `975` | `6,315.00` |
| `2` | `₹42.25` (`422_500`) | `300` | `255` | `225` | `225` | `750` | `9,506.25` |
| `3` | `₹42.45` (`424_500`) | `225` | `191` | `150` | `150` | `600` | `6,367.50` |
| `4` | `₹42.70` (`427_000`) | `150` | `127` | `75` | `75` | `525` | `3,202.50` |
| **L5 Subtotal** | — | **`1_050`** | — | **`675`** | **`675`** | **`525`** | **`28,541.25`** |

**Convex Overflow Calculation (`remaining_qty = 525 > 0`):**
1. `avg_l5_qty = max(75, 150 + 225 + 300 + 225 + 150) = 1_050`
2. Ratio: `overflow_qty / avg_l5_qty = 525 / 1_050 = 0.50`
3. Convex slippage:
   $$\text{slippage\_bps} = \min\left(500.0,\; 5.0 + 12.0 \times (0.50)^{1.5}\right) = 5.0 + 12.0 \times 0.353553 = 9.2426\text{ bps}$$
4. Overflow price anchored at `ref_px = asks[4].price = ₹42.70`:
   - Raw: $42.70 \times (10{,}000 + 9.2426) / 10{,}000 = ₹42.739466$
   - `BUY` tick rounding (`round_up_tick`, clamped `<= upper_circuit`): **`₹42.75`** (`427_500`)
   - Overflow notional: $525 \times ₹42.75 = ₹22,443.75$; fill stamped with `FillFlags::OVERFLOW_L5_EST`.
5. **Aggregate Execution Summary & Implementation Shortfall (`IS_sim`):**
   - Total notional: `₹28,541.25 + ₹22,443.75 = ₹50,985.00`
   - Exact VWAP `avg_fill_price`: `50,985.00 / 1,200 = ₹42.4875` (`424_875`)
   - Implementation Shortfall vs `l5_mid_at_sig (₹41.90)`: **`+₹0.5875 / unit` = `70_500 paise` (`₹705.00`, `140.21 bps`)**.

### 4.3 Worked Example B — Passive `BUY LIMIT` Queue Depletion (`q_ahead`)
**Setup:** Resting `BUY LIMIT` for `150` qty (`2` lots) at `P_lim = ₹41.80` (`bids[0]`, displayed `qty = 300`). Calibration: `q_init_fraction = 1.0`, `trade_through_alpha = 1.0`, `p_cancel_ahead = 0.35`, `stochastic_queue = false`.
- **Arrival (`t_0`):** `q_ahead = floor(300 * 1.0) = 300` (strict back of queue).
- **Tick `t_1` (`ltp = ₹41.80`, `dV = 150`, `bids[0].qty` drops `300 -> 75`):**
  - `trade_dep = floor(150 * 1.0) = 150`
  - Non-trade depth drop: `d_depth = max(0, 300 - 75 - 150) = 75`
  - `cancel_dep = floor(75 * 0.35) = 26`
  - `q_ahead_new = max(0, 300 - 150 - 26) = 124` (0 fills yet; still `124` units ahead).
- **Tick `t_2` (`ltp = ₹41.80`, `dV = 225`, `bids[0].qty` steady at `75`):**
  - `trade_dep = 225`; excess beyond queue `excess = 225 - 124 = 101`.
  - Whole lot multiple filled: `fill_qty = floor(101 / 75) * 75 = 75` (`1` lot filled at exact `₹41.80`, `q_ahead = 0`, `remaining_qty = 75`).
- **Tick `t_3` (`asks[0].price = ₹41.75 < P_lim`, `asks[0].qty = 150` — Price-Through):**
  - Price-through condition triggers (`asks[0].price < P_lim`); remaining `75` qty fills immediately at `P_lim = ₹41.80` (passive limit never receives phantom price improvement beyond resting queue arrival unless crossing at arrival). Order transitions `PartiallyFilled -> Filled`.

### 4.4 Weekly Huber-Loss Self-Calibration, Hard Parameter Bounds & `25%` Step Cap
Every Saturday at `06:00 IST` via [C11](../components/C11_resumable_job_workflow_engine.md), `calibrate.rs` pulls trailing `28` trading days of live [C08](../components/C08_decision_ledger_post_exit_rl.md) fills (`>= 50` fills per `(exchange, segment, liquidity_bucket)`) and minimizes:

$$\mathcal{L}(\theta) = 0.60 \cdot H_{10\text{bps}}\!\bigl(\text{IS}_{\text{sim}}(\theta) - \text{IS}_{\text{live}}\bigr) + 0.25 \cdot H_{0.5}\!\bigl(\ln(1 + t_{\text{sim}}) - \ln(1 + t_{\text{live}})\bigr) + 0.15 \cdot (\text{pf}_{\text{sim}} - \text{pf}_{\text{live}})^2 + 0.05 \cdot \|\theta - \theta_{\text{prev}}\|_2^2$$

where Huber loss $H_\delta(r) = \frac{1}{2}r^2$ for $|r| \le \delta$ and $\delta(|r| - \frac{1}{2}\delta)$ for $|r| > \delta$, and $\theta = (\text{base\_bps}, k, \gamma, \alpha_{\text{liq}}, \text{trade\_through\_alpha}, p_{\text{cancel\_ahead}})$.

**Worked Step-Cap Clamping Example (Budget-Day Outlier Week):**
Suppose prior active `k_prev = 12.0` (`[1.0..150.0]`) and an extreme Budget-Day week yields unconstrained optimizer optimum `k_raw = 21.6` (`+80%` jump). Applying `oms.cal.max_step_pct = 25%`:
- Allowed weekly band: `[12.0 * 0.75, 12.0 * 1.25] = [9.0, 15.0]`
- Clamped candidate: `k_new = clamp(21.6, 9.0, 15.0) = 15.0`
- Saved into `oms_sim_calibration` with `status = 'PENDING_REVIEW'`. Active C04/C17 campaigns stay pinned to their immutable `calibration_version` (`RFC-C02-01`).

| Calibration Parameter | Default | Hard Valid Range | Weekly Max Step Cap | Role in Simulator |
|---|---|---|---|---|
| `base_bps` | `5.0` | `[0.5..50.0]` | `±25%` | Minimum overflow slippage floor past Level 4 |
| `k` | `12.0` | `[1.0..150.0]` | `±25%` | Convex overflow impact coefficient |
| `gamma` | `1.5` | `[1.0..2.5]` | `±25%` | Convexity exponent (`< 1.0` rejected at boot) |
| `alpha_liq` | `1.0` | `[0.40..1.00]` | `±25%` | Genuine fillable fraction of displayed L5 depth |
| `trade_through_alpha` | `1.0` | `[0.30..1.00]` | `±25%` | At-price volume share credited to `q_ahead` depletion |
| `p_cancel_ahead` | `0.35` | `[0.05..0.80]` | `±25%` | Non-trade depth drop share credited to ahead cancels |

### 4.5 Circuit-Lock Non-Fill & Server-Side Synthetic Order Tie-Breaker Proofs
1. **Circuit-Lock Zero-Phantom-Fill Proof (`EC-C02-05`):** When a contract hits NSE/BSE/MCX upper circuit, exchange ask depth vanishes (`asks[0].qty == 0`); at lower circuit, bid depth vanishes (`bids[0].qty == 0`). Because `book_walk.rs` checks `if side == Buy && tick.asks[0].qty == 0 { return NoFill }` BEFORE evaluating overflow slippage, `L5MatchingSimulator` never fabricates liquidity across a locked circuit. A `DAY` order stays `Acked` resting at circuit price; an `IOC` order cancels immediately with `0` filled lots.
2. **Server-Side Trailing SL & OCO Gap Tie-Breaker (`FR-C02-04`, `EC-C02-14`):**
   - For a Long position holding a Trailing Stop-Loss with `trail_step`: on each tick `watermark' = max(watermark, tick.bids[0].price)` and `trigger' = max(trigger, watermark' - trail_step)` (strictly monotone non-decreasing for Long; symmetric non-increasing for Short).
   - On trigger breach (`best_bid <= trigger` for Long exit), C02 emits an aggressive limit at `max(lower_circuit, trigger - limit_offset)` and atomically issues `CancelOrder` for the linked OCO target sibling.
   - **Gap Tie-Breaker Rule:** If a single gap tick crosses both `sl_trigger` and `target_trigger` simultaneously, C02 deterministically executes the **stop-loss leg** and cancels the profit target, ensuring backtests remain strictly conservative and live exits protect capital first.

---

## 5. SEBI STP Cancel-Before-Net (`RFC-C02-02`) & Virtual Netting Proofs

### 5.1 Concurrency Proof of Cancel-Before-Net Protocol
Suppose Strategy `A` owns a live resting broker order `R` (`SELL LIMIT 150 @ ₹142.50`, `NRML`) on `(acct_1, inst_k)`, and Strategy `B` emits a crossing candidate order `O` (`BUY LIMIT 225 @ ₹142.60`, `NRML`) on the same `(acct_1, inst_k)`.
- **Crossing Predicate:** `(O.side == Buy && O.eff_price >= R.eff_price)` (`1_426_000 >= 1_425_000` -> **TRUE**; market orders use `i64::MAX` for BUY and `0` for SELL).
- **Why Naive Immediate Netting Fails:** Booking a virtual transfer while `R` is still live on NSE allows NSE to fill `R` in the same millisecond, creating a `300`-qty position mismatch (`-150` real exchange fill + `-150` virtual transfer for Strategy A).
- **Cancel-Before-Net (`RFC-C02-02`) State Machine:** C02 parks `O` in `StpNettingPending`, computes `q_net_target = min(O.rem, R.rem) = 150`, and dispatches `CancelOrder(R)` (or `ModifyOrder(R, new_qty = R.rem - q_net_target)` when `R.rem > q_net_target`) to C01 FIRST. Only **four exhaustive broker outcomes** can return:

| Interleaving Case | Broker Reply for `R` | Exact Deterministic C02 Action | Resulting Broker vs Virtual Invariant |
|---|---|---|---|
| **Case 1: Clean Cancel / Reduce** | `CancelAck(R)` (`q_cancelled = 150`) | Lock `P_xfer = clamp(R.limit_price, best_bid, best_ask)`; book atomic double-entry virtual fill for `q_net = 150`; dispatch `q_ext = 225 - 150 = 75` externally to C01. | Zero wash trade; `sum(vpos) == broker_pos`; `0` double fills. |
| **Case 2: Partial Fill Before Cancel** | `PartialFill(R, 75)` then `CancelAck(R, rem=75)` | Book `R`'s real exchange fill (`75`) normally with C03 charges; net ONLY confirmed cancelled remainder `q_net = 75` virtually; dispatch `q_ext = 225 - 75 = 150` externally. | Exchange fill + virtual transfer sum to exact `150` for Strategy A; `0` race loss. |
| **Case 3: Full Fill Race** | `Fill(R, 150)` + `CancelReject(AlreadyFilled)` | Book `R`'s real exchange fill (`150`); abort virtual netting (`q_net = 0`); release `O` (`225`) cleanly to C01 because `R` is no longer resting on the exchange. | Zero self-trade (since `R` already left book); zero double fill. |
| **Case 4: Product Mismatch (`MIS` vs `NRML`)** | Detected pre-dispatch (`O.product != R.product`) | Automatic downgrade from `NET_INTERNALLY` to `CANCEL_RESTING`: cancel `R` at broker, await `Cancelled`, then dispatch full `O` externally. | Prevents broker product-conversion discrepancy (`EC-C02-08`). |

```mermaid
flowchart TB
  IN["Strategy B Crossing Order O\n(BUY 225 @ 142.60 NRML)\nvs Resting R (SELL 150 @ 142.50)"] --> PROD{"O.product ==\nR.product?"}
  PROD -->|"No (MIS vs NRML)"| DOWNG["Downgrade to CANCEL_RESTING\nCancel R -> Wait Ack -> Send O"]
  PROD -->|"Yes (Both NRML)"| PARK["Park O in StpNettingPending\nSend Cancel/Reduce(R, 150) to C01"]
  PARK --> REPLY{"Broker Reply\non Resting R"}
  REPLY -->|"Case 1: CancelAck (150)"| VBOOK["Atomic Virtual Fill (q_net=150)\nis_virtual_netting=true | C03 Fee = Rs 0\nExcluded from C21 Tax Ledger"]
  REPLY -->|"Case 2: PartialFill(75)+Cancel(75)"| PART["Book 75 Real Fill on R +\nVirtual Net 75 + Send 150 External"]
  REPLY -->|"Case 3: Filled(150)+CancelReject"| ABORT["Abort Virtual Netting (q_net=0)\nBook Real Fill on R + Send 225 External"]
  VBOOK --> EXT["Dispatch External Remainder\n(q_ext = 75) via C01 -> C03 Normal Fees"]
  EXT --> INV["Assert Conservation Invariants:\nsum(vpos) == broker_pos\nsum(virtual_cash_delta) == 0 paise"]
  PART --> INV
  ABORT --> INV

  classDef data fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef kern fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef synth fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef risk fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef neutral fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class IN data
  class PROD,REPLY warn
  class DOWNG,ABORT risk
  class PARK neutral
  class VBOOK,PART synth
  class EXT,INV kern
```

### 5.2 Double-Entry Accounting Conservation Proof & Worked Numerical Example
Let `broker_actual_pos` be the net position at the broker before netting. Suppose initially:
- Strategy `A` holds `vpos[A] = +150` (`cost = +2_100_000 paise` = `₹21,000.00`), Strategy `B` holds `vpos[B] = 0` (`cost = 0`), so `sum(vpos) = +150 == broker_actual_pos`.
- Current L5 book is `best_bid = ₹142.45`, `best_ask = ₹142.55`. Strategy `A` rests `SELL 150 @ ₹142.50`; Strategy `B` submits `BUY 225 @ ₹142.60`.

**Step 1 — Virtual Transfer (`q_net = 150`, Case 1 clean cancel of `R`):**
- Transfer price: `P_xfer = clamp(1_425_000, 1_424_500, 1_425_500) = 1_425_000` (`₹142.50`).
- Exact paise transfer: `transfer_paise = (150 * 1_425_000 + 50) / 100 = 2_137_500 paise` (`₹21,375.00`).
- Strategy `B` (buyer): `vpos[B].net_qty = 0 + 150 = +150`, `cost_paise = +2_137_500`, `cash_delta[B] = -2_137_500`.
- Strategy `A` (seller): `vpos[A].net_qty = +150 - 150 = 0`, `cost_paise = 0`, `realized_paise = +37_500` (`₹375.00`), `cash_delta[A] = +2_137_500`.
- **Invariant Check Post-Virtual Transfer:**
  - Quantity conservation: `vpos[A] + vpos[B] = 0 + 150 = +150 == broker_actual_pos` (unchanged, zero exchange order sent!).
  - Cash conservation: `cash_delta[A] + cash_delta[B] = +2_137_500 - 2_137_500 = 0 paise`.
  - Fee & Tax isolation: Both paired rows in `oms_fills` carry `is_virtual_netting = true`, `counterparty_fill = peer_uuid`, and `charge_total_paise = 0` (`₹0` brokerage/STT/GST in [C03](../components/C03_indian_rms_span_charges.md)). [C08](../components/C08_decision_ledger_post_exit_rl.md) attributes `+₹375.00` realized PnL to Strategy `A` and exact entry basis `₹142.50` to Strategy `B`, while `tf.ledger.tax.live_fills` and [C21](../components/C21_indian_itr_tax_accounting.md) strictly filter `is_virtual_netting = false` so Indian ITR turnover reflects ONLY genuine broker contract-note fills.

**Step 2 — External Remainder (`q_ext = 75`):**
- Dispatched to C01, fills at `₹142.55`: `vpos[B].net_qty = +150 + 75 = +225`, `broker_actual_pos = +150 + 75 = +225`, `sum(vpos) == +225 == broker_actual_pos`. Statutory charges apply strictly to the `75` external quantity. $\blacksquare$

---

## 6. Inbound Webhook Security (`±30s` HMAC Replay), `IntradayMisOrder` (`ARCH-14`), Zero CAS & Rate-Limit Parity

### 6.1 Signed Webhook Verification (`POST /api/v1/webhooks/oms/{source_id}`)
1. **Timestamp Window (`oms.webhook.replay_window_secs = 30`):** Parse `X-TrueFill-Timestamp` (`i64` UTC secs). If `|now_utc_sec - ts| > 30`, reject immediately with HTTP `401 Unauthorized` before touching Valkey or parsing JSON.
2. **Constant-Time HMAC-SHA256:** Fetch signing key from OpenBao `secret/truefill/oms/webhooks/{source_id}` (`ZeroizeOnDrop`), compute `expected = HMAC_SHA256(secret, format!("{ts}.{raw_body}"))`, and compare against `X-TrueFill-Signature` (`sha256=<64-hex>`) using `subtle::ConstantTimeEq`. Mismatch returns `401 Unauthorized`.
3. **Atomic Valkey Deduplication (`600 s` TTL):** Execute `SET tf:oms:webhook:seen:{source_id}:{delivery_id} "1" NX EX 600`. If key already existed, return `409 Conflict` (`0` duplicate orders).
4. **Paper Isolation Guarantee (`PRE-C02-04`):** `ExecutionMode::Paper` runs in a separate process/role whose OpenBao policy explicitly denies `secret/truefill/broker/brokers/*` and `secret/truefill/broker/sessions/*`, writes strictly `mode = 'PAPER'` rows plus `oms_paper_capital_ledger`, and compiles zero paths to `LiveBrokerRouter`.

### 6.2 `IntradayMisOrder` Typestate, Zero CAS FSM Rejection & Backtest/ML Token-Bucket Parity (`ARCH-14`)
- *Implements `ADR-C02-06` and [SUB-C03-C16-PREMARKET-MIS-TOP20](C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md).*
- **Pure Intraday (`MIS`) Gate at FSM Entry:** Before transitioning `Created -> RiskChecked`, automated dispatch requires **`IntradayMisOrder`** (`product_type = 'MIS'`). Any automated `NRML`/`CNC`/`MTF`/`BTST` request is unrepresentable in `try_new_mis` and rejected immediately (`NonIntradayProductForbidden`).
- **Zero CAS / Auction / Surveillance FSM Rejection:** Inside `Created -> RiskChecked`, C02 rejects (`Created -> Rejected`) any `Opening`/`ScaleIn` arriving during Pre-Open CAS (`09:00–09:15 IST`), Special Pre-Open, CAS (`15:30–15:45 IST`), Post-Close (`15:40–16:00 IST`), MCX Pre-Open (`08:45–09:00 IST`), or on `PCA`/`T2T`/`ASM`/`GSM` equities (`CallAuctionWindowBlocked` / `SurveillanceStockExcluded`). Safe entry windows: `Zerodha 09:20–14:45` (flat `15:05–15:10`), `Dhan 09:20–14:45` (flat `15:05–15:10`; expiry `15:00–15:05`), `Fyers 09:10–22:30` (flat `22:55–23:00`).
- **Unified Token-Bucket Rate-Limit Parity (`rate_limit_simulation_profiles`, `m0024`):** `L5MatchingSimulator` and `C05` ML training environments execute the **exact same** token-bucket governor as Paper and Live: Zerodha (`10 ord/s`, `3 hist/s`, `1 quote/s`), Dhan (`10 ord/s`, `20 non-trade/s`, `250/min`, `1,000/hr`, `7,000/day`), Fyers (`10 ord/s`, `200/min` Std / `500/min` Prime, `100k/day` / `500k/day`, `80%` guard vs 3-breach/day ban), and SEBI (`< 10 ord/s`, `OTR <= 35:1` hard / `<= 20:1` target). `10%–20%` of every bucket stays reserved for `RiskReducing`/`EmergencyFlatten` exits.

---

## 7. Verification Checklist

- [ ] `proptest` (`10_000` shuffled WS/REST permutations) proves Theorems 1 & 2 (`0` backward transitions, `0` duplicate fills, exact commutative VWAP).
- [ ] Exhaustive codec test proves $\psi(\phi(c)) = c$ and $\phi(\psi(t)) = t$ across boundary epoch days (`00000`, `20456`, `99999`), shards (`00`, `99`), and sequences (`00000001`, `99999999`).
- [ ] Golden unit tests reproduce exact Worked Examples A (`VWAP = ₹42.4875`, `IS = 70_500 paise`) and B (`q_ahead: 300 -> 124 -> 0`) and enforce the `25%` weekly calibration clamp.
- [ ] [C20](../components/C20_chaos_verification_harness.md) STP concurrency drill verifies all 4 Cancel-Before-Net cases with `0` wash trades and `0`-paise cash-conservation error.

---

## 8. Traversal

- **Parent Spec:** [C02 — TrueFill OMS & Self-Calibrating L5 Simulator](../components/C02_oms_l5_simulator.md)
- **Implementation Plans & Beads:** [P2 — C02 OMS, C03 RMS & C16 Policy](../../implementation_plan/phase2/P2_f1_c02_oms_and_l5_sim.md) (`tf-p2-f1`) | [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Previous Sub-Spec:** [C01 Sub-Spec — Broker Wire Protocols & Black-76 Math](C01_broker_wire_protocols_and_black76_math.md) | **Next Sub-Spec:** [C03 Sub-Spec — SPAN 16-Scenario & Indian Charges Tables](C03_span_16_scenario_and_indian_charges_tables.md)
- **Cross-Cutting Pillars:** [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Home:** [README.md](../../README.md) | **Architecture:** [ARCHITECTURE.md](../../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../../adr/ADR_RFC_INDEX.md)
- **Connected Specs:** [C01 Broker Gateway](../components/C01_broker_gateway_market_data.md) | [C03 RMS](../components/C03_indian_rms_span_charges.md) | [C08 Decision Ledger](../components/C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](../components/C09_unified_deterministic_kernel.md) | [C10 Market Rules](../components/C10_bitemporal_market_rules_ledger.md) | [C16 Constraints](../components/C16_user_constraints_policy_engine.md) | [C18 Gates](../components/C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](../components/C19_failsafe_kill_switch.md) | [C20 Chaos](../components/C20_chaos_verification_harness.md) | [C21 Tax Engine](../components/C21_indian_itr_tax_accounting.md)
