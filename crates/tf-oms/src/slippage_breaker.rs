//! Realized Slippage Circuit Breaker (`2.5×` rolling median above noise floor OR `3`
//! consecutive broker rejects) & Redacted Execution Incident Log (`oms_execution_incident_log`,
//! `tf-p2-f12-t7`, `ARCH-01` pure deterministic).

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentKey, Price};

use crate::fsm::Side;

/// Minimum realized slippage noise floor in bps below which `2.5×` ratio will not false-trip.
pub const DEFAULT_SLIPPAGE_NOISE_FLOOR_BPS: u32 = 15;
/// Consecutive broker reject threshold triggering `HALTED` + Alerting `P1`.
pub const CONSECUTIVE_REJECT_HALT_THRESHOLD: u16 = 3;
/// Rolling history window length for exact integer median slippage calculation.
pub const SLIPPAGE_WINDOW_LEN: usize = 25;

/// alert severity matching `m0023` `oms_execution_incident_log.severity`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IncidentSeverity {
    /// Immediate critical safety failure (Disaster SL-L failure / orphan hedge timeout / dead-man warning).
    P0,
    /// High-priority protection halt (OTR 35:1 trip / slippage breaker / consecutive rejects / NTP > 1000 ms).
    P1,
    /// Degradation warning (OTR 25:1 / NTP > 250 ms / chase Step 2).
    P2,
}

/// Incident classification matching `m0023` `oms_execution_incident_log.incident_kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExecutionIncidentKind {
    /// Realized slippage exceeded `2.5×` rolling median above noise floor.
    SlippageCircuit,
    /// Broker emitted `>= 3` consecutive order rejections.
    ConsecutiveRejects,
    /// SEBI `OTR 35:1` hard brake tripped.
    OtrBrake,
    /// Orphan hedge leg unwound after reconnect timeout.
    OrphanHedgeUnwind,
    /// `RACE-21` / `RACE-22` Disaster SL-L race detected & absorbed.
    DisasterSlRace,
    /// NTP clock skew exceeded `1_000 ms` hard entry block.
    ClockSkewBlock,
    /// ISP/broker blackout recovery via 4-step reconnect barrier.
    IspBlackoutRecovery,
    /// Empty/stale L5 orderbook blocked order dispatch.
    EmptyBookBlock,
}

/// Pure deterministic scrubbed incident text (`ARCH-01` zero regex/IO dependency in `tf-oms`;
/// redacts common bearer/token/secret/PAN patterns before storage or API exposure).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ScrubbedIncidentText(String);

impl ScrubbedIncidentText {
    /// Scrub potential secret key-value assignments, JWTs, Vault tokens, and Indian PAN patterns.
    #[must_use]
    pub fn scrub(raw: &str) -> Self {
        let mut tokens: Vec<String> = Vec::new();
        for part in raw.split_whitespace() {
            let lower = part.to_ascii_lowercase();
            if lower.starts_with("eyj") && part.matches('.').count() >= 2 {
                tokens.push("[REDACTED:JWT]".to_string());
            } else if part.starts_with("hvs.")
                || part.starts_with("hvb.")
                || part.starts_with("hvr.")
                || (part.starts_with("s.") && part.len() > 20)
            {
                tokens.push("[REDACTED:OPENBAO_TOKEN]".to_string());
            } else if is_pan_token(part) {
                tokens.push("[REDACTED:PAN]".to_string());
            } else if let Some((k, _)) = part.split_once('=').or_else(|| part.split_once(':')) {
                let kl = k
                    .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .to_ascii_lowercase();
                if matches!(
                    kl.as_str(),
                    "api_key"
                        | "api_secret"
                        | "access_token"
                        | "enctoken"
                        | "totp_seed"
                        | "password"
                        | "mpin"
                        | "pin"
                        | "authorization"
                        | "bearer"
                        | "secret"
                        | "token"
                ) {
                    tokens.push(format!("{k}=[REDACTED:SECRET]"));
                } else {
                    tokens.push(part.to_string());
                }
            } else {
                tokens.push(part.to_string());
            }
        }
        Self(tokens.join(" "))
    }

