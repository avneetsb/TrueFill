//! Ephemeral Isolated `tf-chaos-<run_id>` Sandbox Provisioner with Automatic Rust `Drop` Cleanup
//! (`tf-p2-f8-t2`).

use std::fs;
use std::path::{Path, PathBuf};

use tf_shm::ShmKillLatch;
use uuid::Uuid;

/// Isolated ephemeral chaos sandbox (`tf-chaos-<run_id>`) using dedicated loopback ports
/// (`15432`, `16379`, `14222`, `18200`) and a per-run POSIX SHM latch unlinked on [`Drop`].
pub struct ChaosSandbox {
    /// Unique run identifier.
    pub run_id: Uuid,
    /// Temporary scratch directory removed automatically on [`Drop`].
    pub work_dir: PathBuf,
    /// Isolated POSIX SHM kill latch unlinked automatically on [`Drop`].
    pub shm_latch: ShmKillLatch,
    /// Isolated sandbox Postgres port (`15432`).
    pub pg_port: u16,
    /// Isolated sandbox Valkey port (`16379`).
    pub valkey_port: u16,
    /// Isolated sandbox NATS port (`14222`).
    pub nats_port: u16,
    /// Isolated sandbox OpenBao port (`18200`).
    pub openbao_port: u16,
}

impl ChaosSandbox {
    /// Provision a new isolated ephemeral chaos sandbox.
    pub fn create(run_id: Uuid) -> Result<Self, String> {
        let short = &run_id.simple().to_string()[..12];
        let work_dir = std::env::temp_dir().join(format!("tf-chaos-{short}"));
        fs::create_dir_all(&work_dir)
            .map_err(|e| format!("failed to create sandbox dir {}: {e}", work_dir.display()))?;
        let shm_name = format!("/tfc_{short}");
        let shm_latch = ShmKillLatch::create_new(&shm_name, true)
            .map_err(|e| format!("failed to create chaos shm {shm_name}: {e}"))?;
        shm_latch.reset_all();
        Ok(Self {
            run_id,
            work_dir,
            shm_latch,
            pg_port: 15_432,
            valkey_port: 16_379,
            nats_port: 14_222,
            openbao_port: 18_200,
        })
    }

    /// Borrow the sandbox root directory.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.work_dir
    }
}

impl Drop for ChaosSandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.work_dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandbox_provisions_isolated_ports_and_cleans_up_on_drop() {
        let run_id = Uuid::now_v7();
        let path = {
            let sb = ChaosSandbox::create(run_id).expect("sandbox");
            assert!(sb.path().exists());
            assert_eq!(sb.pg_port, 15_432);
            assert_eq!(sb.valkey_port, 16_379);
            assert_eq!(sb.nats_port, 14_222);
            assert_eq!(sb.openbao_port, 18_200);
            sb.path().to_path_buf()
        };
        assert!(!path.exists(), "sandbox directory must be removed on Drop");
    }
}
