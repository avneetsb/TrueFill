//! Post-commit JetStream ACK wrapper over `app_pools::WritePool<PendingEvent>` (seam `S7`,
//! `tf-p1-f6-t2`).
//!
//! Each incoming event carries its payload alongside an [`AckHandle`] that is invoked ONLY AFTER
//! both the atomic disk rename (`fsync` + `rename`) AND catalog commit succeed.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use app_core::{AppError, AppResult};
use app_pools::WritePool;

/// Post-commit acknowledgement handle invoked strictly after durable storage + catalog commit.
#[derive(Clone)]
pub struct AckHandle {
    ack_fn: Arc<dyn Fn() -> AppResult<()> + Send + Sync>,
    acked: Arc<AtomicBool>,
}

impl std::fmt::Debug for AckHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AckHandle")
            .field("acked", &self.acked.load(Ordering::Acquire))
            .finish()
    }
}

impl AckHandle {
    /// Construct an ACK handle backed by a callback (e.g. JetStream `msg.ack()` or test spy).
    #[must_use]
    pub fn new(ack_fn: impl Fn() -> AppResult<()> + Send + Sync + 'static) -> Self {
        Self {
            ack_fn: Arc::new(ack_fn),
            acked: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Construct a test-observable ACK handle returning `(handle, counter)`.
    #[must_use]
    pub fn spy() -> (Self, Arc<AtomicUsize>) {
        let count = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&count);
        let handle = Self::new(move || {
            counter.fetch_add(1, Ordering::AcqRel);
            Ok(())
        });
        (handle, count)
    }

    /// Acknowledge the upstream message exactly once.
    pub fn ack(&self) -> AppResult<()> {
        if self
            .acked
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            (self.ack_fn)()?;
        }
        Ok(())
    }

    /// Returns `true` if [`Self::ack`] has already been called.
    #[must_use]
    pub fn is_acked(&self) -> bool {
        self.acked.load(Ordering::Acquire)
    }
}

/// Event held inside `WritePool<PendingEvent<P>>` awaiting durable flush + catalog commit.
#[derive(Debug)]
pub struct PendingEvent<P> {
    /// Event payload (e.g. `TickL5`).
    pub payload: P,
    /// Upstream broker/JetStream ACK handle fired strictly after commit.
    pub ack_handle: AckHandle,
}

impl<P> PendingEvent<P> {
    /// Wrap a payload with its post-commit [`AckHandle`].
    #[must_use]
    pub const fn new(payload: P, ack_handle: AckHandle) -> Self {
        Self {
            payload,
            ack_handle,
        }
    }
}

/// Convenience wrapper spawning an `app_pools::WritePool<PendingEvent<P>>` that commits each batch
/// via `commit_fn` and acknowledges handles ONLY when `commit_fn` returns `Ok(())`.
pub struct PostCommitWritePool<P: Send + 'static> {
    inner: WritePool<PendingEvent<P>>,
}

impl<P: Send + 'static> PostCommitWritePool<P> {
    /// Spawn a bounded post-commit writer backed by [`app_pools::WritePool`].
    pub fn spawn<F, Fut>(
        capacity: usize,
        batch_size: usize,
        flush_interval: Duration,
        mut commit_fn: F,
    ) -> Self
    where
        F: FnMut(Vec<P>) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = AppResult<()>> + Send,
    {
        let inner = WritePool::spawn(
            capacity,
            batch_size,
            flush_interval,
            move |batch: Vec<PendingEvent<P>>| {
                let mut payloads = Vec::with_capacity(batch.len());
                let mut handles = Vec::with_capacity(batch.len());
                for item in batch {
                    payloads.push(item.payload);
                    handles.push(item.ack_handle);
                }
                let fut = commit_fn(payloads);
                async move {
                    fut.await?;
                    for handle in handles {
                        handle.ack()?;
                    }
                    Ok(())
                }
            },
        );
        Self { inner }
    }

    /// Submit one [`PendingEvent`] with backpressure timeout, returning ownership on timeout.
    pub async fn submit_or_return(
        &self,
        event: PendingEvent<P>,
        timeout: Duration,
    ) -> Result<(), (PendingEvent<P>, AppError)> {
        self.inner.submit_or_return(event, timeout).await
    }

    /// Drain all queued events and shut down cleanly.
    pub async fn shutdown(self) -> AppResult<()> {
        self.inner.shutdown().await
    }
}
