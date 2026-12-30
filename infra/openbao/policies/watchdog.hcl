# TrueFill C19 independent watchdog policy (emergency cancel only).
path "secret/truefill/c19/emergency_token" {
  capabilities = ["read"]
}

path "secret/data/truefill/c19/emergency_token" {
  capabilities = ["read"]
}

path "secret/truefill/c01/sessions/*" {
  capabilities = ["read"]
}

path "secret/data/truefill/c01/sessions/*" {
  capabilities = ["read"]
}
