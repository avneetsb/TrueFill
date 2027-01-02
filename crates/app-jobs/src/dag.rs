//! Job Engine Market-Calendar Cron DSL parser, Kahn DAG topological validator, `HARD_BLOCK` vs
//! `DEGRADED_CONTINUE` edge evaluator, and `DAG_PRE_MARKET_READINESS` (`08:30 IST`).

use crate::worker::{CatchUpPolicy, PriorityLane, WorkflowJobState};
use chrono::{Duration as ChronoDuration, NaiveDate, NaiveTime, Timelike};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use tf_rules::calendar::{MarketCalendar, MarketTriggerSpec, RulesCalendar, SessionPhase};
use tf_rules::{MarketSegment, RulesError, RulesExchange};
use thiserror::Error;

/// Minimum required forward calendar coverage (`30` days).
pub const COVERAGE_DAYS: i64 = 30;

/// Canonical `DAG_PRE_MARKET_READINESS` Market-Calendar Cron DSL trigger (`08:30 IST`).
pub const PRE_MARKET_READINESS_CRON_DSL: &str =
    "NSE_OPEN-45m;TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE;CATCHUP=COALESCE_LATEST";

/// Errors produced while parsing the Market-Calendar Cron DSL or validating/scheduling DAGs.
#[derive(Debug, Error)]
pub enum DagError {
    /// Cron DSL string failed syntax validation.
    #[error("invalid market-calendar cron DSL '{raw}': {reason}")]
    InvalidCronDsl {
        /// Raw input expression.
        raw: String,
        /// Detailed syntax failure.
        reason: String,
    },
    /// DAG graph contains a cycle or references an unknown node key.
    #[error("invalid DAG topology: {0}")]
    InvalidTopology(String),
    /// holiday calendar coverage failed (`< 30 d` coverage).
    #[error("calendar coverage check failed: {0}")]
    CalendarCoverage(#[from] RulesError),
}

/// Anchor time token supported by the Job Engine Market-Calendar Cron DSL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CronAnchor {
    /// NSE regular open (`09:15 IST`).
    NseOpen,
    /// NSE regular close (`15:30 IST`).
    NseClose,
    /// NSE equity pre-open (`09:00 IST`).
    NsePreOpen,
    /// BSE regular open (`09:15 IST`).
    BseOpen,
    /// BSE regular close (`15:30 IST`).
    BseClose,
    /// MCX open (`09:00 IST`).
    McxOpen,
    /// MCX evening close (`23:30 IST` US-DST or `23:55 IST` US-Std via market rules).
    McxClose,
    /// Fixed IST wall-clock time `FIXED_IST(HH:MM)`.
    FixedIst {
        /// Hour (`0..=23`).
        hour: u8,
        /// Minute (`0..=59`).
        minute: u8,
    },
}

/// Parsed Job Engine Market-Calendar Cron DSL expression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketCronExpr {
    /// Base session anchor.
    pub anchor: CronAnchor,
    /// Signed offset in minutes relative to `anchor`.
    pub offset_minutes: i32,
    /// Only trigger on active trading days.
    pub trading_days_only: bool,
    /// Only trigger on exchange expiry days.
    pub expiry_day_only: bool,
    /// Short-circuit to `SKIPPED_HOLIDAY` on full holidays.
    pub skip_holidays: bool,
    /// Target exchange (`NSE`, `BSE`, or `MCX`).
    pub exchange: RulesExchange,
    /// Recovery catch-up policy (`COALESCE_LATEST` or `RUN_EACH`).
    pub catch_up_policy: CatchUpPolicy,
}

