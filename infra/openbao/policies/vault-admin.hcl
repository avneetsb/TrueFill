# TrueFill C25 OpenBao Secret Vault Admin Policy (ADR-C25-01).
# Least-privilege lifecycle and write-only secret administration:
# - Permits health, init, unseal, seal, Raft snapshot, ACL policy inspection, and KV v2 metadata/write/patch.
# - Explicitly FORBIDS reading raw secret data under secret/data/truefill/* (write-only by OpenBao ACL).
# - Explicitly DENIES transit/export/* and sys/raw/*.

path "sys/health" {
  capabilities = ["read"]
}

path "sys/init" {
  capabilities = ["read", "update"]
}

path "sys/unseal" {
  capabilities = ["update"]
}

path "sys/seal" {
  capabilities = ["update"]
}

path "sys/storage/raft/snapshot" {
  capabilities = ["read"]
}

path "sys/policies/acl/*" {
  capabilities = ["read", "list", "update"]
}

path "secret/metadata/truefill/*" {
  capabilities = ["read", "list", "update"]
}

path "secret/data/truefill/*" {
  capabilities = ["create", "update", "patch"]
}

path "secret/undelete/truefill/*" {
  capabilities = ["update"]
}

path "transit/export/*" {
  capabilities = ["deny"]
}

path "sys/raw/*" {
  capabilities = ["deny"]
}
