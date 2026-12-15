# Notes Service

## Personal Project Notes

<!-- BEGIN USER NOTES -->

Add personal project notes here.

<!-- END USER NOTES -->

---

## Project status

**NOTE-02 implementation candidate (qualification blocked).** SQLx pool, eight PostgreSQL migrations, database provisioning and checksum-based readiness are present in source. Only health endpoints are exposed. Rauthy, resource authorization and note CRUD remain subsequent PRs. Cargo.lock has not been generated because Cargo and registry access were unavailable. Follow the bootstrap instructions on a connected machine; do not use this candidate for production.

## Design and roadmap

- [Technical design](docs/DESIGN.md)
- [Implementation plan](docs/PR_PLAN.md)
- [Foundation decisions](docs/implementation/ADR-001-foundation.md)
- [NOTE-01 report](docs/implementation/NOTE-01.md)
- [NOTE-02 report](docs/implementation/NOTE-02.md)
- [Database setup and schema](docs/DATABASE.md)

## Libraries and tools

Exact direct dependency pins are in `Cargo.toml`; full transitive versions require a generated `Cargo.lock`.

| Library | Version | Use |
|---|---|---|
| Axum | 0.8.9 | HTTP routes, middleware and JSON responses |
| Tokio | 1.50.0 | Async runtime, sockets and shutdown signals |
| Serde | 1.0.228 | Typed JSON responses |
| Tracing | 0.1.44 | Structured events |
| Tracing Subscriber | 0.3.23 | JSON logging |
| UUID | 1.20.0 | Server-generated request IDs |
| Serde JSON (test) | 1.0.149 | JSON assertions |
| Tower (test) | 0.5.3 | In-process router tests |
| SQLx | 0.8.6 | Async PostgreSQL pool, typed dynamic queries, embedded migrations and Rustls TLS |

Rust 1.95.0 (edition 2024); Python 3.10+ for developer scripts; Git; Docker Engine/Desktop with Compose v2 for containers. PostgreSQL 17.12 is the development container pin. Rauthy itself is not deployed yet.

## Installation and native execution

Clone the supplied Git bundle, preserving the candidate branch:

```sh
git clone -b feature/NOTE-02-database Notes_Service_NOTE-02.bundle notes-service
cd notes-service
```