impl MarketCronExpr {
    /// Parse a canonical Job Engine Market-Calendar Cron DSL expression.
    pub fn parse(raw: &str) -> Result<Self, DagError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(DagError::InvalidCronDsl {
                raw: raw.to_string(),
                reason: "empty expression".to_string(),
            });
        }
        let mut parts = trimmed.split(';');
        let head = parts.next().unwrap_or("").trim();
        let (anchor, offset_minutes) = parse_anchor_and_offset(head, raw)?;

        let mut trading_days_only = false;
        let mut expiry_day_only = false;
        let mut skip_holidays = false;
        let mut exchange = match anchor {
            CronAnchor::BseOpen | CronAnchor::BseClose => RulesExchange::Bse,
            CronAnchor::McxOpen | CronAnchor::McxClose => RulesExchange::Mcx,
            _ => RulesExchange::Nse,
        };
        let mut catch_up_policy = CatchUpPolicy::CoalesceLatest;

        for token in parts {
            let t = token.trim();
            if t.is_empty() {
                continue;
            }
            match t {
                "TRADING_DAYS_ONLY" => trading_days_only = true,
                "EXPIRY_DAY_ONLY" => expiry_day_only = true,
                "SKIP_HOLIDAYS" => skip_holidays = true,
                "EXCHANGE=NSE" => exchange = RulesExchange::Nse,
                "EXCHANGE=BSE" => exchange = RulesExchange::Bse,
                "EXCHANGE=MCX" => exchange = RulesExchange::Mcx,
                "CATCHUP=COALESCE_LATEST" => catch_up_policy = CatchUpPolicy::CoalesceLatest,
                "CATCHUP=RUN_EACH" => catch_up_policy = CatchUpPolicy::RunEach,
                other => {
                    return Err(DagError::InvalidCronDsl {
                        raw: raw.to_string(),
                        reason: format!("unknown modifier '{other}'"),
                    });
                }
            }
        }

        Ok(Self {
            anchor,
            offset_minutes,
            trading_days_only,
            expiry_day_only,
            skip_holidays,
            exchange,
            catch_up_policy,
        })
    }

    /// Resolve IST seconds since midnight (`0..86_400`) on `trading_date`, including US-DST MCX close.
    #[must_use]
    pub fn resolve_ist_sec(&self, trading_date: NaiveDate) -> u32 {
        let base_mins: i32 = match self.anchor {
            CronAnchor::NseOpen | CronAnchor::BseOpen => 9 * 60 + 15,
            CronAnchor::NseClose | CronAnchor::BseClose => 15 * 60 + 30,
            CronAnchor::NsePreOpen | CronAnchor::McxOpen => 9 * 60,
            CronAnchor::McxClose => {
                i32::try_from(MarketCalendar::mcx_evening_close_ist_sec(trading_date) / 60)
                    .unwrap_or(23 * 60 + 30)
            }
            CronAnchor::FixedIst { hour, minute } => i32::from(hour) * 60 + i32::from(minute),
        };
        let total_mins = (base_mins + self.offset_minutes).rem_euclid(24 * 60);
        u32::try_from(total_mins * 60).unwrap_or(0)
    }

    /// Convert to a [`MarketTriggerSpec`] for calendar evaluation on `trading_date`.
    #[must_use]
    pub fn to_trigger_spec(&self, trading_date: NaiveDate) -> MarketTriggerSpec {
        let segment = match self.exchange {
            RulesExchange::Mcx => MarketSegment::Com,
            RulesExchange::Nse | RulesExchange::Bse => MarketSegment::Fno,
        };
        MarketTriggerSpec {
            exchange: self.exchange,
            segment,
            ist_sec_of_day: self.resolve_ist_sec(trading_date),
            trading_days_only: self.trading_days_only || self.skip_holidays,
        }
    }
}

fn parse_anchor_and_offset(head: &str, raw: &str) -> Result<(CronAnchor, i32), DagError> {
    if let Some(rest) = head.strip_prefix("FIXED_IST(") {
        let Some((hm, tail)) = rest.split_once(')') else {
            return Err(DagError::InvalidCronDsl {
                raw: raw.to_string(),
                reason: "unclosed FIXED_IST(...)".to_string(),
            });
        };
        let Some((h_str, m_str)) = hm.split_once(':') else {
            return Err(DagError::InvalidCronDsl {
                raw: raw.to_string(),
                reason: format!("invalid FIXED_IST time '{hm}'"),
            });
        };
        let hour: u8 = h_str.parse().map_err(|_| DagError::InvalidCronDsl {
            raw: raw.to_string(),
            reason: format!("invalid hour '{h_str}'"),
        })?;
        let minute: u8 = m_str.parse().map_err(|_| DagError::InvalidCronDsl {
            raw: raw.to_string(),
            reason: format!("invalid minute '{m_str}'"),
        })?;
        if hour > 23 || minute > 59 {
            return Err(DagError::InvalidCronDsl {
                raw: raw.to_string(),
                reason: format!("out-of-range FIXED_IST({hour:02}:{minute:02})"),
            });
        }
        let offset = parse_optional_offset(tail, raw)?;
        return Ok((CronAnchor::FixedIst { hour, minute }, offset));
    }

    let anchors = [
        ("NSE_PRE_OPEN", CronAnchor::NsePreOpen),
        ("NSE_OPEN", CronAnchor::NseOpen),
        ("NSE_CLOSE", CronAnchor::NseClose),
        ("BSE_OPEN", CronAnchor::BseOpen),
        ("BSE_CLOSE", CronAnchor::BseClose),
        ("MCX_OPEN", CronAnchor::McxOpen),
        ("MCX_CLOSE", CronAnchor::McxClose),
    ];
    for (prefix, anchor) in anchors {
        if let Some(tail) = head.strip_prefix(prefix) {
            let offset = parse_optional_offset(tail, raw)?;
            return Ok((anchor, offset));
        }
    }
    Err(DagError::InvalidCronDsl {
        raw: raw.to_string(),
        reason: format!("unknown anchor '{head}'"),
    })
}

