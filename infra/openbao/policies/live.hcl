# TrueFill live trading engine OpenBao policy (least privilege, read-only).
path "secret/truefill/broker/*" {
  capabilities = ["read"]
}

path "secret/data/truefill/broker/*" {
  capabilities = ["read"]
}

path "secret/data/truefill/brokers/*" {
  capabilities = ["read"]
}

path "secret/truefill/alert/*" {
  capabilities = ["read"]
}

path "secret/data/truefill/alert/*" {
  capabilities = ["read"]
}

path "transit/verify/truefill-cert-signer" {
  capabilities = ["update"]
}

path "transit/keys/truefill-cert-signer" {
  capabilities = ["read"]
}
