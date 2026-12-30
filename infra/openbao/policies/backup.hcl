# TrueFill backup worker OpenBao policy (rclone crypt key only).
path "secret/truefill/c13/rclone_crypt" {
  capabilities = ["read"]
}

path "secret/data/truefill/c13/rclone_crypt" {
  capabilities = ["read"]
}