fn parse_optional_offset(tail: &str, raw: &str) -> Result<i32, DagError> {
    if tail.is_empty() {
        return Ok(0);
    }
    let sign = if let Some(rest) = tail.strip_prefix('+') {
        (1_i32, rest)
    } else if let Some(rest) = tail.strip_prefix('-') {
        (-1_i32, rest)
    } else {
        return Err(DagError::InvalidCronDsl {
            raw: raw.to_string(),
            reason: format!("invalid offset suffix '{tail}'"),
        });
    };
    let (mult, digits) = if let Some(d) = sign.1.strip_suffix('m') {
        (1_i32, d)
    } else if let Some(d) = sign.1.strip_suffix('h') {
        (60_i32, d)
    } else {
        return Err(DagError::InvalidCronDsl {
            raw: raw.to_string(),
            reason: format!("offset must end with 'm' or 'h': '{tail}'"),
        });
    };
    let mag: i32 = digits.parse().map_err(|_| DagError::InvalidCronDsl {
        raw: raw.to_string(),
        reason: format!("invalid offset magnitude '{digits}'"),
    })?;
    Ok(sign.0 * mag * mult)
}

/// Edge dependency failure policy stored in `m0010` `job_dag_edges.failure_policy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DagFailurePolicy {
    /// Child MUST NOT run if parent fails; DAG transitions to `FAILED`.
    HardBlock,
    /// Child still runs if parent fails (e.g. single broker CAPTCHA); DAG finishes
    /// `DEGRADED_SUCCEEDED` if all hard-block nodes succeed.
    DegradedContinue,
}

/// Overall DAG run state matching `m0010` `job_dag_runs.state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DagRunState {
    /// Created and awaiting trigger.
    Pending,
    /// One or more nodes executing or queued.
    Running,
    /// Paused cooperatively.
    Paused,
    /// Skipped because the trading date is a full exchange holiday.
    SkippedHoliday,
    /// All hard-block nodes succeeded while one or more `DEGRADED_CONTINUE` nodes failed.
    DegradedSucceeded,
    /// Every node succeeded cleanly.
    Succeeded,
    /// At least one `HARD_BLOCK` node or terminal sink node failed.
    Failed,
    /// Cancelled by operator.
    Cancelled,
}

/// Node specification inside a [`DagDefinition`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DagNodeSpec {
    /// Unique key inside the DAG (e.g. `auth_dhan`, `sync_span`).
    pub node_key: String,
    /// Registered job kind.
    pub job_kind: String,
    /// Execution lane.
    pub lane: PriorityLane,
}

/// Directed dependency edge inside a [`DagDefinition`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DagEdgeSpec {
    /// Upstream parent node key.
    pub parent: String,
    /// Downstream child node key.
    pub child: String,
    /// Failure propagation semantics (`HARD_BLOCK` or `DEGRADED_CONTINUE`).
    pub failure_policy: DagFailurePolicy,
}

/// Declarative DAG topology.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DagDefinition {
    /// Canonical DAG identifier (e.g. `DAG_PRE_MARKET_READINESS`).
    pub dag_name: String,
    /// Market-Calendar Cron DSL schedule string.
    pub trigger_dsl: String,
    /// Nodes comprising this DAG.
    pub nodes: Vec<DagNodeSpec>,
    /// Directed parent -> child dependency edges.
    pub edges: Vec<DagEdgeSpec>,
}

