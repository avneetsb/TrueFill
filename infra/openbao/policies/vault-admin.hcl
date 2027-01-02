# TrueFill OpenBao Secret Vault Admin Policy.
# Least-privilege lifecycle and write-only secret administration:
# - Permits health, seal-status, init, unseal, seal, Raft snapshot, ACL policy inspection/repair,
#   and KV v2 metadata/write/patch/delete/undelete (write-only rollback without reading plaintext).
# - Permits reading non-exportable Transit Ed25519 public key metadata and signature verification.
# - Explicitly FORBIDS reading raw secret data under secret/data/truefill/* (write-only by OpenBao ACL).
# - Explicitly DENIES transit/export/* and sys/raw/*.

path "sys/health" {
  capabilities = ["read"]
}

path "sys/seal-status" {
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

path "secret/delete/truefill/*" {
  capabilities = ["update"]
}

path "secret/undelete/truefill/*" {
  capabilities = ["update"]
}

path "transit/keys/truefill-cert-signer" {
  capabilities = ["read"]
}

path "transit/verify/truefill-cert-signer" {
  capabilities = ["update"]
}

path "transit/export/*" {
  capabilities = ["deny"]
}

path "sys/raw/*" {
  capabilities = ["deny"]
}