    /// Borrow scrubbed text slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_pan_token(token: &str) -> bool {
    let clean = token.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    let b = clean.as_bytes();
    b.len() == 10
        && b[0..5].iter().all(u8::is_ascii_uppercase)
        && b[5..9].iter().all(u8::is_ascii_digit)
        && b[9].is_ascii_uppercase()
}

/// Structured redacted incident row matching `m0023` `oms_execution_incident_log`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionIncidentRecord {
    /// Deterministic sequence number.
    pub seq: u64,
    /// Alerting severity (`P0`, `P1`, `P2`).
    pub severity: IncidentSeverity,
    /// Structured incident classification.
    pub kind: ExecutionIncidentKind,
    /// Affected broker (if scoped to a broker).
    pub broker_id: Option<BrokerId>,
    /// Affected instrument key (if scoped to an instrument).
    pub instrument_key: Option<InstrumentKey>,
    /// Scrubbed summary guaranteed free of raw secrets/tokens/PANs.
    pub scrubbed_summary: ScrubbedIncidentText,
    /// Deterministic occurrence timestamp (UTC ns).
    pub ts_ns: i64,
}

/// Per-(broker, instrument) slippage & reject state (`oms_otr_and_slippage_guards` parity).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlippageGuardState {
    /// Rolling window of realized adverse slippage observations (integer bps).
    pub window_bps: VecDeque<u32>,
    /// Rolling median slippage in integer bps.
    pub median_slippage_bps: u32,
    /// Most recent realized slippage in integer bps.
    pub last_realized_bps: u32,
    /// Consecutive broker rejections without an intervening ack/fill.
    pub consecutive_rejects: u16,
    /// True when circuit breaker tripped to `HALTED` (blocks new entries, emits Alerting `P1`).
    pub halted: bool,
    /// Human-readable reason for halt, if tripped.
    pub halt_reason: Option<String>,
}

impl Default for SlippageGuardState {
    fn default() -> Self {
        Self {
            window_bps: VecDeque::with_capacity(SLIPPAGE_WINDOW_LEN),
            median_slippage_bps: 0,
            last_realized_bps: 0,
            consecutive_rejects: 0,
            halted: false,
            halt_reason: None,
        }
    }
}

/// Outcome returned when recording a fill or broker rejection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BreakerEvaluation {
    /// Within safe bounds; new entries remain permitted.
    Healthy,
    /// Circuit breaker tripped to `HALTED` (`Alerting P1`); new entries MUST be blocked.
    TrippedP1(ExecutionIncidentRecord),
}

/// Compute exact integer adverse realized slippage in basis points vs arrival mid/LTP.
///
/// Positive bps means worse execution than arrival (`fill > arrival` on Buy, `fill < arrival` on Sell).
#[must_use]
pub const fn realized_slippage_bps(side: Side, arrival_px: Price, fill_px: Price) -> u32 {
    if arrival_px.0 <= 0 || fill_px.0 <= 0 {
        return 0;
    }
    let adverse = match side {
        Side::Buy => fill_px.0 - arrival_px.0,
        Side::Sell => arrival_px.0 - fill_px.0,
    };
    if adverse <= 0 {
        return 0;
    }
    let bps = (adverse as i128 * 10_000) / (arrival_px.0 as i128);
    if bps > u32::MAX as i128 {
        u32::MAX
    } else {
        bps as u32
    }
}

/// Pure deterministic Realized Slippage & Consecutive-Reject Circuit Breaker + Incident Log.
#[derive(Clone, Debug)]
pub struct SlippageCircuitBreaker {
    noise_floor_bps: u32,
    reject_limit: u16,
    guards: BTreeMap<(u8, InstrumentKey), SlippageGuardState>,
    incidents: Vec<ExecutionIncidentRecord>,
    next_incident_seq: u64,
}

impl Default for SlippageCircuitBreaker {
    fn default() -> Self {
        Self::new(
            DEFAULT_SLIPPAGE_NOISE_FLOOR_BPS,
            CONSECUTIVE_REJECT_HALT_THRESHOLD,
        )
    }
}

impl SlippageCircuitBreaker {
    /// Construct a circuit breaker with configurable noise floor (bps) and consecutive reject cap.
    #[must_use]
    pub fn new(noise_floor_bps: u32, reject_limit: u16) -> Self {
        Self {
            noise_floor_bps,
            reject_limit: reject_limit.max(1),
            guards: BTreeMap::new(),
            incidents: Vec::new(),
            next_incident_seq: 1,
        }
    }