impl DagDefinition {
    /// Validate DAG acyclicity via Kahn's topological sort algorithm and verify every edge
    /// references existing node keys with no self-loops.
    pub fn topological_order(&self) -> Result<Vec<String>, DagError> {
        let node_set: HashSet<&str> = self.nodes.iter().map(|n| n.node_key.as_str()).collect();
        if node_set.len() != self.nodes.len() {
            return Err(DagError::InvalidTopology("duplicate node_key".to_string()));
        }

        let mut indegree: HashMap<&str, usize> = self
            .nodes
            .iter()
            .map(|n| (n.node_key.as_str(), 0))
            .collect();
        let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();

        for edge in &self.edges {
            if edge.parent == edge.child {
                return Err(DagError::InvalidTopology(format!(
                    "self-loop on '{}'",
                    edge.parent
                )));
            }
            if !node_set.contains(edge.parent.as_str()) || !node_set.contains(edge.child.as_str()) {
                return Err(DagError::InvalidTopology(format!(
                    "edge '{} -> {}' references missing node",
                    edge.parent, edge.child
                )));
            }
            adj.entry(edge.parent.as_str())
                .or_default()
                .push(edge.child.as_str());
            if let Some(deg) = indegree.get_mut(edge.child.as_str()) {
                *deg += 1;
            }
        }

        let mut ready: VecDeque<&str> = self
            .nodes
            .iter()
            .map(|n| n.node_key.as_str())
            .filter(|k| indegree.get(k).copied().unwrap_or(0) == 0)
            .collect();

        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(u) = ready.pop_front() {
            order.push(u.to_string());
            if let Some(neighbors) = adj.get(u) {
                for &v in neighbors {
                    if let Some(deg) = indegree.get_mut(v) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.push_back(v);
                        }
                    }
                }
            }
        }

        if order.len() != self.nodes.len() {
            return Err(DagError::InvalidTopology(
                "cycle detected in DAG edges".to_string(),
            ));
        }
        Ok(order)
    }

    /// Return all `WaitingDeps` nodes whose incoming dependencies are satisfied under
    /// `HARD_BLOCK` and `DEGRADED_CONTINUE` rules.
    #[must_use]
    pub fn runnable_nodes(&self, states: &HashMap<String, WorkflowJobState>) -> Vec<String> {
        let mut out = Vec::new();
        for node in &self.nodes {
            let current = states
                .get(&node.node_key)
                .copied()
                .unwrap_or(WorkflowJobState::WaitingDeps);
            if current != WorkflowJobState::WaitingDeps {
                continue;
            }
            let incoming: Vec<&DagEdgeSpec> = self
                .edges
                .iter()
                .filter(|e| e.child == node.node_key)
                .collect();
            let all_satisfied = incoming.iter().all(|edge| {
                let p_state = states
                    .get(&edge.parent)
                    .copied()
                    .unwrap_or(WorkflowJobState::WaitingDeps);
                match edge.failure_policy {
                    DagFailurePolicy::HardBlock => p_state == WorkflowJobState::Succeeded,
                    DagFailurePolicy::DegradedContinue => matches!(
                        p_state,
                        WorkflowJobState::Succeeded
                            | WorkflowJobState::DeadLetter
                            | WorkflowJobState::Cancelled
                            | WorkflowJobState::SkippedHoliday
                    ),
                }
            });
            if all_satisfied {
                out.push(node.node_key.clone());
            }
        }
        out
    }

    /// Derive the aggregate [`DagRunState`] from individual node execution states.
    #[must_use]
    pub fn evaluate_state(&self, states: &HashMap<String, WorkflowJobState>) -> DagRunState {
        let mut any_degraded_failure = false;
        let mut any_hard_failure = false;
        let mut any_pending = false;

        for node in &self.nodes {
            let st = states
                .get(&node.node_key)
                .copied()
                .unwrap_or(WorkflowJobState::WaitingDeps);
            match st {
                WorkflowJobState::Succeeded | WorkflowJobState::SkippedHoliday => {}
                WorkflowJobState::DeadLetter | WorkflowJobState::Cancelled => {
                    let outgoing: Vec<&DagEdgeSpec> = self
                        .edges
                        .iter()
                        .filter(|e| e.parent == node.node_key)
                        .collect();
                    let all_degraded = !outgoing.is_empty()
                        && outgoing
                            .iter()
                            .all(|e| e.failure_policy == DagFailurePolicy::DegradedContinue);
                    if all_degraded {
                        any_degraded_failure = true;
                    } else {
                        any_hard_failure = true;
                    }
                }
                WorkflowJobState::Queued
                | WorkflowJobState::WaitingDeps
                | WorkflowJobState::Running
                | WorkflowJobState::Retrying => {
                    any_pending = true;
                }
                WorkflowJobState::Paused => {
                    return DagRunState::Paused;
                }
            }
        }

        if any_hard_failure {
            return DagRunState::Failed;
        }
        if any_pending {
            return DagRunState::Running;
        }
        if any_degraded_failure {
            DagRunState::DegradedSucceeded
        } else {
            DagRunState::Succeeded
        }
    }
}

