//! BLAKE3-derived 4-stream `ChaCha8Rng` PRNG and `word_pos: [u128; 4]` checkpoint continuity
//! (`tf-p2-f4-t4`, `FR-C09-03`, `PRE-C09-02`).

use blake3::Hasher;
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::SeedableRng;
use uuid::Uuid;

/// Stream 0: C02 L5 simulator empirical RTT sampling.
pub const RNG_STREAM_SIM_RTT: usize = 0;
/// Stream 1: C02 optional stochastic passive queue fill draw.
pub const RNG_STREAM_SIM_QUEUE: usize = 1;
/// Stream 2: C03 SEBI 4-snapshot intraday peak-margin timestamp sampling.
pub const RNG_STREAM_RMS_PEAK: usize = 2;
/// Stream 3: C04 randomized strategy tie-breaking.
pub const RNG_STREAM_STRATEGY: usize = 3;
/// Total orthogonal ChaCha8 streams inside `KernelState`.
pub const KERNEL_RNG_STREAM_COUNT: usize = 4;

/// Derive 4 orthogonal `ChaCha8Rng` streams from `blake3(run_id || user_seed.to_le_bytes())`
/// with `set_stream(0..=3)` matching C09 Sub-Spec §3.1 verbatim.
#[must_use]
pub fn init_kernel_rng_streams(
    run_id: Uuid,
    user_seed: u64,
) -> [ChaCha8Rng; KERNEL_RNG_STREAM_COUNT] {
    let mut hasher = Hasher::new();
    hasher.update(run_id.as_bytes());
    hasher.update(&user_seed.to_le_bytes());
    let seed_bytes: [u8; 32] = *hasher.finalize().as_bytes();

    core::array::from_fn(|stream_id| {
        let mut rng = ChaCha8Rng::from_seed(seed_bytes);
        rng.set_stream(stream_id as u64);
        rng
    })
}

/// Capture exact `get_word_pos() -> u128` across all 4 streams for checkpoint serialization.
#[must_use]
pub fn capture_word_positions(
    streams: &[ChaCha8Rng; KERNEL_RNG_STREAM_COUNT],
) -> [u128; KERNEL_RNG_STREAM_COUNT] {
    core::array::from_fn(|i| streams[i].get_word_pos())
}

/// Reconstruct all 4 `ChaCha8Rng` streams at exact saved `word_pos` offsets so crash recovery
/// produces bit-for-bit identical future random sequences.
#[must_use]
pub fn restore_rng_streams(
    run_id: Uuid,
    user_seed: u64,
    word_pos: [u128; KERNEL_RNG_STREAM_COUNT],
) -> [ChaCha8Rng; KERNEL_RNG_STREAM_COUNT] {
    let mut streams = init_kernel_rng_streams(run_id, user_seed);
    for i in 0..KERNEL_RNG_STREAM_COUNT {
        streams[i].set_word_pos(word_pos[i]);
    }
    streams
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand_chacha::rand_core::Rng;

    #[test]
    fn four_streams_are_orthogonal_and_word_pos_restore_is_bit_exact() {
        let run_id = Uuid::from_bytes([0x42; 16]);
        let mut s_orig = init_kernel_rng_streams(run_id, 20_261_230);

        // Advance each stream by different counts to verify strict orthogonality.
        let mut drawn_0 = Vec::new();
        for _ in 0..17 {
            drawn_0.push(s_orig[RNG_STREAM_SIM_RTT].next_u64());
        }
        for _ in 0..5 {
            let _ = s_orig[RNG_STREAM_SIM_QUEUE].next_u64();
        }
        for _ in 0..31 {
            let _ = s_orig[RNG_STREAM_RMS_PEAK].next_u64();
        }
        for _ in 0..3 {
            let _ = s_orig[RNG_STREAM_STRATEGY].next_u64();
        }

        // Verify streams produce distinct sequences (orthogonal 64-bit nonce streams).
        let fresh = init_kernel_rng_streams(run_id, 20_261_230);
        let mut f0 = fresh[0].clone();
        let mut f1 = fresh[1].clone();
        assert_ne!(f0.next_u64(), f1.next_u64());

        // Capture exact word_pos and reconstruct from scratch.
        let pos = capture_word_positions(&s_orig);
        assert!(pos.iter().all(|&p| p > 0));
        let mut s_restored = restore_rng_streams(run_id, 20_261_230, pos);

        for stream_idx in 0..KERNEL_RNG_STREAM_COUNT {
            for _ in 0..64 {
                assert_eq!(
                    s_orig[stream_idx].next_u64(),
                    s_restored[stream_idx].next_u64(),
                    "stream {stream_idx} diverged after word_pos restore"
                );
            }
        }
    }
}
