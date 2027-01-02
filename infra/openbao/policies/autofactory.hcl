# TrueFill AutoFactory isolation policy (enforced by ARCH-04).
# Explicitly denies ALL live secrets, broker credentials, and Ed25519 certificate signing keys.
path "secret/data/truefill/*" {
  capabilities = ["deny"]
}

path "secret/truefill/broker/*" {
  capabilities = ["deny"]
}

path "secret/data/truefill/broker/*" {
  capabilities = ["deny"]
}

path "secret/data/truefill/brokers/*" {
  capabilities = ["deny"]
}

path "transit/*" {
  capabilities = ["deny"]
}

path "transit/keys/truefill-cert-signer" {
  capabilities = ["deny"]
}

path "transit/sign/truefill-cert-signer" {
  capabilities = ["deny"]
}
