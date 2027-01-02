//! Lane 3 cooperative preemption supervisor (`08:40` soft-stop, `08:45` hard pause,
//! `MEMORYPRESSURE_CRITICAL`, NVMe `< 15.0%` / `>= 17.0%` hysteresis, and `0 s -> +30 s SIGTERM
//! -> +40 s SIGKILL` escalation timeline).

use crate::worker::{PriorityLane, WorkflowJobStore};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;
use uuid::Uuid;

/// Core NATS subject for sub-10ms Lane 3 control commands.
pub const LANE3_CONTROL_SUBJECT: &str = "tf.jobs.control.3";

/// Prometheus gauge tracking active Lane 3 jobs during live market hours.
pub const METRIC_LANE3_ACTIVE_DURING_MARKET: &str = "tf_workflow_lane3_active_during_market";

/// NVMe free-space pause threshold (`15.00%` expressed in integer basis points).
pub const NVME_PAUSE_THRESHOLD_BPS: u16 = 1_500;

/// NVMe free-space resume hysteresis threshold (`17.00%` expressed in integer basis points).
pub const NVME_RESUME_THRESHOLD_BPS: u16 = 1_700;

/// Cooperative checkpoint flush grace window (`30 s`) before escalating to `SIGTERM`.
pub const PREEMPT_COOPERATIVE_GRACE_SECS: u64 = 30;

/// Additional wait (`10 s`, total `+40 s`) after `SIGTERM` before escalating to `SIGKILL`.
pub const PREEMPT_SIGTERM_TO_SIGKILL_SECS: u64 = 10;

/// Trigger that initiated Lane 3 preemption.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PreemptTrigger {
    /// `08:40 IST` (`JOB_AUTOFACTORY_PRE_OPEN_SOFT_STOP`).
    PreOpenSoftStop0840,
    /// `08:45 IST` (`NSE_OPEN-30m`) hard pause.
    HardPause0845,
    /// macOS `MEMORYPRESSURE_CRITICAL` telemetry event from compute engine.
    MemoryPressureCritical,
    /// NVMe free space dropped below `15.00%` (`free_pct_bps < 1500`).
    NvmeLowSpace {
        /// Observed NVMe free space percentage in basis points (`100 = 1.00%`).
        free_pct_bps: u16,
    },
}

/// OS process signal dispatched during preemption escalation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OsSignal {
    /// Graceful termination signal sent at `t = +30 s`.
    SigTerm,
    /// Forced termination signal sent at `t = +40 s`.
    SigKill,
}

/// Alert severity emitted if Lane 3 fails cooperative pause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PreemptAlertSeverity {
    /// Escalated to `P0` if Lane 3 RSS persists at `08:50 IST`.
    P0,
    /// Default `P2` alert when `SIGKILL` escalation fires.
    P2,
}

/// Errors returned by preemption supervisor dependencies.
#[derive(Debug, Error)]
pub enum PreemptError {
    /// Store mutation failed.
    #[error("preempt store error: {0}")]
    Store(String),
    /// Control broadcast failed.
    #[error("control broadcast error: {0}")]
    Broadcast(String),
    /// OS signal dispatch failed.
    #[error("signal dispatch error: {0}")]
    Signal(String),
}

/// Injectable OS signal sender port (prevents real signals or sleeps during unit tests).
#[async_trait]
pub trait SignalSender: Send + Sync {
    /// Send `signal` to operating-system process `pid`.
    async fn send_signal(&self, pid: u32, signal: OsSignal) -> Result<(), PreemptError>;
}

/// Injectable control bus broadcaster for `tf.jobs.control.3`.
#[async_trait]
pub trait ControlBroadcaster: Send + Sync {
    /// Broadcast a JSON control command on `subject`.
    async fn publish_control(
        &self,
        subject: &str,
        payload: serde_json::Value,
    ) -> Result<(), PreemptError>;
}

/// Injectable worker liveness probe checking whether the target job flushed to `PAUSED`.
#[async_trait]
pub trait WorkerLiveness: Send + Sync {
    /// Returns `true` if the worker is still running (has not flushed checkpoint / exited).
    async fn is_worker_alive(&self, job_id: Uuid, pid: u32) -> bool;
}

/// Injectable monotonic clock/sleeper enabling exact `0/30/40 s` unit verification in `< 1 ms`.
#[async_trait]
pub trait PreemptClock: Send + Sync {
    /// Elapsed seconds on the supervisor's monotonic clock.
    fn elapsed_secs(&self) -> u64;
    /// Advance/sleep for `duration`.
    async fn sleep(&self, duration: Duration);
}

