//! Bijective 22-char `client_order_id` <-> 18-char `broker_tag` codec & overflow-safe
//! sequence generator (`tf-p2-f1-t2`), reusing [`tf_core::codec`] primitives.

pub use tf_core::codec::{
    BROKER_TAG_LEN, BrokerTag18, CLIENT_ORDER_ID_LEN, ClientOrderId, CodecError,
};

/// Maximum valid 8-digit sequence before hitting the overflow sentinel (`99_999_999`).
pub const MAX_ORDER_SEQUENCE: u32 = 99_999_998;

/// Sentinel sequence triggering `OmsIdError::SequenceExhausted` (`HALT_NEW_ENTRIES`).
pub const OVERFLOW_SEQUENCE_SENTINEL: u32 = 99_999_999;

/// Errors emitted by OMS order-ID generation and raw byte-array codec wrappers.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OmsIdError {
    /// Underlying `tf-core` format or length violation.
    #[error("codec error: {0}")]
    Codec(#[from] CodecError),
    /// Per-session 8-digit sequence reached `99_999_999` overflow sentinel.
    #[error("order sequence exhausted at sentinel {OVERFLOW_SEQUENCE_SENTINEL}; halt new entries")]
    SequenceExhausted,
}

/// Zero-allocation encode `[u8; 22]` (`TF-{m}-{d5}-{s2}-{q8}`) -> `[u8; 18]` (`TF{m}{d5}{s2}{q8}`).
pub fn encode_broker_tag(
    cid: &[u8; CLIENT_ORDER_ID_LEN],
) -> Result<[u8; BROKER_TAG_LEN], CodecError> {
    let s = core::str::from_utf8(cid).map_err(|_| CodecError::InvalidFormat)?;
    let parsed: ClientOrderId = s.parse()?;
    let tag = tf_core::codec::encode_broker_tag(&parsed);
    let mut out = [0u8; BROKER_TAG_LEN];
    out.copy_from_slice(tag.as_str().as_bytes());
    Ok(out)
}

/// Zero-allocation decode `[u8; 18]` (`TF{m}{d5}{s2}{q8}`) -> `[u8; 22]` (`TF-{m}-{d5}-{s2}-{q8}`).
pub fn decode_broker_tag(
    tag: &[u8; BROKER_TAG_LEN],
) -> Result<[u8; CLIENT_ORDER_ID_LEN], CodecError> {
    let s = core::str::from_utf8(tag).map_err(|_| CodecError::InvalidFormat)?;
    let parsed: BrokerTag18 = s.parse()?;
    let cid = tf_core::codec::decode_broker_tag(&parsed)?;
    let mut out = [0u8; CLIENT_ORDER_ID_LEN];
    out.copy_from_slice(cid.as_str().as_bytes());
    Ok(out)
}

/// Deterministic per-shard monotonic order ID generator enforcing the `99_999_999` overflow guard.
#[derive(Clone, Debug)]
pub struct OrderIdGenerator {
    mode: char,
    epoch_day_5: u32,
    shard_2: u8,
    next_seq: u32,
}

impl OrderIdGenerator {
    /// Construct a generator starting at `start_seq` (`0..=99_999_998`).
    pub fn new(
        mode: char,
        epoch_day_5: u32,
        shard_2: u8,
        start_seq: u32,
    ) -> Result<Self, OmsIdError> {
        if !matches!(mode, 'L' | 'P' | 'B' | 'O') {
            return Err(OmsIdError::Codec(CodecError::InvalidMode(mode)));
        }
        if epoch_day_5 > 99_999 || shard_2 > 99 {
            return Err(OmsIdError::Codec(CodecError::InvalidFormat));
        }
        Ok(Self {
            mode,
            epoch_day_5,
            shard_2,
            next_seq: start_seq,
        })
    }

    /// Issue the next `(ClientOrderId, BrokerTag18)` pair, failing closed at `99_999_999`.
    pub fn next_id(&mut self) -> Result<(ClientOrderId, BrokerTag18), OmsIdError> {
        if self.next_seq >= OVERFLOW_SEQUENCE_SENTINEL {
            return Err(OmsIdError::SequenceExhausted);
        }
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let cid = ClientOrderId::from_parts(self.mode, self.epoch_day_5, self.shard_2, seq)?;
        let tag = cid.to_broker_tag();
        Ok((cid, tag))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bijective_bytes_and_sequence_overflow_sentinel() {
        let mut id_gen = OrderIdGenerator::new('L', 20_456, 1, 42).expect("gen");
        let (cid, tag) = id_gen.next_id().expect("id");
        assert_eq!(cid.as_str(), "TF-L-20456-01-00000042");
        assert_eq!(tag.as_str(), "TFL204560100000042");

        let mut cid_bytes = [0u8; 22];
        cid_bytes.copy_from_slice(cid.as_str().as_bytes());
        let encoded = encode_broker_tag(&cid_bytes).expect("encode");
        assert_eq!(&encoded, b"TFL204560100000042");
        let decoded = decode_broker_tag(&encoded).expect("decode");
        assert_eq!(decoded, cid_bytes);

        let mut near_limit =
            OrderIdGenerator::new('P', 20_456, 2, MAX_ORDER_SEQUENCE).expect("gen");
        assert!(near_limit.next_id().is_ok());
        assert_eq!(near_limit.next_id(), Err(OmsIdError::SequenceExhausted));
    }
}
