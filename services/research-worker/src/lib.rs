#![forbid(unsafe_code)]
//! `tf-research-worker`: Isolated C04/C17 offline research & strategy discovery daemon
//! (`tf-p3-f4-t4`, `ARCH-04` strictly isolated from live brokers and cert signers, `ARCH-13`
//! consuming candidate underlyings exclusively from C22 `ActiveUniverseSnapshot`).

/// C11 Lane 3 checkpointed 32-candidate C04 discovery campaign handler (`tf-p3-f4-t4`).
pub mod c04_handler;
