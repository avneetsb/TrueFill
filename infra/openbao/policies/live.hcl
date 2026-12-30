# TrueFill live trading engine OpenBao policy (least privilege).
path "secret/truefill/c01/*" {
  capabilities = ["read"]
}

path "secret/data/truefill/c01/*" {
  capabilities = ["read"]
}

path "secret/truefill/c12/*" {
  capabilities = ["read"]
}

path "secret/data/truefill/c12/*" {
  capabilities = ["read"]
}

path "transit/verify/truefill-cert-signer" {
  capabilities = ["update"]
}

path "transit/keys/truefill-cert-signer" {
  capabilities = ["read"]
}
