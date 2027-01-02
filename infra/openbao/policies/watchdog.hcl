# TrueFill independent watchdog policy (emergency cancel only).
path "secret/truefill/kill_switch/emergency_token" {
  capabilities = ["read"]
}

path "secret/data/truefill/kill_switch/emergency_token" {
  capabilities = ["read"]
}

path "secret/truefill/broker/sessions/*" {
  capabilities = ["read"]
}

path "secret/data/truefill/broker/sessions/*" {
  capabilities = ["read"]
}
