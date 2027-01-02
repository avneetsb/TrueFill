# RFC-0038: Battery/Thermal-Aware Cooperative Research Yield & Dynamic Tile Scaling

- **Original ID:** `RFC-C15-03`
- **Status:** Open (design note & graduation path)
- **Component:** [C15 Compute](../spec/components/C15_apple_silicon_compute_engine.md)
- **Owning Spec Section:** [`RFC-C15-03` — Battery/Thermal-Aware Cooperative Research Yield & Dynamic Tile Scaling](../spec/components/C15_apple_silicon_compute_engine.md#rfc-c15-03--batterythermal-aware-cooperative-research-yield--dynamic-tile-scaling)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** Long overnight or mobile Lane 3 sweeps on battery-powered fanless or active-cooled laptops detected by `host_probe` can drain battery unexpectedly or trigger `ThermalState::Serious` throttling before reaching `MEMORYPRESSURE_CRITICAL`.
- **Proposal:** Poll macOS `IOPSCopyPowerSourcesInfo` (battery vs AC) and `NSProcessInfo.thermalState` every `5 s` inside `tf-compute::memory_pressure`. When `is_battery_powered && is_fanless_laptop`, battery unplug immediately emits `PAUSE_LANE` to C11 Lane 3; on `ThermalState::Serious`, dynamically step down `tile_chunk_bytes` (`256 -> 128 -> 64 MiB`) and apply `thermal_duty_cycle_pct` cooldowns (`70%` / `90%`), restoring nominal speed once `Nominal` holds for `120 s`.
