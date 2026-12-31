# C24 Broker Integration Hub write-only onboarding policy (tf-p5-f3-t02).
# Permits creating, rotating (merge-patch), and wiping broker credentials under
# secret/data/truefill/brokers/* with ZERO raw secret readback and ZERO access
# to alerting, backup, internal, or transit signing paths.

path "secret/data/truefill/brokers/*" {
  capabilities = ["create", "update", "patch", "delete"]
}

path "secret/metadata/truefill/brokers/*" {
  capabilities = ["read", "list", "delete"]
}

path "secret/data/truefill/alerting/*" {
  capabilities = ["deny"]
}

path "secret/data/truefill/backup/*" {
  capabilities = ["deny"]
}

path "secret/data/truefill/internal/*" {
  capabilities = ["deny"]
}

path "transit/*" {
  capabilities = ["deny"]
}

path "sys/*" {
  capabilities = ["deny"]
}