Install [Rustup](https://rustup.rs/) and Git on each platform:

- **Windows 11 x64:** install Visual Studio Build Tools (Desktop development with C++, including Windows SDK), Rustup with the MSVC toolchain, Python and Git. Use PowerShell, no WSL needed for the native API. Docker Desktop is optional for native mode.
- **Ubuntu 24.04 x64/ARM64:** `sudo apt update && sudo apt install -y build-essential curl git python3` then install Rustup. Install Docker Engine and Compose v2 from Docker's Ubuntu instructions if using Compose.
- **macOS Intel/Apple Silicon:** `xcode-select --install`, install Rustup, Git and Python 3. Use the native architecture toolchain. Docker Desktop must support the installed macOS release and architecture.

The checked-in `rust-toolchain.toml` selects Rust 1.95.0, rustfmt and Clippy. From the repository root on all platforms:

```sh
rustc --version
cargo --version
# One-time candidate bootstrap (requires Internet):
cargo generate-lockfile
cargo fmt --all
# Review the resolved dependency graph and formatting; commit Cargo.lock and reviewed formatting changes.
cargo tree --locked
cargo build --release --locked
```

This one-time bootstrap is an outstanding NOTE-01 gate, not normal release installation. Subsequent builds use the committed lockfile. Run with the explicit development mode. With no database URL, liveness is available but database readiness fails closed. For actual DB integration on native Windows, Ubuntu or macOS, provision the separate database roles using [DATABASE.md](docs/DATABASE.md), set the runtime URL or URL file, then run the migration command using the separate migration credential.

Bash (Ubuntu/macOS):

```sh
export NOTES_ENV=development
cargo run --release --locked
```

PowerShell (Windows):

```powershell
$env:NOTES_ENV = 'development'
cargo run --release --locked
```

The default address is `127.0.0.1:8080`. Stop with Ctrl+C. On Unix, SIGTERM also requests graceful shutdown; on Windows Ctrl+Break is supported. Native app does not load `.env` files implicitly.

## Docker Compose (primary deployment foundation)

Requires a generated, reviewed Cargo.lock before building the Dockerfile. Install a compatible Linux-container runtime on Windows/macOS and Docker Compose v2 on all platforms. Copy `.env.example` to `.env` (`cp` on Bash, `Copy-Item` on PowerShell) if customizing the port. From the root:

```sh
python scripts/init-dev-secret.py
# use python3 instead of python if necessary
docker compose config --quiet
docker compose up --build -d --wait --wait-timeout 120
docker compose ps
docker compose logs api
```

The generator creates four random local secrets without printing or overwriting their contents. `db-bootstrap` provisions isolated databases and role-specific URL volumes; `migrate` applies embedded migrations with the migrator credential and exits; the API starts only after that succeeds. Restrict access to the `secrets` directory with OS permissions (on Windows set appropriate ACLs); do not commit it. Compose exposes the API only on host loopback and does not publish PostgreSQL. The API container healthcheck uses liveness. Overall readiness still returns 503 until Rauthy is available. `NOT_READY` means the database migration ledger matches the embedded migrations; `DATABASE_NOT_READY` indicates missing configuration, database failure or ledger mismatch. The PostgreSQL bootstrap password is only used at initial database initialization; changing the file does not rotate an existing database password.

Stop with `docker compose down` (named DB volume retained). **Do not run `docker compose down -v` unless intentionally destroying development data.** Production TLS, Rauthy, application authorization and persistent attachment handling are subsequent PRs. Cloud VM installation uses the same Compose skeleton, but it is not yet a production deployment or Internet-facing service.

## Configuration

| Name | Default | Meaning |
|---|---|---|
| `NOTES_ENV` | none | Must be `development` at NOTE-02; otherwise startup fails |
| `NOTES_BIND` | `127.0.0.1:8080` | IP socket address, nonzero port; IPv6 uses brackets |
| `NOTES_ALLOW_NON_LOOPBACK` | `false` | Must be explicitly `true` for non-loopback development bind; Compose sets this internally |
| `NOTES_HOST_PORT` | `8080` | Compose host port, loopback only |
| `NOTES_DATABASE_URL` or `NOTES_DATABASE_URL_FILE` | unset | Runtime PostgreSQL URL or file; exactly one, role `notes_runtime` |
| `NOTES_MIGRATION_DATABASE_URL` or `NOTES_MIGRATION_DATABASE_URL_FILE` | unset | Migration-only URL or file, role `notes_migrator`; do not pass to API |
| `NOTES_DB_MAX_CONNECTIONS` | `10` | Runtime pool limit 1–50 |

For external PostgreSQL, use TLS with `sslmode=verify-full` and a trusted CA. The Compose URL uses `sslmode=disable` on its isolated development network only. Native setup, secret files and `--migrate` instructions are in [DATABASE.md](docs/DATABASE.md).

## REST API reference (implemented candidate)

Base URL: `http://127.0.0.1:8080`. The health routes do not require authentication. No path, query or body parameters are defined for them. GET is the primary method; HEAD returns the same status and headers without a response body. No business endpoints are implemented. OpenAPI: [docs/openapi.json](docs/openapi.json) (static contract; hosted Swagger UI is later).

| Method | Route | Inputs | Success / error |
|---|---|---|---|
| GET / HEAD | `/health/live` | none | 200; GET body `{"status":"live"}` |
| GET / HEAD | `/health/ready` | none | 503; `DATABASE_NOT_READY` for failed DB/schema check, `NOT_READY` for healthy database but missing Rauthy |

Unknown routes return 404 (`NOT_FOUND`); unsupported methods on known routes return 405 (`METHOD_NOT_ALLOWED`). JSON errors use `{"error":{"code":"NOT_READY","message":"Identity provider is not initialized.","requestId":"<server-generated UUID>"}}`. Each routed response has `X-Request-Id`, `Cache-Control: no-store` and `X-Content-Type-Options: nosniff`. Do not log bearer tokens or note contents.

Bash:

```sh
curl -i http://127.0.0.1:8080/health/live
curl -i http://127.0.0.1:8080/health/ready
curl -i -X POST http://127.0.0.1:8080/health/live
bash api-clients/curl/health.sh
```

PowerShell:

```powershell
curl.exe -i http://127.0.0.1:8080/health/live
curl.exe -i http://127.0.0.1:8080/health/ready
.\api-clients\curl\health.ps1
```

For Postman or Bruno, create a GET request to either health URL, choose No Auth, no body, and send. Expected statuses: 200 and 503 respectively. Importable full collections will be maintained as application endpoints are implemented. They are not included at NOTE-02.

## Testing and qualification

Bash: `bash scripts/check.sh`; PowerShell: `.\scripts\check.ps1`. These require Cargo.lock and run formatting, Clippy, tests and locked release build. Then `python scripts/smoke-native.py` runs actual HTTP and shutdown tests against the compiled binary. `python scripts/test-readme-guard.py` verifies marker parsing; `python scripts/check-readme-notes.py design-baseline` verifies the preserved user block against the original design baseline. For later updates use the latest committed pre-edit baseline, not necessarily design-baseline. CI defines native and Ubuntu Compose jobs; these are not test results.

If ready is 503, inspect its error code; `DATABASE_NOT_READY` is expected only without the configured, migrated database. Run `docker compose run --rm --no-deps migrate` and `docker compose run --rm --no-deps --entrypoint bash db-bootstrap /tests/check.sh` against a disposable development stack for migration replay and real PostgreSQL constraint/role tests. See DATABASE.md for the opt-in upgrade and advisory-lock test. If bind fails, check for another process using port 8080 or set `NOTES_BIND` / `NOTES_HOST_PORT` as appropriate. For invalid configuration, set `NOTES_ENV=development`; production is deliberately rejected. See the implementation report for checks actually run and remaining blockers.

## Git history

`git log --all --graph --decorate --oneline` shows the actual design and implementation commits. NOTE-02 extends the NOTE-01 candidate branch. Neither `note-01` nor `note-02` is tagged complete; `main` remains the design baseline until qualification. Your Personal Project Notes block above is reserved for you; automated edits must preserve it byte-for-byte.

## License

Not selected. Package publishing disabled; no open-source license assumed.
