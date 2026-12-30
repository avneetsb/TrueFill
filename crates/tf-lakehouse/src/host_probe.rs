//! Continuous single-host `host_probe` auto-scaling (`tf-p1-f11-t3`): works identically on
//! Apple Silicon Macs AND unknown Linux/macOS cloud VMs with zero hardcoded Mac model names.
//!
//! Emits `infra/.env.host-auto` (`Docker RAM = clamp(round(total_ram_gb * 0.22), 3, 16)`,
//! `TF_OLLAMA_ENABLED = (total_ram_gb >= 64)`, `C14 memo = clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`),
//! applies battery/fanless `70%` duty-cycle throttling, and guards cold offload permanently
//! excluding C21 statutory tax tables (`tax_*`, `grandfathered_fmv_20180131`).

use std::fs;
use std::path::Path;

use app_core::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use sysinfo::{Disks, System};

use crate::tiering_v2::is_c21_tax_protected;

/// Selected hardware compute backend.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostComputeBackend {
    /// Apple Silicon Metal/AMX backend.
    Metal,
    /// Cross-platform SIMD CPU backend (Linux x86_64/ARM64 VMs or non-Metal hosts).
    CpuSimd,
}

impl HostComputeBackend {
    /// Lowercase env token emitted to `infra/.env.host-auto`.
    #[must_use]
    pub const fn as_env_str(self) -> &'static str {
        match self {
            Self::Metal => "metal",
            Self::CpuSimd => "cpu_simd",
        }
    }
}

/// Raw host telemetry sampled from `sysinfo` (or injected deterministically in tests/CI).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostHardwareSnapshot {
    /// Host operating system (`"macos"` or `"linux"`).
    pub os: String,
    /// CPU architecture (`"aarch64"`, `"x86_64"`).
    pub arch: String,
    /// Total installed RAM in GiB.
    pub total_ram_gb: u32,
    /// Total disk capacity in GiB.
    pub total_disk_gb: u32,
    /// Currently available free disk space in GiB.
    pub free_disk_gb: u32,
    /// Logical CPU core count.
    pub cpu_cores: u32,
    /// Whether Apple Metal GPU acceleration is available.
    pub has_metal: bool,
    /// Whether host is currently running on battery power.
    pub on_battery: bool,
    /// Whether host chassis is fanless (e.g. Air/passive-cooled laptop -> `70%` duty cycle).
    pub is_fanless: bool,
}

/// Continuous auto-scaled single-host runtime budget derived from [`HostHardwareSnapshot`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostRuntimeBudget {
    /// Docker memory cap (`clamp(round(total_ram_gb * 0.22), 3, 16)` GiB).
    pub docker_ram_gb: u32,
    /// Active local lakehouse cap (`<= 45 GB` default envelope; `<= 125 GB` hard ceiling).
    pub active_disk_cap_gb: u32,
    /// C14 memo cache size (`clamp(floor(usable_free_disk_gb * 0.03), 2, 16)` GiB, 90d losing-trial prune).
    pub c14_memo_gib: u32,
    /// Bronze local retention days (`7..=30` scaled by free disk).
    pub bronze_retention_days: u32,
    /// Selected compute backend (`Metal` vs `CpuSimd`).
    pub compute_backend: HostComputeBackend,
    /// Pause Lane 3 research on battery (`true` for portable hosts).
    pub ac_only_lane3: bool,
    /// Lane 3 CPU duty-cycle percentage (`70` on fanless hosts, `100` on active-cooled hosts).
    pub lane3_duty_cycle_pct: u8,
    /// Local Ollama enabled strictly when `total_ram_gb >= 64`.
    pub ollama_enabled: bool,
    /// Detected CPU core count.
    pub host_cpu_cores: u32,
}