/// Production Tokio monotonic clock.
pub struct TokioPreemptClock {
    origin: tokio::time::Instant,
}

impl Default for TokioPreemptClock {
    fn default() -> Self {
        Self {
            origin: tokio::time::Instant::now(),
        }
    }
}

#[async_trait]
impl PreemptClock for TokioPreemptClock {
    fn elapsed_secs(&self) -> u64 {
        self.origin.elapsed().as_secs()
    }

    async fn sleep(&self, duration: Duration) {
        tokio::time::sleep(duration).await;
    }
}

/// Hysteresis state machine guarding NVMe free space (`< 15.0%` pause, `>= 17.0%` resume).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NvmeHeadroomGuard {
    paused: bool,
}

impl NvmeHeadroomGuard {
    /// Feed a new NVMe free-space reading in basis points (`1500 = 15.00%`) and return whether
    /// NVMe-heavy jobs MUST be paused.
    pub fn update(&mut self, free_pct_bps: u16) -> bool {
        if !self.paused && free_pct_bps < NVME_PAUSE_THRESHOLD_BPS {
            self.paused = true;
        } else if self.paused && free_pct_bps >= NVME_RESUME_THRESHOLD_BPS {
            self.paused = false;
        }
        self.paused
    }

    /// Current guard state (`true` = low-space guard active).
    #[must_use]
    pub const fn is_paused(&self) -> bool {
        self.paused
    }
}

/// Result of one Lane 3 preemption execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreemptOutcome {
    /// Target job UUID.
    pub job_id: Uuid,
    /// `true` if worker exited cleanly within the `30 s` cooperative grace window.
    pub stopped_cooperatively: bool,
    /// Timestamp (elapsed seconds) when `SIGTERM` was sent, if escalated.
    pub sigterm_sent_at_secs: Option<u64>,
    /// Timestamp (elapsed seconds) when `SIGKILL` was sent, if escalated.
    pub sigkill_sent_at_secs: Option<u64>,
    /// Whether the worker's `lease_token` had to be forcibly revoked.
    pub lease_revoked: bool,
    /// Emitted alert severity (`P2` on `SIGKILL`, `P0` if persistent at `08:50 IST`).
    pub alert_severity: Option<PreemptAlertSeverity>,
}

/// Supervisor orchestrating cooperative Lane 3 preemption and escalation.
pub struct Lane3PreemptionSupervisor<S, B, L, C> {
    signal_sender: Arc<S>,
    broadcaster: Arc<B>,
    liveness: Arc<L>,
    clock: Arc<C>,
}

