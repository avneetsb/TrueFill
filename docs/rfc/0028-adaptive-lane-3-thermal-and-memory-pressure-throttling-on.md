# RFC-0028: Adaptive Lane 3 Thermal & Memory Pressure Throttling on Apple Silicon

- **Original ID:** `RFC-C11-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C11 Jobs](../spec/components/C11_resumable_job_workflow_engine.md)
- **Owning Spec Section:** [`RFC-C11-02` — Adaptive Lane 3 Thermal & Memory Pressure Throttling on Apple Silicon](../spec/components/C11_resumable_job_workflow_engine.md#rfc-c11-02--adaptive-lane-3-thermal--memory-pressure-throttling-on-apple-silicon)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** Long overnight Metal GPU and multi-core CPU sweeps on fanless or compact Mac Studios can trigger macOS thermal pressure or unified-memory swap thrashing before hitting `MEMORYPRESSURE_CRITICAL` or the hard `16384 MiB` RSS cap.
- **Proposal:** Consume macOS `NSProcessInfo.thermalState` and `MEMORYPRESSURE_WARN` from [C15](../spec/components/C15_apple_silicon_compute_engine.md) (`tf.compute.telemetry`) inside `services/research-worker`. On `ThermalState::Serious` or `MEMORYPRESSURE_WARN`, dynamically halve `workflow.lane3.max_workers` (floor `1`) and insert a `250 ms` cool-down pause between trial batches; restore full concurrency once state returns to `Nominal` for `120 s`.