    /// Record a fill, update rolling median slippage, reset `consecutive_rejects = 0`, and
    /// trip to `HALTED` + Alerting `P1` whenever `realized_bps > (median * 25) / 10` AND
    /// `realized_bps > noise_floor_bps`.
    #[allow(clippy::too_many_arguments)]
    pub fn record_fill(
        &mut self,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
        side: Side,
        arrival_px: Price,
        fill_px: Price,
        now_ns: i64,
    ) -> BreakerEvaluation {
        let realized = realized_slippage_bps(side, arrival_px, fill_px);
        let guard = self
            .guards
            .entry((broker_id as u8, instrument_key))
            .or_default();
        guard.consecutive_rejects = 0;
        guard.last_realized_bps = realized;

        let prior_median = guard.median_slippage_bps;
        let has_baseline = guard.window_bps.len() >= 3;
        let threshold = (u64::from(prior_median) * 25) / 10;

        // Update rolling median window.
        if guard.window_bps.len() == SLIPPAGE_WINDOW_LEN {
            let _ = guard.window_bps.pop_front();
        }
        guard.window_bps.push_back(realized);
        guard.median_slippage_bps = compute_median_u32(&guard.window_bps);

        if has_baseline && realized > self.noise_floor_bps && u64::from(realized) > threshold {
            guard.halted = true;
            let detail = format!(
                "realized_slippage_bps={realized} exceeded 2.5x median_bps={prior_median} (threshold={threshold})"
            );
            guard.halt_reason = Some(detail.clone());
            let rec = self.push_incident(
                IncidentSeverity::P1,
                ExecutionIncidentKind::SlippageCircuit,
                Some(broker_id),
                Some(instrument_key),
                &detail,
                now_ns,
            );
            return BreakerEvaluation::TrippedP1(rec);
        }

        BreakerEvaluation::Healthy
    }

    /// Record a broker order rejection; trips `HALTED` + Alerting `P1` at `consecutive_rejects >= 3`.
    pub fn record_broker_reject(
        &mut self,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
        raw_broker_message: &str,
        now_ns: i64,
    ) -> BreakerEvaluation {
        let guard = self
            .guards
            .entry((broker_id as u8, instrument_key))
            .or_default();
        guard.consecutive_rejects = guard.consecutive_rejects.saturating_add(1);
        let count = guard.consecutive_rejects;

        if count >= self.reject_limit {
            guard.halted = true;
            let raw = format!(
                "consecutive_rejects={count} reached limit={}; last_msg={raw_broker_message}",
                self.reject_limit
            );
            guard.halt_reason = Some(ScrubbedIncidentText::scrub(&raw).as_str().to_string());
            let rec = self.push_incident(
                IncidentSeverity::P1,
                ExecutionIncidentKind::ConsecutiveRejects,
                Some(broker_id),
                Some(instrument_key),
                &raw,
                now_ns,
            );
            return BreakerEvaluation::TrippedP1(rec);
        }

        BreakerEvaluation::Healthy
    }

    /// Record any execution-hardening incident (`RACE-21/22/23`, NTP block, disconnect, etc.)
    /// scrubbed strictly before storage.
    #[allow(clippy::too_many_arguments)]
    pub fn push_incident(
        &mut self,
        severity: IncidentSeverity,
        kind: ExecutionIncidentKind,
        broker_id: Option<BrokerId>,
        instrument_key: Option<InstrumentKey>,
        raw_detail: &str,
        ts_ns: i64,
    ) -> ExecutionIncidentRecord {
        let rec = ExecutionIncidentRecord {
            seq: self.next_incident_seq,
            severity,
            kind,
            broker_id,
            instrument_key,
            scrubbed_summary: ScrubbedIncidentText::scrub(raw_detail),
            ts_ns,
        };
        self.next_incident_seq = self.next_incident_seq.saturating_add(1);
        self.incidents.push(rec.clone());
        rec
    }

