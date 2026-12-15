#!/usr/bin/env bash
set -euo pipefail
umask 077
# Only this one-shot administrative container can read the original host secrets.
read_secret() {
  local value
  value=$(cat "/run/secrets/$1")
  if [[ "$1" == postgres_bootstrap_password && "$value" == *$'\r' ]]; then
    # NOTE-01 on Windows could write CRLF; PostgreSQL file_env preserves CR.
    [[ "${value%$'\r'}" =~ ^[0-9a-f]{64}$ ]] || return 1
  else
    [[ "$value" =~ ^[0-9a-f]{64}$ ]] || { echo 'Invalid generated database secret' >&2; return 1; }
  fi
  printf '%s' "$value"
}
PGPASSWORD=$(read_secret postgres_bootstrap_password)
export PGPASSWORD
NOTES_RUNTIME_PASSWORD=$(read_secret notes_runtime_password)
export NOTES_RUNTIME_PASSWORD
NOTES_MIGRATOR_PASSWORD=$(read_secret notes_migrator_password)
export NOTES_MIGRATOR_PASSWORD
RAUTHY_DB_PASSWORD=$(read_secret rauthy_db_password)
export RAUTHY_DB_PASSWORD
# Do not echo queries/errors containing passwords. Inspect DB privately if it fails.
if ! psql -X -q -h postgres -U postgres -d postgres -f /bootstrap/bootstrap.sql >/dev/null 2>&1; then
  echo 'Database provisioning failed; verify bootstrap password and database ownership privately.' >&2
  exit 1
fi
write_url() {
  local directory=$1 role=$2 password=$3
  # Atomic replacement; URL volume readable only by the corresponding non-root process.
  local tmp
  tmp=$(mktemp "$directory/.url.XXXXXX")
  printf 'postgresql://%s:%s@postgres:5432/notes_service?sslmode=disable\n' "$role" "$password" > "$tmp"
  chown 10001:10001 "$tmp"
  chmod 0400 "$tmp"
  mv -f "$tmp" "$directory/url"
}
write_url /runtime-secret notes_runtime "$NOTES_RUNTIME_PASSWORD"
write_url /migrator-secret notes_migrator "$NOTES_MIGRATOR_PASSWORD"
echo 'Database roles and isolated credentials provisioned.'