/// Compute continuous single-host budgets strictly from resource ratios — zero hardcoded model names.
#[must_use]
pub fn compute_host_budget(hw: &HostHardwareSnapshot) -> HostRuntimeBudget {
    // round(total_ram_gb * 0.22) = (total_ram_gb * 22 + 50) / 100
    let docker_ram_gb = ((u64::from(hw.total_ram_gb) * 22 + 50) / 100).clamp(3, 16) as u32;
    let ollama_enabled = hw.total_ram_gb >= 64;

    // Usable free disk reserves 20 GiB OS safety margin; C14 memo = clamp(floor(usable * 0.03), 2, 16) GiB.
    let usable_free = hw.free_disk_gb.saturating_sub(20);
    let c14_memo_gib = ((u64::from(usable_free) * 3) / 100).clamp(2, 16) as u32;

    let active_disk_cap_gb = if hw.free_disk_gb >= 200 {
        45
    } else if hw.free_disk_gb >= 100 {
        35
    } else {
        25
    };
    let bronze_retention_days = if hw.free_disk_gb >= 200 {
        30
    } else if hw.free_disk_gb >= 100 {
        14
    } else {
        7
    };

    let compute_backend = if hw.has_metal && hw.os.eq_ignore_ascii_case("macos") {
        HostComputeBackend::Metal
    } else {
        HostComputeBackend::CpuSimd
    };
    let ac_only_lane3 = hw.is_fanless || hw.on_battery || hw.os.eq_ignore_ascii_case("macos");
    let lane3_duty_cycle_pct = if hw.is_fanless { 70 } else { 100 };

    HostRuntimeBudget {
        docker_ram_gb,
        active_disk_cap_gb,
        c14_memo_gib,
        bronze_retention_days,
        compute_backend,
        ac_only_lane3,
        lane3_duty_cycle_pct,
        ollama_enabled,
        host_cpu_cores: hw.cpu_cores.max(1),
    }
}

/// Probe live local host hardware via `sysinfo 0.33`.
#[must_use]
pub fn probe_local_host() -> HostHardwareSnapshot {
    let mut sys = System::new_all();
    sys.refresh_memory();
    sys.refresh_cpu_list(sysinfo::CpuRefreshKind::everything());

    let total_ram_gb = ((sys.total_memory() / (1024 * 1024 * 1024)) as u32).max(4);
    let cpu_cores = (sys.cpus().len() as u32).max(1);

    let disks = Disks::new_with_refreshed_list();
    let (total_disk_gb, free_disk_gb) = disks
        .iter()
        .map(|d| {
            (
                (d.total_space() / (1024 * 1024 * 1024)) as u32,
                (d.available_space() / (1024 * 1024 * 1024)) as u32,
            )
        })
        .max_by_key(|&(tot, _)| tot)
        .unwrap_or((256, 128));

    let os = std::env::consts::OS.to_string();
    let arch = std::env::consts::ARCH.to_string();
    let has_metal = cfg!(target_os = "macos") && cfg!(target_arch = "aarch64");

    HostHardwareSnapshot {
        os,
        arch,
        total_ram_gb,
        total_disk_gb,
        free_disk_gb,
        cpu_cores,
        has_metal,
        on_battery: false,
        is_fanless: false,
    }
}

/// Render non-secret `infra/.env.host-auto` contents (zero secrets ever written).
#[must_use]
pub fn render_host_auto_env(budget: &HostRuntimeBudget) -> String {
    format!(
        "# Auto-generated non-secret single-host sizing contract (crates/tf-lakehouse::host_probe).\n\
         # Zero secrets are permitted in this file; regenerate via `make host-detect`.\n\
         TF_DOCKER_RAM_GB={}\n\
         TF_ACTIVE_DISK_CAP_GB={}\n\
         TF_C14_MEMO_GIB={}\n\
         TF_BRONZE_RETENTION_DAYS={}\n\
         TF_COMPUTE_BACKEND={}\n\
         TF_AC_ONLY_LANE3={}\n\
         TF_LANE3_DUTY_CYCLE_PCT={}\n\
         TF_OLLAMA_ENABLED={}\n\
         TF_HOST_CPU_CORES={}\n",
        budget.docker_ram_gb,
        budget.active_disk_cap_gb,
        budget.c14_memo_gib,
        budget.bronze_retention_days,
        budget.compute_backend.as_env_str(),
        budget.ac_only_lane3,
        budget.lane3_duty_cycle_pct,
        budget.ollama_enabled,
        budget.host_cpu_cores,
    )
}

/// Write auto-detected host sizing contract to `out_path`.
pub fn write_host_auto_env(out_path: &Path, budget: &HostRuntimeBudget) -> AppResult<()> {
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AppError::Internal(format!("create host-auto parent dir failed: {e}")))?;
    }
    fs::write(out_path, render_host_auto_env(budget))
        .map_err(|e| AppError::Internal(format!("write host-auto env failed: {e}")))
}

/// Cold offload candidate evaluated by [`filter_cold_offload_candidates`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColdOffloadCandidate {
    /// Table or dataset name.
    pub table_or_dataset: String,
    /// Age in days.
    pub age_days: u32,
    /// Whether `offsite_verified_at IS NOT NULL`.
    pub offsite_verified: bool,
}