/// Quiet `P3` notification descriptor emitted when a DAG short-circuits on a full holiday.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HolidaySkipNotice {
    /// Canonical alerting event code (`WORKFLOW_HOLIDAY_DAG_SKIPPED`).
    pub event_code: String,
    /// Quiet alerting severity (`P3`).
    pub severity: String,
    /// Skipped DAG name.
    pub dag_name: String,
    /// Holiday date (IST).
    pub trading_date: NaiveDate,
}

/// Schedule decision for one DAG on one IST trading date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DagScheduleDecision {
    /// Trading day confirmed; execute the DAG topology.
    Execute {
        /// Validated topological node execution order.
        topological_order: Vec<String>,
        /// Target IST trigger time in seconds since midnight.
        trigger_ist_sec: u32,
    },
    /// Exchange is closed (`FULL_HOLIDAY` or weekend); mark `SKIPPED_HOLIDAY` + quiet `P3`.
    SkippedHoliday(HolidaySkipNotice),
}

/// Verify (`>= 30 d` calendar coverage) and decide whether `dag` executes or
/// short-circuits to `SKIPPED_HOLIDAY` on `trading_date`.
pub fn evaluate_dag_schedule(
    dag: &DagDefinition,
    calendar: &dyn RulesCalendar,
    trading_date: NaiveDate,
) -> Result<DagScheduleDecision, DagError> {
    let parsed = MarketCronExpr::parse(&dag.trigger_dsl)?;
    let order = dag.topological_order()?;

    // fail closed if market rules holiday coverage does not extend at least 30 days ahead.
    let horizon = trading_date + ChronoDuration::days(COVERAGE_DAYS);
    calendar.verify_coverage(trading_date, horizon)?;

    if parsed.skip_holidays || parsed.trading_days_only {
        // Probe mid-session (11:00 IST = 05:30 UTC) on trading_date to check holiday status.
        let probe_ist = NaiveTime::from_hms_opt(11, 0, 0).unwrap_or(NaiveTime::MIN);
        let probe_dt = trading_date.and_time(probe_ist);
        let utc_secs = probe_dt.and_utc().timestamp() - tf_rules::calendar::IST_OFFSET_SECS;
        let probe_ns = utc_secs.saturating_mul(1_000_000_000);
        let state = calendar.active_session_state(probe_ns);
        let phase = match parsed.exchange {
            RulesExchange::Nse => state.nse_fno,
            RulesExchange::Bse => state.bse_fno,
            RulesExchange::Mcx => state.mcx_com,
        };
        if phase == SessionPhase::Holiday {
            return Ok(DagScheduleDecision::SkippedHoliday(HolidaySkipNotice {
                event_code: "WORKFLOW_HOLIDAY_DAG_SKIPPED".to_string(),
                severity: "P3".to_string(),
                dag_name: dag.dag_name.clone(),
                trading_date,
            }));
        }
    }

    Ok(DagScheduleDecision::Execute {
        topological_order: order,
        trigger_ist_sec: parsed.resolve_ist_sec(trading_date),
    })
}

