//! 4× `128 B`-cache-line-aligned `rtrb 0.3.1` SPSC rings isolating the C09 P-core kernel thread
//! from async I/O (`tf-p2-f4-t6`, C09 Sub-Spec §4.1, `#![forbid(unsafe_code)]`).

use core::mem::align_of;
use rtrb::{Consumer, Producer, RingBuffer};

use tf_kernel::command::KernelCommand;
use tf_kernel::event::KernelEvent;

/// Capacity of `inbound_events` ring (`kernel.ring.inbound_capacity = 65_536`).
pub const INBOUND_EVENTS_CAPACITY: usize = 65_536;
/// Capacity of critical `outbound_exec` lane (`kernel.ring.outbound_exec_capacity = 4_096`).
pub const OUTBOUND_EXEC_CAPACITY: usize = 4_096;
/// Capacity of `outbound_persist` lane (`kernel.ring.outbound_persist_capacity = 32_768`).
pub const OUTBOUND_PERSIST_CAPACITY: usize = 32_768;
/// Capacity of lossy drop-oldest `outbound_metrics` lane (`16_384`).
pub const OUTBOUND_METRICS_CAPACITY: usize = 16_384;

/// Cache-line-aligned (`128 B`) SPSC producer preventing Apple Silicon false sharing.
#[repr(C, align(128))]
pub struct AlignedProducer<T> {
    /// Underlying lock-free `rtrb` producer.
    pub inner: Producer<T>,
}

/// Cache-line-aligned (`128 B`) SPSC consumer preventing Apple Silicon false sharing.
#[repr(C, align(128))]
pub struct AlignedConsumer<T> {
    /// Underlying lock-free `rtrb` consumer.
    pub inner: Consumer<T>,
}

const _: () = {
    assert!(align_of::<AlignedProducer<u64>>() == 128);
    assert!(align_of::<AlignedConsumer<u64>>() == 128);
};

/// Lightweight metric sample exported on the lossy `outbound_metrics` ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KernelMetricSample {
    /// Monotonic kernel sequence ID.
    pub seq_id: u64,
    /// Step dispatch duration in nanoseconds.
    pub step_latency_ns: u64,
}

/// Kernel-thread-owned endpoints of all 4 SPSC rings.
pub struct KernelRingEnd {
    /// Inbound `KernelEvent` consumer (`65_536` slots).
    pub inbound_rx: AlignedConsumer<KernelEvent>,
    /// Outbound critical execution producer (`4_096` slots).
    pub exec_tx: AlignedProducer<KernelCommand>,
    /// Outbound async persistence producer (`32_768` slots).
    pub persist_tx: AlignedProducer<KernelCommand>,
    /// Outbound lossy metrics producer (`16_384` slots).
    pub metrics_tx: AlignedProducer<KernelMetricSample>,
    /// Count of dropped metrics samples when `outbound_metrics` filled.
    pub metrics_dropped: u64,
}

/// Tokio I/O shell-owned endpoints of all 4 SPSC rings.
pub struct ShellRingEnd {
    /// Inbound `KernelEvent` producer (`65_536` slots).
    pub inbound_tx: AlignedProducer<KernelEvent>,
    /// Outbound critical execution consumer (`4_096` slots).
    pub exec_rx: AlignedConsumer<KernelCommand>,
    /// Outbound async persistence consumer (`32_768` slots).
    pub persist_rx: AlignedConsumer<KernelCommand>,
    /// Outbound lossy metrics consumer (`16_384` slots).
    pub metrics_rx: AlignedConsumer<KernelMetricSample>,
}

impl KernelRingEnd {
    /// Non-blocking metrics push (`outbound_metrics` never stalls the P-core kernel thread).
    #[inline]
    pub fn push_metric_nonblocking(&mut self, sample: KernelMetricSample) {
        if self.metrics_tx.inner.push(sample).is_err() {
            self.metrics_dropped = self.metrics_dropped.saturating_add(1);
            metrics::counter!("tf_kernel_metrics_dropped_total").increment(1);
        }
    }
}

/// Allocate all 4× `128 B`-aligned SPSC ring pairs (`inbound_events`, `outbound_exec`,
/// `outbound_persist`, `outbound_metrics`).
#[must_use]
pub fn create_engine_rings() -> (KernelRingEnd, ShellRingEnd) {
    let (inbound_tx, inbound_rx) = RingBuffer::new(INBOUND_EVENTS_CAPACITY);
    let (exec_tx, exec_rx) = RingBuffer::new(OUTBOUND_EXEC_CAPACITY);
    let (persist_tx, persist_rx) = RingBuffer::new(OUTBOUND_PERSIST_CAPACITY);
    let (metrics_tx, metrics_rx) = RingBuffer::new(OUTBOUND_METRICS_CAPACITY);

    (
        KernelRingEnd {
            inbound_rx: AlignedConsumer { inner: inbound_rx },
            exec_tx: AlignedProducer { inner: exec_tx },
            persist_tx: AlignedProducer { inner: persist_tx },
            metrics_tx: AlignedProducer { inner: metrics_tx },
            metrics_dropped: 0,
        },
        ShellRingEnd {
            inbound_tx: AlignedProducer { inner: inbound_tx },
            exec_rx: AlignedConsumer { inner: exec_rx },
            persist_rx: AlignedConsumer { inner: persist_rx },
            metrics_rx: AlignedConsumer { inner: metrics_rx },
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_governance::kill_switch::KillMode;

    #[test]
    fn four_spsc_rings_honor_exact_capacities_128b_alignment_and_lossy_metrics() {
        assert_eq!(align_of::<AlignedProducer<KernelEvent>>(), 128);
        assert_eq!(align_of::<AlignedConsumer<KernelCommand>>(), 128);

        let (mut kernel_end, mut shell_end) = create_engine_rings();
        assert_eq!(shell_end.inbound_tx.inner.slots(), INBOUND_EVENTS_CAPACITY);
        assert_eq!(kernel_end.exec_tx.inner.slots(), OUTBOUND_EXEC_CAPACITY);
        assert_eq!(
            kernel_end.persist_tx.inner.slots(),
            OUTBOUND_PERSIST_CAPACITY
        );
        assert_eq!(
            kernel_end.metrics_tx.inner.slots(),
            OUTBOUND_METRICS_CAPACITY
        );

        let ev = KernelEvent::KillLatch {
            ts_ns: 1_000,
            seq_id: 1,
            mode: KillMode::HaltNewEntries,
            latch_epoch: 1,
        };
        assert!(shell_end.inbound_tx.inner.push(ev.clone()).is_ok());
        assert_eq!(kernel_end.inbound_rx.inner.pop().ok(), Some(ev));

        // Saturate outbound_metrics and verify zero stall + metrics_dropped increment.
        for seq in 0..(OUTBOUND_METRICS_CAPACITY as u64 + 5) {
            kernel_end.push_metric_nonblocking(KernelMetricSample {
                seq_id: seq,
                step_latency_ns: 950,
            });
        }
        assert_eq!(kernel_end.metrics_dropped, 5);
        assert_eq!(
            shell_end.metrics_rx.inner.slots(),
            OUTBOUND_METRICS_CAPACITY
        );
    }
}
