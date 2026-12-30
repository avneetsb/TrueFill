# TrueFill C17 AutoFactory isolation policy (enforced by ARCH-04).
# Explicitly denies ALL live broker credentials and Ed25519 certificate signing keys.
path "secret/truefill/c01/*" {
  capabilities = ["deny"]
}

path "secret/data/truefill/c01/*" {
  capabilities = ["deny"]
}

path "transit/keys/truefill-cert-signer" {
  capabilities = ["deny"]
}

path "transit/sign/truefill-cert-signer" {
  capabilities = ["deny"]
}
