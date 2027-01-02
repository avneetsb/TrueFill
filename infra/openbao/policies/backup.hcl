# TrueFill backup worker OpenBao policy (rclone crypt key only).
path "secret/truefill/lakehouse/rclone_crypt" {
  capabilities = ["read"]
}

path "secret/data/truefill/lakehouse/rclone_crypt" {
  capabilities = ["read"]
}