/// Build the canonical `08:30 IST` `DAG_PRE_MARKET_READINESS` workflow.
///
/// Per-broker auth nodes (`Dhan`, `Zerodha`, `Fyers`) connect via `DEGRADED_CONTINUE` so a
/// single broker auth/CAPTCHA outage never blocks healthy brokers, whereas market-wide
/// instrument masters, NCL SPAN `.spn`, and ban/freeze/corporate-action sync stay `HARD_BLOCK`.
#[must_use]
pub fn build_pre_market_readiness_dag() -> DagDefinition {
    let nodes = vec![
        DagNodeSpec {
            node_key: "auth_dhan".to_string(),
            job_kind: "broker.auth.dhan".to_string(),
            lane: PriorityLane::CriticalOps,
        },
        DagNodeSpec {
            node_key: "auth_zerodha".to_string(),
            job_kind: "broker.auth.zerodha".to_string(),
            lane: PriorityLane::CriticalOps,
        },
        DagNodeSpec {
            node_key: "auth_fyers".to_string(),
            job_kind: "broker.auth.fyers".to_string(),
            lane: PriorityLane::CriticalOps,
        },
        DagNodeSpec {
            node_key: "sync_instrument_masters".to_string(),
            job_kind: "lakehouse.sync.instrument_masters".to_string(),
            lane: PriorityLane::CriticalOps,
        },
        DagNodeSpec {
            node_key: "sync_ncl_span".to_string(),
            job_kind: "lakehouse.sync.ncl_span".to_string(),
            lane: PriorityLane::CriticalOps,
        },
        DagNodeSpec {
            node_key: "sync_bans_corp_actions".to_string(),
            job_kind: "rules.sync.bans_and_corp_actions".to_string(),
            lane: PriorityLane::CriticalOps,
        },
        DagNodeSpec {
            node_key: "margin_sync".to_string(),
            job_kind: "broker.margin.sync_live_state".to_string(),
            lane: PriorityLane::CriticalOps,
        },
        DagNodeSpec {
            node_key: "lane3_pause_check".to_string(),
            job_kind: "workflow.lane3.preempt_verify".to_string(),
            lane: PriorityLane::CriticalOps,
        },
        DagNodeSpec {
            node_key: "regime_kernel_warmup".to_string(),
            job_kind: "regime.kernel.premarket_warmup".to_string(),
            lane: PriorityLane::MarketLifecycle,
        },
        DagNodeSpec {
            node_key: "green_light_card".to_string(),
            job_kind: "alert.digest.pre_market_green_light".to_string(),
            lane: PriorityLane::CriticalOps,
        },
    ];

    let edges = vec![
        // 3-broker auth fan-out -> margin_sync via DEGRADED_CONTINUE
        DagEdgeSpec {
            parent: "auth_dhan".to_string(),
            child: "margin_sync".to_string(),
            failure_policy: DagFailurePolicy::DegradedContinue,
        },
        DagEdgeSpec {
            parent: "auth_zerodha".to_string(),
            child: "margin_sync".to_string(),
            failure_policy: DagFailurePolicy::DegradedContinue,
        },
        DagEdgeSpec {
            parent: "auth_fyers".to_string(),
            child: "margin_sync".to_string(),
            failure_policy: DagFailurePolicy::DegradedContinue,
        },
        // Market-wide feeds -> margin_sync via HARD_BLOCK
        DagEdgeSpec {
            parent: "sync_instrument_masters".to_string(),
            child: "margin_sync".to_string(),
            failure_policy: DagFailurePolicy::HardBlock,
        },
        DagEdgeSpec {
            parent: "sync_ncl_span".to_string(),
            child: "margin_sync".to_string(),
            failure_policy: DagFailurePolicy::HardBlock,
        },
        DagEdgeSpec {
            parent: "sync_bans_corp_actions".to_string(),
            child: "margin_sync".to_string(),
            failure_policy: DagFailurePolicy::HardBlock,
        },
        // Convergence spine: margin_sync -> lane3_pause_check -> regime_kernel_warmup -> green_light_card
        DagEdgeSpec {
            parent: "margin_sync".to_string(),
            child: "lane3_pause_check".to_string(),
            failure_policy: DagFailurePolicy::HardBlock,
        },
        DagEdgeSpec {
            parent: "lane3_pause_check".to_string(),
            child: "regime_kernel_warmup".to_string(),
            failure_policy: DagFailurePolicy::HardBlock,
        },
        DagEdgeSpec {
            parent: "regime_kernel_warmup".to_string(),
            child: "green_light_card".to_string(),
            failure_policy: DagFailurePolicy::HardBlock,
        },
    ];

    DagDefinition {
        dag_name: "DAG_PRE_MARKET_READINESS".to_string(),
        trigger_dsl: PRE_MARKET_READINESS_CRON_DSL.to_string(),
        nodes,
        edges,
    }
}

