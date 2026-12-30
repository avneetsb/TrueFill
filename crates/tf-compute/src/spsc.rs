//! Cache-line-isolated `128 B` Apple Silicon SPSC ring buffer wrapping `rtrb` (`tf-p3-f2-t2`).

use rtrb::{Consumer, Producer, RingBuffer};

/// Wrapper aligned strictly to `128` bytes (Apple Silicon M-series L1/L2 cache-line size)
/// eliminating false sharing between P-core producer and consumer threads.
#[repr(C, align(128))]
#[derive(Debug)]
pub struct CachePadded128<T>(pub T);

const _: () = {
    assert!(core::mem::align_of::<CachePadded128<u64>>() == 128);
    assert!(core::mem::size_of::<CachePadded128<u64>>() == 128);
};

/// `128 B`-aligned SPSC producer handle.
pub struct SpscProducer128<T> {
    inner: CachePadded128<Producer<T>>,
}

/// `128 B`-aligned SPSC consumer handle.
pub struct SpscConsumer128<T> {
    inner: CachePadded128<Consumer<T>>,
}

impl<T> SpscProducer128<T> {
    /// Non-blocking push returning `Err(item)` if ring is full.
    #[inline]
    pub fn try_push(&mut self, item: T) -> Result<(), T> {
        self.inner.0.push(item).map_err(|e| match e {
            rtrb::PushError::Full(v) => v,
        })
    }

    /// Available writable slots.
    #[inline]
    #[must_use]
    pub fn slots(&self) -> usize {
        self.inner.0.slots()
    }
}

impl<T> SpscConsumer128<T> {
    /// Non-blocking pop returning `None` if ring is empty.
    #[inline]
    pub fn try_pop(&mut self) -> Option<T> {
        self.inner.0.pop().ok()
    }

    /// Available readable items.
    #[inline]
    #[must_use]
    pub fn slots(&self) -> usize {
        self.inner.0.slots()
    }
}

/// Factory creating a cache-line-isolated `128 B`-aligned `(Producer, Consumer)` pair.
pub struct SpscRing128;

impl SpscRing128 {
    /// Allocate a bounded lock-free SPSC ring of `capacity` elements (`>= 1`).
    #[must_use]
    pub fn channel<T>(capacity: usize) -> (SpscProducer128<T>, SpscConsumer128<T>) {
        let (tx, rx) = RingBuffer::new(capacity.max(1));
        (
            SpscProducer128 {
                inner: CachePadded128(tx),
            },
            SpscConsumer128 {
                inner: CachePadded128(rx),
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spsc_ring_128_is_aligned_and_preserves_fifo_order() {
        assert_eq!(core::mem::align_of::<SpscProducer128<u64>>(), 128);
        assert_eq!(core::mem::align_of::<SpscConsumer128<u64>>(), 128);

        let (mut tx, mut rx) = SpscRing128::channel::<u64>(4);
        for v in 1..=4 {
            assert_eq!(tx.try_push(v), Ok(()));
        }
        assert_eq!(tx.try_push(5), Err(5));

        let mut popped = Vec::new();
        while let Some(v) = rx.try_pop() {
            popped.push(v);
        }
        assert_eq!(popped, vec![1, 2, 3, 4]);
    }
}