/// Filter tables/partitions eligible for cold offload/local prune, permanently EXCLUDING every
/// C21 statutory tax table (`tax_*`, `grandfathered_fmv_20180131`) and every unverified partition.
#[must_use]
pub fn filter_cold_offload_candidates(
    candidates: &[ColdOffloadCandidate],
    retention_days: u32,
) -> Vec<String> {
    candidates
        .iter()
        .filter(|c| {
            !is_c21_tax_protected(&c.table_or_dataset)
                && c.offsite_verified
                && c.age_days >= retention_days
        })
        .map(|c| c.table_or_dataset.clone())
        .collect()
}

/// Decide whether Lane 3 research should pause (on battery when `ac_only_lane3` is true).
#[must_use]
pub const fn should_pause_lane3_for_power(
    hw: &HostHardwareSnapshot,
    budget: &HostRuntimeBudget,
) -> bool {
    budget.ac_only_lane3 && hw.on_battery
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuous_scaling_macos_metal_linux_vm_fanless_and_c21_exclusion() {
        // 1. Constrained 24 GB fanless macOS laptop on battery
        let mac_fanless = HostHardwareSnapshot {
            os: "macos".to_string(),
            arch: "aarch64".to_string(),
            total_ram_gb: 24,
            total_disk_gb: 256,
            free_disk_gb: 120,
            cpu_cores: 10,
            has_metal: true,
            on_battery: true,
            is_fanless: true,
        };
        let b_mac = compute_host_budget(&mac_fanless);
        assert_eq!(b_mac.docker_ram_gb, 5); // round(24 * 0.22) = 5
        assert_eq!(b_mac.c14_memo_gib, 3); // floor((120-20) * 0.03) = 3 GiB
        assert_eq!(b_mac.compute_backend, HostComputeBackend::Metal);
        assert_eq!(b_mac.lane3_duty_cycle_pct, 70);
        assert!(!b_mac.ollama_enabled);
        assert!(should_pause_lane3_for_power(&mac_fanless, &b_mac));

        // 2. Large 128 GB unknown Linux x86_64 cloud VM
        let linux_vm = HostHardwareSnapshot {
            os: "linux".to_string(),
            arch: "x86_64".to_string(),
            total_ram_gb: 128,
            total_disk_gb: 2_000,
            free_disk_gb: 1_200,
            cpu_cores: 32,
            has_metal: false,
            on_battery: false,
            is_fanless: false,
        };
        let b_vm = compute_host_budget(&linux_vm);
        assert_eq!(b_vm.docker_ram_gb, 16); // clamped at 16 GB
        assert_eq!(b_vm.c14_memo_gib, 16); // clamped at 16 GiB
        assert_eq!(b_vm.compute_backend, HostComputeBackend::CpuSimd);
        assert_eq!(b_vm.lane3_duty_cycle_pct, 100);
        assert!(b_vm.ollama_enabled);
        assert!(!should_pause_lane3_for_power(&linux_vm, &b_vm));

        let env_str = render_host_auto_env(&b_vm);
        assert!(env_str.contains("TF_DOCKER_RAM_GB=16"));
        assert!(env_str.contains("TF_COMPUTE_BACKEND=cpu_simd"));
        assert!(env_str.contains("TF_OLLAMA_ENABLED=true"));

        // 3. Cold offload permanently refuses to touch ANY C21 tax table or unverified partition.
        let eligible = filter_cold_offload_candidates(
            &[
                ColdOffloadCandidate {
                    table_or_dataset: "tax_trade_fills".to_string(),
                    age_days: 3_000,
                    offsite_verified: true,
                },
                ColdOffloadCandidate {
                    table_or_dataset: "grandfathered_fmv_20180131".to_string(),
                    age_days: 3_000,
                    offsite_verified: true,
                },
                ColdOffloadCandidate {
                    table_or_dataset: "bronze/date=2026-01-01".to_string(),
                    age_days: 120,
                    offsite_verified: false, // unverified -> must NOT prune!
                },
                ColdOffloadCandidate {
                    table_or_dataset: "bronze/date=2025-11-01".to_string(),
                    age_days: 120,
                    offsite_verified: true,
                },
            ],
            30,
        );
        assert_eq!(eligible, vec!["bronze/date=2025-11-01".to_string()]);
    }
}
