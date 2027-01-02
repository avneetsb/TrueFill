# TrueFill paper/simulation OpenBao policy (zero access to live broker tokens).
path "secret/truefill/broker/brokers/*" {
  capabilities = ["deny"]
}

path "secret/data/truefill/broker/brokers/*" {
  capabilities = ["deny"]
}

path "secret/truefill/brokers/*" {
  capabilities = ["deny"]
}

path "secret/data/truefill/brokers/*" {
  capabilities = ["deny"]
}

path "secret/truefill/alert/*" {
  capabilities = ["read"]
}

path "secret/data/truefill/alert/*" {
  capabilities = ["read"]
}
