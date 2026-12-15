#!/usr/bin/env bash
set -euo pipefail
base="${BASE_URL:-http://127.0.0.1:8080}"
curl --fail --silent --show-error --include "$base/health/live"
# 503 is expected: DB and OIDC are not integrated at NOTE-01.
code=$(curl --silent --show-error --output /dev/null --write-out '%{http_code}' "$base/health/ready")
test "$code" = 503
printf '\nReadiness: %s (expected)\n' "$code"