/// Helper formatting IST seconds since midnight into `HH:MM:SS IST`.
#[must_use]
pub fn format_ist_sec(sec: u32) -> String {
    let clamped = sec % 86_400;
    let t = NaiveTime::from_num_seconds_from_midnight_opt(clamped, 0).unwrap_or(NaiveTime::MIN);
    format!("{:02}:{:02}:{:02} IST", t.hour(), t.minute(), t.second())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_rules::calendar::{HolidaySessionType, MarketCalendar, MarketHoliday};
    use tf_rules::lookup::BiTemporalRange;

    #[test]
    fn pre_market_holiday_and_degraded_continue() {
        let dag = build_pre_market_readiness_dag();
        let parsed = MarketCronExpr::parse(&dag.trigger_dsl).expect("parse DSL");
        let trading_day = NaiveDate::from_ymd_opt(2026, 4, 15).expect("wednesday");
        assert_eq!(parsed.resolve_ist_sec(trading_day), 8 * 3600 + 30 * 60);
        assert_eq!(
            format_ist_sec(parsed.resolve_ist_sec(trading_day)),
            "08:30:00 IST"
        );

        // Build calendar with a FULL_HOLIDAY on 2026-04-14 (Ambedkar Jayanti) and coverage through 2026-12-31.
        let mut cal = MarketCalendar::with_default_broker_windows(20261231);
        cal.holidays.push(MarketHoliday {
            exchange: RulesExchange::Nse,
            segment: MarketSegment::Fno,
            trading_date_yyyymmdd: 20260414,
            session_type: HolidaySessionType::FullHoliday,
            slots: Vec::new(),
            known_range: BiTemporalRange::unbounded_from(0),
            source_ref: "NSE_HOLIDAY_2026".to_string(),
        });

        // 1. Holiday short-circuits cleanly to SKIPPED_HOLIDAY + quiet P3 notice.
        let holiday = NaiveDate::from_ymd_opt(2026, 4, 14).expect("holiday");
        let holiday_decision =
            evaluate_dag_schedule(&dag, &cal, holiday).expect("holiday evaluated");
        assert!(matches!(
            holiday_decision,
            DagScheduleDecision::SkippedHoliday(HolidaySkipNotice {
                ref event_code,
                ref severity,
                ..
            }) if event_code == "WORKFLOW_HOLIDAY_DAG_SKIPPED" && severity == "P3"
        ));

        // 2. fails closed if calendar coverage < 30 days ahead.
        let short_cal = MarketCalendar::with_default_broker_windows(20260420);
        assert!(matches!(
            evaluate_dag_schedule(&dag, &short_cal, trading_day),
            Err(DagError::CalendarCoverage(_))
        ));

        // 3. Normal trading day returns Execute with valid topological order.
        let exec = evaluate_dag_schedule(&dag, &cal, trading_day).expect("trading day ok");
        assert!(matches!(
            exec,
            DagScheduleDecision::Execute {
                trigger_ist_sec: 30_600,
                ..
            }
        ));

        // 4. Single-broker auth failure (Fyers CAPTCHA) lets margin_sync run -> DEGRADED_SUCCEEDED.
        let mut states: HashMap<String, WorkflowJobState> = dag
            .nodes
            .iter()
            .map(|n| (n.node_key.clone(), WorkflowJobState::WaitingDeps))
            .collect();
        for key in [
            "auth_dhan",
            "auth_zerodha",
            "sync_instrument_masters",
            "sync_ncl_span",
            "sync_bans_corp_actions",
        ] {
            states.insert(key.to_string(), WorkflowJobState::Succeeded);
        }
        states.insert("auth_fyers".to_string(), WorkflowJobState::DeadLetter);

        let runnable = dag.runnable_nodes(&states);
        assert_eq!(runnable, vec!["margin_sync".to_string()]);
        for key in [
            "margin_sync",
            "lane3_pause_check",
            "regime_kernel_warmup",
            "green_light_card",
        ] {
            states.insert(key.to_string(), WorkflowJobState::Succeeded);
        }
        assert_eq!(dag.evaluate_state(&states), DagRunState::DegradedSucceeded);

        // 5. HARD_BLOCK failure (NCL SPAN sync failed) blocks margin_sync and fails the DAG.
        states.insert("sync_ncl_span".to_string(), WorkflowJobState::DeadLetter);
        states.insert("margin_sync".to_string(), WorkflowJobState::WaitingDeps);
        assert!(dag.runnable_nodes(&states).is_empty());
        assert_eq!(dag.evaluate_state(&states), DagRunState::Failed);
    }
}
