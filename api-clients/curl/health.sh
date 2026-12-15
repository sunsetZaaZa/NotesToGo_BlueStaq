#!/usr/bin/env bash
set -euo pipefail
base="${BASE_URL:-http://127.0.0.1:8080}"
curl --fail --silent --show-error --include "$base/health/live"
# With Compose fully started, readiness must be 200; set EXPECT_READY=503 for a dependency-failure test.
code=$(curl --silent --show-error --output /dev/null --write-out '%{http_code}' "$base/health/ready")
test "$code" = "${EXPECT_READY:-200}"
printf '\nReadiness: %s (expected)\n' "$code"
