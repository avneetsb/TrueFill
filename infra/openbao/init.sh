#!/usr/bin/env bash
set -euo pipefail

# Dev seed helper for OpenBao KVv2 secrets, Transit Ed25519 signer, and all 7 canonical ACL policies.
# Run inside the Compose network or via: docker compose exec -T openbao sh /openbao/init.sh
BAO_ADDR="${OPENBAO_ADDR:-http://openbao:8200}"
BAO_TOKEN="${OPENBAO_TOKEN:-dev-root-token-change-in-prod}"
POLICY_DIR="${OPENBAO_POLICY_DIR:-/openbao/policies}"

export BAO_ADDR
export BAO_TOKEN

curl -fsS -X POST "${BAO_ADDR}/v1/secret/data/app/db" \
  -H "X-Vault-Token: ${BAO_TOKEN}" \
  -H "Content-Type: application/json" \
  -d '{"data":{"password":"change-me-in-openbao"}}' >/dev/null

# Idempotently enable Transit engine & create non-exportable Approval Gates Ed25519 signing key.
if ! curl -fsS -H "X-Vault-Token: ${BAO_TOKEN}" "${BAO_ADDR}/v1/sys/mounts" | grep -q '"transit/"'; then
  curl -fsS -X POST "${BAO_ADDR}/v1/sys/mounts/transit" \
    -H "X-Vault-Token: ${BAO_TOKEN}" \
    -H "Content-Type: application/json" \
    -d '{"type":"transit"}' >/dev/null
fi
curl -fsS -X POST "${BAO_ADDR}/v1/transit/keys/truefill-cert-signer" \
  -H "X-Vault-Token: ${BAO_TOKEN}" \
  -H "Content-Type: application/json" \
  -d '{"type":"ed25519","exportable":false,"allow_plaintext_backup":false}' >/dev/null || true

echo "Seeded dev secret at secret/app/db and non-exportable transit/keys/truefill-cert-signer"

if command -v bao >/dev/null 2>&1; then
  bao secrets list -format=json | grep -q '"transit/"' || bao secrets enable transit >/dev/null
  bao read transit/keys/truefill-cert-signer >/dev/null 2>&1 \
    || bao write -f transit/keys/truefill-cert-signer type=ed25519 exportable=false >/dev/null
  echo "Ensured non-exportable Transit Ed25519 key: truefill-cert-signer"

  if [[ -d "${POLICY_DIR}" ]]; then
    for policy_file in "${POLICY_DIR}"/*.hcl; do
      [[ -f "${policy_file}" ]] || continue
      policy_name="$(basename "${policy_file}" .hcl)"
      bao policy write "${policy_name}" "${policy_file}" >/dev/null
      echo "Installed OpenBao ACL policy: ${policy_name}"
    done
  fi
fi
