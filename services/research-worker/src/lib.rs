#![forbid(unsafe_code)]
//! `tf-research-worker`: Isolated C04/C17 offline research & strategy discovery daemon
//! (`tf-p3-f4-t4`, `tf-p4-f4-t2..t6`, `ARCH-04` strictly isolated from live brokers, `tf-shm`,
//! and cert signers, `ARCH-13` consuming candidate underlyings exclusively from C22
//! `ActiveUniverseSnapshot`).

/// C17 Autonomous Alpha Loop 7-stage resumable FSM, gap scorer, budget limiter & shadow tournament.
pub mod autofactory;
/// C11 Lane 3 checkpointed 32-candidate C04 discovery campaign handler (`tf-p3-f4-t4`).
pub mod c04_handler;
