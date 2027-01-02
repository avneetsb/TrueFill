#![forbid(unsafe_code)]
//! `tf-research-worker`: Isolated strategy discovery/alpha loop offline research & strategy discovery daemon
//! (`tf-p3-f4-t4`, `tf-p4-f4-t2..t6`, `ARCH-04` strictly isolated from live brokers, `tf-shm`,
//! and cert signers, `ARCH-13` consuming candidate underlyings exclusively from screener
//! `ActiveUniverseSnapshot`).

/// Autonomous Alpha Loop 7-stage resumable FSM, gap scorer, budget limiter & shadow tournament.
pub mod autofactory;
/// Lane 3 checkpointed 32-candidate discovery campaign handler (`tf-p3-f4-t4`).
pub mod discovery_handler;
