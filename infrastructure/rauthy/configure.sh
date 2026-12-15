#!/usr/bin/env bash
set -euo pipefail
umask 077
read_hex() {
  local value
  value=$(cat "/run/secrets/$1")
  [[ "$value" =~ ^[0-9a-f]{64}$ ]] || { echo 'Invalid Rauthy secret' >&2; exit 1; }
  printf '%s' "$value"
}
pg=$(read_hex rauthy_db_password)
raft=$(read_hex rauthy_raft_secret)
api=$(read_hex rauthy_api_secret)
enc=$(cat /run/secrets/rauthy_encryption_key)
[[ "$enc" =~ ^[A-Za-z0-9+/]{43}=$ ]] || { echo 'Invalid Rauthy encryption key' >&2; exit 1; }
# Persistent encryption key is supplied by the operator; do not regenerate on restart.
# Refuse to replace a different existing encryption key accidentally.
if [[ -f /config/config.toml ]] && ! grep -Fq "keys = ['notesdev/$enc']" /config/config.toml; then
  echo 'Rauthy encryption key changed; restore the original secret or perform documented rotation.' >&2
  exit 1
fi
file=$(mktemp /config/.config.XXXXXX)
trap 'rm -f "$file"' EXIT
cat > "$file" <<TOML
[cluster]
node_id = 1
nodes = ['1 localhost:8100 localhost:8200']
listen_addr_api = '127.0.0.1'
listen_addr_raft = '127.0.0.1'
data_dir = '/app/data'
secret_raft = '$raft'
secret_api = '$api'
[database]
hiqlite = false
pg_host = 'postgres'
pg_user = 'rauthy_service'
pg_password = '$pg'
pg_db_name = 'rauthy'
pg_tls = 'disable'
[server]
scheme = 'http'
port_http = 8080
pub_url = 'localhost:8081'
proxy_mode = false
http_workers = 2
[encryption]
keys = ['notesdev/$enc']
key_active = 'notesdev'
[webauthn]
rp_id = 'localhost'
rp_origin = 'http://localhost:8081'
rp_name = 'Notes Service (development)'
[bootstrap]
bootstrap_dir = '/app/bootstrap'
admin_email = 'admin@localhost'
[user_registration]
enable = false
[dynamic_clients]
enable = false
[ephemeral_clients]
enable = false
[email]
rauthy_admin_email = 'admin@localhost'
[email.smtp]
smtp_url = 'mailpit'
smtp_port = 1025
smtp_tls_mode = 'danger-insecure'
smtp_from = 'Notes Identity <rauthy@localhost>'
TOML
chown 10001:10001 "$file" /data
chmod 0700 /data
chmod 0400 "$file"
mv -f "$file" /config/config.toml
# The read-only mounted config directory itself needs traversal by UID 10001.
chmod 0755 /config
printf 'Rauthy development configuration prepared.\n'
