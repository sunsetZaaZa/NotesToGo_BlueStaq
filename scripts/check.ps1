$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    if (!(Test-Path Cargo.lock)) { throw 'Cargo.lock missing: run cargo generate-lockfile, review and commit it first.' }
    function Invoke-Cargo { & cargo @args; if ($LASTEXITCODE -ne 0) { throw "cargo failed: $LASTEXITCODE" } }
    Invoke-Cargo fmt --all -- --check
    Invoke-Cargo clippy --locked --all-targets -- -D warnings
    Invoke-Cargo test --locked
    Invoke-Cargo build --release --locked
} finally { Pop-Location }
