# TrueFill Promotion Certificate Signer Policy (least privilege).
# Non-exportable Ed25519 Transit signing only — zero KV secret reads and zero raw key export.

path "transit/sign/truefill-cert-signer" {
  capabilities = ["update"]
}

path "transit/keys/truefill-cert-signer" {
  capabilities = ["read"]
}

path "transit/export/*" {
  capabilities = ["deny"]
}

path "secret/*" {
  capabilities = ["deny"]
}

path "sys/raw/*" {
  capabilities = ["deny"]
}
