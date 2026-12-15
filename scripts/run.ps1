$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $env:NOTES_ENV = 'development'
    & cargo run --locked
    if ($LASTEXITCODE -ne 0) { throw "cargo run failed: $LASTEXITCODE" }
} finally { Pop-Location }
