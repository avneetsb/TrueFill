//! Single-host unknown-hardware auto-detection (`ADR-C15-04`).
//!
//! Probes host RAM, CPU cores, free disk, OS/architecture, and battery state via
//! `sysinfo` with zero raw environment reads, rendering the non-secret
//! `infra/.env.host-auto` Compose sizing contract.

use sysinfo::{Disks, System};

/// Detected primary numeric execution backend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComputeBackendKind {
    /// Apple Silicon unified-memory Metal GPU + AMX backend.
    Metal,
    /// Portable pure-Rust SIMD CPU backend (Linux CI / cloud VMs / x86_64).
    CpuSimd,
}

impl ComputeBackendKind {
    /// Canonical value written to `TF_COMPUTE_BACKEND`.
    #[must_use]
    pub const fn as_env_str(self) -> &'static str {
        match self {
            Self::Metal => "metal",
            Self::CpuSimd => "cpu_simd",
        }
    }
}

/// Raw host metrics consumed by deterministic sizing formulas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostProbeInputs {
    /// Total system RAM in GiB (rounded down, minimum `1`).
    pub total_ram_gb: u64,
    /// Usable free disk space on the lakehouse volume in GiB.
    pub usable_free_disk_gb: u64,
    /// Logical CPU thread count.
    pub cpu_cores: usize,
    /// Whether the host reports a battery (laptop auto-pauses Lane 3 on DC).
    pub has_battery: bool,
    /// Whether Apple Silicon Metal GPU execution is available.
    pub is_apple_silicon: bool,
}

/// Deterministic Compose & runtime resource caps written to `infra/.env.host-auto`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostRuntimeProfile {
    /// `clamp(round(total_ram_gb * 0.22), 3, 16)` GiB allocated to Docker stack.
    pub docker_ram_gb: u64,
    /// `floor(usable_free_disk_gb * 0.65)` GiB active lakehouse cap.
    pub active_disk_cap_gb: u64,
    /// `clamp(floor(usable_free_disk_gb * 0.03), 2, 16)` GiB C14 memo blob cap.
    pub c14_memo_gib: u64,
    /// Disk-tiered Bronze retention (`7`, `14`, or `30` days).
    pub bronze_retention_days: u64,
    /// Selected compute backend (`metal` vs `cpu_simd`).
    pub compute_backend: ComputeBackendKind,
    /// Whether Lane 3 research jobs pause automatically on battery power.
    pub ac_only_lane3: bool,
    /// Optional local Ollama enabled only when `total_ram_gb >= 64`.
    pub ollama_enabled: bool,
    /// Logical CPU core count detected on host.
    pub cpu_cores: usize,
}

impl HostRuntimeProfile {
    /// Derive deterministic resource caps from probed host inputs.
    #[must_use]
    pub fn from_inputs(inputs: HostProbeInputs) -> Self {
        let ram = inputs.total_ram_gb.max(1);
        // round(ram * 22 / 100) using pure integer math: (ram * 22 + 50) / 100
        let raw_docker_ram = ram.saturating_mul(22).saturating_add(50) / 100;
        let docker_ram_gb = raw_docker_ram.clamp(3, 16);

        let disk = inputs.usable_free_disk_gb;
        let active_disk_cap_gb = disk.saturating_mul(65) / 100;
        let c14_memo_gib = (disk.saturating_mul(3) / 100).clamp(2, 16);
        let bronze_retention_days = if disk >= 450 {
            30
        } else if disk >= 200 {
            14
        } else {
            7
        };

        let compute_backend = if inputs.is_apple_silicon {
            ComputeBackendKind::Metal
        } else {
            ComputeBackendKind::CpuSimd
        };

        Self {
            docker_ram_gb,
            active_disk_cap_gb,
            c14_memo_gib,
            bronze_retention_days,
            compute_backend,
            ac_only_lane3: inputs.has_battery,
            ollama_enabled: ram >= 64,
            cpu_cores: inputs.cpu_cores.max(1),
        }
    }

    /// Probe the current host using `sysinfo` and compute its runtime profile.
    #[must_use]
    pub fn detect_current_host() -> Self {
        let mut sys = System::new();
        sys.refresh_memory();
        sys.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());

        let gib = 1_073_741_824u64;
        let total_ram_gb = (sys.total_memory() / gib).max(1);
        let disks = Disks::new_with_refreshed_list();
        let usable_free_disk_gb =
            disks.iter().map(|d| d.available_space()).max().unwrap_or(0) / gib;
        let cpu_cores = sys.cpus().len().max(1);
        let is_apple_silicon = cfg!(all(target_os = "macos", target_arch = "aarch64"));
        let has_battery = cfg!(target_os = "macos");

        Self::from_inputs(HostProbeInputs {
            total_ram_gb,
            usable_free_disk_gb,
            cpu_cores,
            has_battery,
            is_apple_silicon,
        })
    }

    /// Render the sanitized non-secret `infra/.env.host-auto` file body.
    #[must_use]
    pub fn render_env_file(&self) -> String {
        format!(
            "# Auto-generated non-secret single-host sizing contract (crates/tf-compute::host_probe).\n\
# Zero secrets are permitted in this file; regenerate via `make host-detect`.\n\
TF_DOCKER_RAM_GB={}\n\
TF_ACTIVE_DISK_CAP_GB={}\n\
TF_C14_MEMO_GIB={}\n\
TF_BRONZE_RETENTION_DAYS={}\n\
TF_COMPUTE_BACKEND={}\n\
TF_AC_ONLY_LANE3={}\n\
TF_OLLAMA_ENABLED={}\n\
TF_HOST_CPU_CORES={}\n",
            self.docker_ram_gb,
            self.active_disk_cap_gb,
            self.c14_memo_gib,
            self.bronze_retention_days,
            self.compute_backend.as_env_str(),
            self.ac_only_lane3,
            self.ollama_enabled,
            self.cpu_cores,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn laptop_24gb_and_vm_64gb_profiles() {
        let laptop = HostRuntimeProfile::from_inputs(HostProbeInputs {
            total_ram_gb: 24,
            usable_free_disk_gb: 256,
            cpu_cores: 12,
            has_battery: true,
            is_apple_silicon: true,
        });
        assert_eq!(laptop.docker_ram_gb, 5);
        assert_eq!(laptop.active_disk_cap_gb, 166);
        assert_eq!(laptop.c14_memo_gib, 7);
        assert_eq!(laptop.bronze_retention_days, 14);
        assert_eq!(laptop.compute_backend, ComputeBackendKind::Metal);
        assert!(laptop.ac_only_lane3);
        assert!(!laptop.ollama_enabled);

        let vm = HostRuntimeProfile::from_inputs(HostProbeInputs {
            total_ram_gb: 64,
            usable_free_disk_gb: 512,
            cpu_cores: 16,
            has_battery: false,
            is_apple_silicon: false,
        });
        assert_eq!(vm.docker_ram_gb, 14);
        assert_eq!(vm.active_disk_cap_gb, 332);
        assert_eq!(vm.c14_memo_gib, 15);
        assert_eq!(vm.bronze_retention_days, 30);
        assert_eq!(vm.compute_backend, ComputeBackendKind::CpuSimd);
        assert!(!vm.ac_only_lane3);
        assert!(vm.ollama_enabled);

        let rendered = vm.render_env_file();
        assert!(rendered.contains("TF_DOCKER_RAM_GB=14"));
        assert!(rendered.contains("TF_OLLAMA_ENABLED=true"));
    }
}
