# ADR-0081: Independent Standalone `tf-watchdog` OS Binary Over In-Process Health Task

- **Original ID:** `ADR-C19-02`
- **Status:** Proposed
- **Component:** [C19 Kill Switch](../spec/components/C19_failsafe_kill_switch.md)
- **Owning Spec Section:** [`ADR-C19-02` — Independent Standalone `tf-watchdog` OS Binary Over In-Process Health Task](../spec/components/C19_failsafe_kill_switch.md#adr-c19-02--independent-standalone-tf-watchdog-os-binary-over-in-process-health-task)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** A Tokio task or health thread inside `trading-engine` hangs or dies together with the process it monitors (deadlock, allocator lock, `SIGSTOP`, OOM kill).
- **Decision:** Deploy `tf-watchdog` as a tiny, separate OS binary communicating strictly over the `mlock`ed 384-byte (`3 × 128 B` cache-line-aligned, `#[repr(C, align(128))]`) POSIX shared-memory `WatchdogShmRegion` (`/tf_kill_watchdog_v1`: Cache Line 0 = 128B kill bitmap, Line 1 = 128B heartbeat `<= 10 ms` / `watchdog_timeout_ms = 3_000` / `SHUTDOWN_CLEAN = 3` graceful exit sentinel, Line 2 = 128B watchdog status) with independent read-only OpenBao `secret/truefill/broker/sessions/*` C01 REST cancel authority.
- **Alternatives Considered:** In-process watchdog thread (rejected: shares failure domain).
- **Consequences:** Genuine out-of-process failure isolation surviving hangs and `kill -9`.
