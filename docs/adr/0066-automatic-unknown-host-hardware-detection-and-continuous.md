# ADR-0066: Automatic Unknown-Host Hardware Detection & Continuous Scaling (`Metal` vs `CpuSimdBackend`)

- **Original ID:** `ADR-C15-04`
- **Status:** Proposed
- **Component:** [C15 Compute](../spec/components/C15_apple_silicon_compute_engine.md)
- **Owning Spec Section:** [`ADR-C15-04` — Automatic Unknown-Host Hardware Detection & Continuous Scaling (`Metal` vs `CpuSimdBackend`)](../spec/components/C15_apple_silicon_compute_engine.md#adr-c15-04--automatic-unknown-host-hardware-detection--continuous-scaling-metal-vs-cpusimdbackend)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** TrueFill runs on **one machine at a time** — today across personal Macs (`M2 Air` `24 GB`/`256 GB` fanless, `M4 Pro` `24 GB`/`256 GB`, `M5 Max` `128 GB`/`512 GB`), and potentially tomorrow on an unknown Linux or macOS cloud VM. Hardcoded named 3-Mac profile enums and static Compose overrides break silently whenever hardware changes or moves to the cloud.
- **Decision:** Replace static named profiles with **`crates/tf-compute::host_probe` (`tf-cli host detect`)**, probing `os`, `arch`, `total_ram_gb`, `p_cores`/`e_cores`/`vcpus`, `usable_free_disk_gb`, `has_metal_gpu`, `is_battery_powered`, `is_fanless_laptop`, and `host_fingerprint_hash` at boot/setup. Compute continuous scaling formulas and write `infra/.env.host-auto`:
  - **Docker Infra RAM:** `clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`, `TF_LOCAL_AI_ENGINE_MODE` (`ExternalHostOpenAi` default for host **Splash**/**oMLX** per `ADR-C15-05`; `TF_OLLAMA_ENABLED` retained strictly as legacy `--profile llm` fallback flag).
  - **Compute Backend:** `MetalBackend` + `Accelerate AMX` on macOS Apple Silicon (VRAM soft cap `35%/40%/50%`, tiles `64/128/256–512 MiB`); automatic **`CpuSimdBackend` + `faer 0.21.6`** on any unknown Linux cloud VM.
  - **Thermal / Battery:** `70%` duty + AC-only Lane 3 on battery-powered fanless laptops, `90%` on active-cooled laptops, `100%` on desktops/cloud VMs.
  - **Storage & Memo:** `active_disk_cap_gb = floor(usable_free_disk_gb * 0.65)`, Bronze `7d` (`<= 300 GB`) / `14d` (`301–600 GB`) / `30d` (`> 600 GB`), C14 memo **`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`**, active PG `< 2.5 GB` via `90d` offload (`C21` tax permanently online `< 50 MB/yr`).
  Core C09 `< 36.21 µs` execution, `i64`/`i128` accounting, and Metal/CPU parity tolerances stay **100% identical** on every host.
- **Alternatives Considered:** (1) Hardcoded 3-Mac profile enums — rejected (breaks on unknown future cloud VMs and adds manual setup); (2) Single fixed RAM/disk limit — rejected (thrashes `24 GB` laptops or starves `128 GB` desktops).
- **Consequences:** Zero-config single-host portability across macOS laptops, desktops, and Linux cloud VMs with zero swap, zero fanless battery drain, and identical backtest/live determinism.