    /// Returns `true` when new entries on `(broker_id, instrument_key)` are halted.
    #[must_use]
    pub fn is_halted(&self, broker_id: BrokerId, instrument_key: InstrumentKey) -> bool {
        self.guards
            .get(&(broker_id as u8, instrument_key))
            .is_some_and(|g| g.halted)
    }

    /// Borrow guard state for `(broker_id, instrument_key)`.
    #[must_use]
    pub fn guard(
        &self,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
    ) -> Option<&SlippageGuardState> {
        self.guards.get(&(broker_id as u8, instrument_key))
    }

    /// Read all recorded scrubbed execution incidents.
    #[must_use]
    pub fn incidents(&self) -> &[ExecutionIncidentRecord] {
        &self.incidents
    }

    /// Iterate all tracked slippage guard states in deterministic order.
    pub fn all_guards(&self) -> impl Iterator<Item = ((u8, InstrumentKey), &SlippageGuardState)> {
        self.guards.iter().map(|(&k, v)| (k, v))
    }
}

fn compute_median_u32(window: &VecDeque<u32>) -> u32 {
    if window.is_empty() {
        return 0;
    }
    let mut sorted: Vec<u32> = window.iter().copied().collect();
    sorted.sort_unstable();
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        (sorted[mid - 1] + sorted[mid]) / 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trips_on_2_5x_median_slippage_above_noise_floor_and_3_consecutive_rejects_with_redaction() {
        let mut breaker = SlippageCircuitBreaker::default();
        let inst = InstrumentKey(77);

        // Seed 4 normal fills with 10 bps slippage (below 15 bps noise floor).
        for i in 0..4 {
            let ev = breaker.record_fill(
                BrokerId::Dhan,
                inst,
                Side::Buy,
                Price(2_000_000),
                Price(2_002_000), // 10 bps
                1_000 + i,
            );
            assert_eq!(ev, BreakerEvaluation::Healthy);
        }
        assert_eq!(
            breaker
                .guard(BrokerId::Dhan, inst)
                .expect("g")
                .median_slippage_bps,
            10
        );

        // Spike to 30 bps (> 2.5 * 10 = 25 bps AND > 15 bps noise floor) -> HALTED + P1!
        let tripped = breaker.record_fill(
            BrokerId::Dhan,
            inst,
            Side::Buy,
            Price(2_000_000),
            Price(2_006_000), // 30 bps
            2_000,
        );
        assert!(matches!(
            tripped,
            BreakerEvaluation::TrippedP1(ref rec)
                if rec.severity == IncidentSeverity::P1
                    && rec.kind == ExecutionIncidentKind::SlippageCircuit
        ));
        assert!(breaker.is_halted(BrokerId::Dhan, inst));

        // 3 consecutive broker rejects on another instrument trip P1 & scrub secrets/PAN!
        let inst2 = InstrumentKey(88);
        assert_eq!(
            breaker.record_broker_reject(BrokerId::Zerodha, inst2, "margin fail", 3_000),
            BreakerEvaluation::Healthy
        );
        assert_eq!(
            breaker.record_broker_reject(BrokerId::Zerodha, inst2, "margin fail", 3_001),
            BreakerEvaluation::Healthy
        );
        let secret_msg =
            "reject api_secret=kite_live_999888777 pan ABCDE1234F hvs.OpenBaoToken123456789012345";
        let rej3 = breaker.record_broker_reject(BrokerId::Zerodha, inst2, secret_msg, 3_002);
        match rej3 {
            BreakerEvaluation::TrippedP1(rec) => {
                assert_eq!(rec.severity, IncidentSeverity::P1);
                assert_eq!(rec.kind, ExecutionIncidentKind::ConsecutiveRejects);
                let s = rec.scrubbed_summary.as_str();
                assert!(!s.contains("kite_live_999888777"));
                assert!(!s.contains("ABCDE1234F"));
                assert!(!s.contains("OpenBaoToken123456789012345"));
                assert!(s.contains("[REDACTED:SECRET]"));
                assert!(s.contains("[REDACTED:PAN]"));
                assert!(s.contains("[REDACTED:OPENBAO_TOKEN]"));
            }
            BreakerEvaluation::Healthy => unreachable!("3rd reject must trip P1"),
        }
        assert!(breaker.is_halted(BrokerId::Zerodha, inst2));
    }
}
