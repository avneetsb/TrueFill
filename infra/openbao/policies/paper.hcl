# TrueFill paper/simulation OpenBao policy (zero access to live broker tokens).
path "secret/truefill/c01/brokers/*" {
  capabilities = ["deny"]
}

path "secret/data/truefill/c01/brokers/*" {
  capabilities = ["deny"]
}

path "secret/truefill/c12/*" {
  capabilities = ["read"]
}

path "secret/data/truefill/c12/*" {
  capabilities = ["read"]
}