impl<S, B, L, C> Lane3PreemptionSupervisor<S, B, L, C>
where
    S: SignalSender,
    B: ControlBroadcaster,
    L: WorkerLiveness,
    C: PreemptClock,
{
    /// Construct a preemption supervisor from injected ports.
    #[must_use]
    pub fn new(
        signal_sender: Arc<S>,
        broadcaster: Arc<B>,
        liveness: Arc<L>,
        clock: Arc<C>,
    ) -> Self {
        Self {
            signal_sender,
            broadcaster,
            liveness,
            clock,
        }
    }

    /// Execute the exact `0 s -> +30 s SIGTERM -> +40 s SIGKILL` Lane 3 preemption sequence.
    #[allow(clippy::too_many_arguments)]
    pub async fn preempt_worker<J, F>(
        &self,
        store: &J,
        job_id: Uuid,
        pid: u32,
        trigger: PreemptTrigger,
        after_0850_ist: bool,
        revoke_lease: F,
    ) -> Result<PreemptOutcome, PreemptError>
    where
        J: WorkflowJobStore,
        F: AsyncFnOnce(Uuid),
    {
        metrics::gauge!(METRIC_LANE3_ACTIVE_DURING_MARKET).set(1.0);

        store
            .request_pause_lane(PriorityLane::HeavyResearch)
            .await
            .map_err(|e| PreemptError::Store(e.to_string()))?;

        self.broadcaster
            .publish_control(
                LANE3_CONTROL_SUBJECT,
                serde_json::json!({
                    "cmd": "PAUSE_LANE",
                    "lane": PriorityLane::HeavyResearch.as_i16(),
                    "job_id": job_id,
                    "trigger": trigger,
                }),
            )
            .await?;

        // Wait up to 30 s cooperative grace window (polled in 5 s slices for prompt exit detection).
        let grace_end = self.clock.elapsed_secs() + PREEMPT_COOPERATIVE_GRACE_SECS;
        while self.clock.elapsed_secs() < grace_end {
            if !self.liveness.is_worker_alive(job_id, pid).await {
                metrics::gauge!(METRIC_LANE3_ACTIVE_DURING_MARKET).set(0.0);
                return Ok(PreemptOutcome {
                    job_id,
                    stopped_cooperatively: true,
                    sigterm_sent_at_secs: None,
                    sigkill_sent_at_secs: None,
                    lease_revoked: false,
                    alert_severity: None,
                });
            }
            let remaining = grace_end.saturating_sub(self.clock.elapsed_secs());
            self.clock
                .sleep(Duration::from_secs(remaining.min(5)))
                .await;
        }

        if !self.liveness.is_worker_alive(job_id, pid).await {
            metrics::gauge!(METRIC_LANE3_ACTIVE_DURING_MARKET).set(0.0);
            return Ok(PreemptOutcome {
                job_id,
                stopped_cooperatively: true,
                sigterm_sent_at_secs: None,
                sigkill_sent_at_secs: None,
                lease_revoked: false,
                alert_severity: None,
            });
        }

        // t = +30 s -> escalate to SIGTERM.
        let sigterm_at = self.clock.elapsed_secs();
        self.signal_sender
            .send_signal(pid, OsSignal::SigTerm)
            .await?;

        let sigkill_deadline = sigterm_at + PREEMPT_SIGTERM_TO_SIGKILL_SECS;
        while self.clock.elapsed_secs() < sigkill_deadline {
            if !self.liveness.is_worker_alive(job_id, pid).await {
                metrics::gauge!(METRIC_LANE3_ACTIVE_DURING_MARKET).set(0.0);
                return Ok(PreemptOutcome {
                    job_id,
                    stopped_cooperatively: false,
                    sigterm_sent_at_secs: Some(sigterm_at),
                    sigkill_sent_at_secs: None,
                    lease_revoked: false,
                    alert_severity: Some(PreemptAlertSeverity::P2),
                });
            }
            let remaining = sigkill_deadline.saturating_sub(self.clock.elapsed_secs());
            self.clock
                .sleep(Duration::from_secs(remaining.min(5)))
                .await;
        }

        if !self.liveness.is_worker_alive(job_id, pid).await {
            metrics::gauge!(METRIC_LANE3_ACTIVE_DURING_MARKET).set(0.0);
            return Ok(PreemptOutcome {
                job_id,
                stopped_cooperatively: false,
                sigterm_sent_at_secs: Some(sigterm_at),
                sigkill_sent_at_secs: None,
                lease_revoked: false,
                alert_severity: Some(PreemptAlertSeverity::P2),
            });
        }

        // t = +40 s -> escalate to SIGKILL + revoke lease_token + emit P2 (or P0 at 08:50 IST).
        let sigkill_at = self.clock.elapsed_secs();
        self.signal_sender
            .send_signal(pid, OsSignal::SigKill)
            .await?;
        revoke_lease(job_id).await;
        metrics::gauge!(METRIC_LANE3_ACTIVE_DURING_MARKET).set(0.0);

        let severity = if after_0850_ist {
            PreemptAlertSeverity::P0
        } else {
            PreemptAlertSeverity::P2
        };

        Ok(PreemptOutcome {
            job_id,
            stopped_cooperatively: false,
            sigterm_sent_at_secs: Some(sigterm_at),
            sigkill_sent_at_secs: Some(sigkill_at),
            lease_revoked: true,
            alert_severity: Some(severity),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worker::{
        CatchUpPolicy, InMemoryWorkflowJobStore, NewWorkflowJobSpec, WorkflowClaimRequest,
        WorkflowJobState,
    };
    use chrono::{Duration as ChronoDuration, Utc};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use tokio::sync::Mutex;

    struct FakeClock(AtomicU64);

    #[async_trait]
    impl PreemptClock for FakeClock {
        fn elapsed_secs(&self) -> u64 {
            self.0.load(Ordering::SeqCst)
        }

        async fn sleep(&self, duration: Duration) {
            self.0.fetch_add(duration.as_secs(), Ordering::SeqCst);
        }
    }

    struct RecordingSignals {
        clock: Arc<FakeClock>,
        events: Mutex<Vec<(u64, u32, OsSignal)>>,
    }

    #[async_trait]
    impl SignalSender for RecordingSignals {
        async fn send_signal(&self, pid: u32, signal: OsSignal) -> Result<(), PreemptError> {
            self.events
                .lock()
                .await
                .push((self.clock.elapsed_secs(), pid, signal));
            Ok(())
        }
    }

    struct RecordingBus {
        messages: Mutex<Vec<(String, serde_json::Value)>>,
    }

    #[async_trait]
    impl ControlBroadcaster for RecordingBus {
        async fn publish_control(
            &self,
            subject: &str,
            payload: serde_json::Value,
        ) -> Result<(), PreemptError> {
            self.messages
                .lock()
                .await
                .push((subject.to_string(), payload));
            Ok(())
        }
    }

    struct StubLiveness(AtomicBool);

    #[async_trait]
    impl WorkerLiveness for StubLiveness {
        async fn is_worker_alive(&self, _job_id: Uuid, _pid: u32) -> bool {
            self.0.load(Ordering::SeqCst)
        }
    }

    #[tokio::test]
    async fn grace_30s_then_sigkill_40s() {
        let store = Arc::new(InMemoryWorkflowJobStore::default());
        let now = Utc::now();
        let job = store
            .enqueue_workflow(NewWorkflowJobSpec {
                job_kind: "autofactory".to_string(),
                lane: PriorityLane::HeavyResearch,
                initial_state: WorkflowJobState::Queued,
                dag_run_id: None,
                node_key: None,
                idempotency_key: "lane3-preempt-1".to_string(),
                payload_json: serde_json::json!({}),
                market_trigger_spec: None,
                catch_up_policy: CatchUpPolicy::CoalesceLatest,
                max_attempts: 3,
                requires_nvme_headroom: false,
                run_after: now - ChronoDuration::seconds(1),
            })
            .await
            .expect("enqueue");
        let claimed = store
            .claim_next_workflow(
                &WorkflowClaimRequest {
                    lanes: vec![PriorityLane::HeavyResearch],
                    worker_id: "research-worker-1".to_string(),
                    lease_secs: 90,
                    nvme_low_space_guard_active: false,
                },
                &["autofactory".to_string()],
                now,
            )
            .await
            .expect("claim")
            .expect("claimed");
        assert_eq!(claimed.lease_token, 1);

        let clock = Arc::new(FakeClock(AtomicU64::new(0)));
        let signals = Arc::new(RecordingSignals {
            clock: Arc::clone(&clock),
            events: Mutex::new(Vec::new()),
        });
        let bus = Arc::new(RecordingBus {
            messages: Mutex::new(Vec::new()),
        });
        let liveness = Arc::new(StubLiveness(AtomicBool::new(true)));

        let sup = Lane3PreemptionSupervisor::new(
            Arc::clone(&signals),
            Arc::clone(&bus),
            Arc::clone(&liveness),
            Arc::clone(&clock),
        );

        let store_ref = Arc::clone(&store);
        let outcome = sup
            .preempt_worker(
                store.as_ref(),
                job.job_id,
                42_424,
                PreemptTrigger::HardPause0845,
                false,
                async move |id| {
                    let _ = store_ref.revoke_lease(id).await;
                },
            )
            .await
            .expect("preempt ok");

        assert!(!outcome.stopped_cooperatively);
        assert_eq!(outcome.sigterm_sent_at_secs, Some(30));
        assert_eq!(outcome.sigkill_sent_at_secs, Some(40));
        assert!(outcome.lease_revoked);
        assert_eq!(outcome.alert_severity, Some(PreemptAlertSeverity::P2));

        // Verify broadcast on tf.jobs.control.3 and exact signal timeline.
        let msgs = bus.messages.lock().await;
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].0, LANE3_CONTROL_SUBJECT);
        assert_eq!(msgs[0].1["cmd"], "PAUSE_LANE");

        let evs = signals.events.lock().await;
        assert_eq!(
            *evs,
            vec![
                (30, 42_424, OsSignal::SigTerm),
                (40, 42_424, OsSignal::SigKill),
            ]
        );

        // Lease token was incremented (revoked) and pause_requested set.
        let updated = store
            .get_workflow(job.job_id)
            .await
            .expect("get")
            .expect("row");
        assert!(updated.pause_requested);
        assert_eq!(updated.lease_token, 2);
        assert_eq!(updated.state, WorkflowJobState::Paused);

        // Verify NVMe < 15.0% pause / >= 17.0% resume hysteresis.
        let mut guard = NvmeHeadroomGuard::default();
        assert!(!guard.update(1800));
        assert!(guard.update(1490));
        assert!(guard.update(1650)); // stays paused in hysteresis band
        assert!(!guard.update(1700)); // resumes at >= 17.00%
    }
}
