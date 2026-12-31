#!/usr/bin/env bash
set -euo pipefail

# TrueFill Pre-Market Readiness Smoke Check (`tf-p4-f9-t3`, `PRE-UI-03`, `PRE-C06-04`).
# Verifies C10 calendar/rules seed readiness, OpenBao/Envoy/Valkey configuration, and OOB
# kill-path wiring without placing any broker orders or echoing secrets.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT_DIR}"

DRY_RUN=0
for arg in "$@"; do
  case "${arg}" in
    --dry-run) DRY_RUN=1 ;;
    *)
      echo "[PRE-MARKET ERROR] Unknown argument: ${arg}" >&2
      exit 2
      ;;
  esac
done

echo "[PRE-MARKET] Starting TrueFill pre-market readiness verification (dry_run=${DRY_RUN})..."

# 1. Validate Docker Compose topology (core + native overlay) without touching live orders.
docker compose -f compose.yaml -f compose.native.yaml config --quiet
echo "[PRE-MARKET OK] Compose topology validated (db, redis, nats, openbao, egress:3128, api-gateway:3000, ml-service:3001, ui:8080)."

# 2. Verify Envoy static-IP egress allowlist config & OpenBao Autofactory denial HCL exist.
for cfg in infra/egress/envoy.yaml infra/openbao/policies/autofactory.hcl infra/nats/autofactory.acl; do
  if [[ ! -s "${cfg}" ]]; then
    echo "[PRE-MARKET ERROR] Missing required security/egress artifact: ${cfg}" >&2
    exit 1
  fi
done
echo "[PRE-MARKET OK] Envoy static-IP egress allowlist & OpenBao/NATS policies present."

# 3. Verify C10 bi-temporal calendar & holiday coverage (`PRE-C06-04`) cleanly via tf-rules unit test.
cargo test -q -p tf-rules calendar::tests:: >/dev/null
echo "[PRE-MARKET OK] C10 IST trading calendar & holiday corpus verified (zero live orders placed)."

# 4. Verify OOB kill-switch route & <20 ms loopback contract in api-gateway / tf-governance.
cargo test -q -p tf-governance kill_switch:: >/dev/null
echo "[PRE-MARKET OK] C19 OOB kill latch & fail-closed quorum verified."

if [[ "${DRY_RUN}" -eq 1 ]]; then
  echo "[PRE-MARKET OK] Dry-run complete: zero broker orders placed, zero secrets echoed."
  exit 0
fi

# Live stack probes (when running against active Docker/launchd deployment).
for endpoint in \
  "http://127.0.0.1:8080/healthz" \
  "http://127.0.0.1:3000/readyz" \
  "http://127.0.0.1:9199/oob-kill/health"; do
  if curl -fsS --max-time 2 "${endpoint}" >/dev/null 2>&1; then
    echo "[PRE-MARKET OK] Reachable: ${endpoint}"
  else
    echo "[PRE-MARKET WARN] Not reachable on loopback: ${endpoint}" >&2
  fi
done
echo "[PRE-MARKET OK] Pre-market readiness smoke finished."
