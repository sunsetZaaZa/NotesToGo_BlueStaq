$ErrorActionPreference = 'Stop'
$base = if ($env:BASE_URL) { $env:BASE_URL } else { 'http://127.0.0.1:8080' }
& curl.exe --fail --silent --show-error --include "$base/health/live"
if ($LASTEXITCODE -ne 0) { throw 'Liveness check failed' }
$code = & curl.exe --silent --show-error --output NUL --write-out '%{http_code}' "$base/health/ready"
$expected = if ($env:EXPECT_READY) { $env:EXPECT_READY } else { '200' }
if ($LASTEXITCODE -ne 0 -or $code -ne $expected) { throw "Unexpected readiness: $code" }
Write-Output "Readiness: $code (expected)"
