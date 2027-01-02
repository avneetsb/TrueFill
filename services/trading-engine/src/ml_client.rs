//! Bounded `5_000 µs` remote ML inference bridge stamping exact `MlResponse` or `MlTimeout`
//! events into `TFWL` WAL for bit-exact deterministic replay (`tf-p2-f4-t6`).

use std::time::{Duration, Instant};

use async_trait::async_trait;
use tf_core::InstrumentKey;
use tf_kernel::event::{KernelEvent, MlDecisionSignal};
use uuid::Uuid;

/// Hard remote ML inference timeout (`5_000 µs = 5 ms`) matching kernel `tf-p2-f4-t6`.
pub const ML_INFERENCE_TIMEOUT_MICROS: u64 = 5_000;

/// Async port abstracting remote `ml-service:3001` inference calls.
#[async_trait]
pub trait MlInferenceClient: Send + Sync {
    /// Request a deterministic ML decision signal for `(strategy_slot, instrument_key)`.
    async fn infer(
        &self,
        request_id: Uuid,
        strategy_slot: u8,
        instrument_key: InstrumentKey,
    ) -> Result<MlDecisionSignal, String>;
}

/// Invoke `client.infer(...)` bounded strictly at `timeout_us` (default `5_000 µs`), producing
/// a WAL-recordable `KernelEvent::MlResponse` on success or `KernelEvent::MlTimeout` on timeout/error.
#[allow(clippy::too_many_arguments)]
pub async fn request_ml_bounded<C: MlInferenceClient>(
    client: &C,
    request_id: Uuid,
    strategy_slot: u8,
    instrument_key: InstrumentKey,
    ts_ns: i64,
    seq_id: u64,
    timeout_us: u64,
) -> KernelEvent {
    let start = Instant::now();
    let budget = Duration::from_micros(timeout_us.max(1));
    match tokio::time::timeout(
        budget,
        client.infer(request_id, strategy_slot, instrument_key),
    )
    .await
    {
        Ok(Ok(signal)) => KernelEvent::MlResponse {
            ts_ns,
            seq_id,
            request_id,
            signal,
        },
        Ok(Err(_)) | Err(_) => {
            let elapsed_us = u32::try_from(start.elapsed().as_micros()).unwrap_or(u32::MAX);
            KernelEvent::MlTimeout {
                ts_ns,
                seq_id,
                request_id,
                elapsed_us: elapsed_us.max(u32::try_from(timeout_us).unwrap_or(5_000)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_oms::fsm::Side;

    struct SlowClient {
        delay_ms: u64,
    }

    #[async_trait]
    impl MlInferenceClient for SlowClient {
        async fn infer(
            &self,
            _request_id: Uuid,
            strategy_slot: u8,
            instrument_key: InstrumentKey,
        ) -> Result<MlDecisionSignal, String> {
            if self.delay_ms > 0 {
                tokio::time::sleep(Duration::from_millis(self.delay_ms)).await;
            }
            Ok(MlDecisionSignal {
                strategy_slot,
                instrument_key,
                confidence_bps: 8_200,
                side: Some(Side::Buy),
            })
        }
    }

    #[tokio::test]
    async fn records_ml_response_within_5ms_and_ml_timeout_when_exceeded() {
        let fast = SlowClient { delay_ms: 0 };
        let req_id = Uuid::from_bytes([1u8; 16]);
        let ok_ev = request_ml_bounded(
            &fast,
            req_id,
            2,
            InstrumentKey(9),
            100_000,
            10,
            ML_INFERENCE_TIMEOUT_MICROS,
        )
        .await;
        assert!(matches!(ok_ev, KernelEvent::MlResponse { .. }));

        let slow = SlowClient { delay_ms: 25 };
        let timeout_ev = request_ml_bounded(
            &slow,
            req_id,
            2,
            InstrumentKey(9),
            105_000,
            11,
            ML_INFERENCE_TIMEOUT_MICROS,
        )
        .await;
        assert!(matches!(
            timeout_ev,
            KernelEvent::MlTimeout { elapsed_us, .. } if elapsed_us >= 5_000
        ));
    }
}
