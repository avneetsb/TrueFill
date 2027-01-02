# RFC-0047: External Cloud Dead-Man Heartbeat (Host Power/ISP Blackout Guard)

- **Original ID:** `RFC-C19-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C19 Kill Switch](../spec/components/C19_failsafe_kill_switch.md)
- **Owning Spec Section:** [`RFC-C19-01` — External Cloud Dead-Man Heartbeat (Host Power/ISP Blackout Guard)](../spec/components/C19_failsafe_kill_switch.md#rfc-c19-01--external-cloud-dead-man-heartbeat-host-powerisp-blackout-guard)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Add an optional lightweight HTTPS heartbeat from `tf-watchdog` every `30 s` to an external uptime check (Healthchecks.io / Cloudflare Worker) during C10 active market hours that pages the operator via Telegram/phone if the entire local machine loses power or internet while holding open positions.
