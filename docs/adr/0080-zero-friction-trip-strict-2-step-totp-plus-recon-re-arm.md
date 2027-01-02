# ADR-0080: Zero-Friction Trip, Strict 2-Step TOTP + Recon Re-Arm

- **Original ID:** `ADR-C19-01`
- **Status:** Proposed
- **Component:** [C19 Kill Switch](../spec/components/C19_failsafe_kill_switch.md)
- **Owning Spec Section:** [`ADR-C19-01` — Zero-Friction Trip, Strict 2-Step TOTP + Recon Re-Arm](../spec/components/C19_failsafe_kill_switch.md#adr-c19-01--zero-friction-trip-strict-2-step-totp--recon-re-arm)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Putting TOTP prompts in front of a kill switch wastes critical seconds during panic; making re-arm a single click invites accidental resumption onto broken broker state.
- **Decision:** All authenticated local/out-of-band channels (`127.0.0.1:9199/oob-kill/trip`, `api-gateway` zero-rate-limit `POST /oob-kill/trip` proxy, `truefill kill`, Telegram `/kill`) trip C19 instantly with zero TOTP; re-arming requires clean live C01 reconciliation (`recon_snapshot_hash`), single-use RFC 6238 TOTP, and a mandatory `>= 12`-char audit note.
- **Alternatives Considered:** Symmetric TOTP for trip and re-arm (rejected: dangerous delay in emergencies).
- **Consequences:** Fastest possible emergency brake paired with highest safety on resumption.
