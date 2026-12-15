# NOTE-01 | Foundation implementation report

**State: BLOCKED (implementation candidate prepared; acceptance not established).**

Baseline: `2d81216` (`design-baseline`), with original ancestor `8f95ba4`.
Branch: `feature/NOTE-01-foundation`. `main` is unchanged. No hosted PR, merge, completion tag or release has been created.

## Implementation commits

- `64459a0` — Rust development API, environment configuration, structured JSON logging, correlation IDs, liveness, provisional readiness, redacted errors, Unix and Windows signal shutdown, config and router tests.
- `ca23e1c` — Docker/Compose skeleton, private PostgreSQL, non-root API, loopback published port, secret bootstrap, test scripts, CI matrix, static OpenAPI, cURL scripts and foundation ADR.
- A subsequent documentation commit records this report, README, changelog, contributing guidance and roadmap status. Obtain exact full tip with `git rev-parse HEAD`.

## Contracts and scope

GET/HEAD `/health/live` returns 200; GET/HEAD `/health/ready` returns 503 until required application dependencies are integrated. GET responses are JSON. Unknown route and unsupported method have generic 404/405 envelopes. These are implemented source contracts, not observed HTTP responses. Server binds loopback by default and requires explicit development mode. Compose uses an explicit non-loopback bind in the container and publishes host loopback only. The API has no database credentials; PostgreSQL has no published port. Production mode is intentionally rejected. No application tables, OIDC, users, notes or sharing endpoints have been introduced. No production readiness or security claim.

## Evidence

Environment: Debian 13 x86_64 container. Git and Python present; Cargo, rustc and Docker not installed or on PATH. Attempts to reach `static.rust-lang.org` and `index.crates.io` failed at DNS resolution. No actual Ubuntu host, Windows, Intel macOS, Apple Silicon macOS or ARM64 container was available.

| Check | Result |
|---|---|
| Original design commits and baseline tag inspected | PASS |
| `python scripts/test-readme-guard.py` | PASS, 2 tests |
| `python scripts/check-readme-notes.py design-baseline` | PASS, exact protected bytes |
| `python -m py_compile scripts/*.py` | PASS |
| `bash -n` for each shell script | PASS |
| Python TOML/YAML/JSON parsing and response JSON schema syntax | PASS (static, not Docker/OpenAPI full validation) |
| Static Compose assertions: no DB host port, private DB network, loopback API, no DB secret on API, read-only API | PASS (not runtime verification) |
| Temporary isolated secret generation and repeated run | PASS; 64 hex characters, existing bytes preserved |
| `git check-ignore` for secrets, .env and build artifacts | PASS |
| `git diff --cached --check` on staged commits | PASS |
| `cargo generate-lockfile` | NOT RUN; executable and registry access unavailable |
| `cargo fmt --all -- --check` | NOT RUN; Rust unavailable; source formatting may need corrections |
| `cargo clippy --locked --all-targets -- -D warnings` | NOT RUN; Rust unavailable |
| `cargo test --locked` | NOT RUN; Rust unavailable |
| `cargo build --release --locked` | NOT RUN; Rust unavailable |
| `python scripts/smoke-native.py` | NOT RUN; no compiled binary |
| `docker compose config --quiet`, actual Compose smoke and container stop | NOT RUN; Docker unavailable |
| PowerShell script execution, native Windows/macOS/Ubuntu/ARM64 jobs | NOT RUN; no target environment |
| Dependency advisories, full dependency licenses, image digest/architecture verification and container security scan | NOT RUN; graph/image not resolved |

Rust unit/router tests and native smoke tests are supplied but were not executed. CI workflow is provided but has not been run. Static checks do not establish Rust type correctness, HTTP status behavior, compatibility or production security. Cargo.lock is absent, not synthesized. Dockerfile and CI require a real committed lockfile, so build is currently blocked until bootstrap. Exact dependency and image versions are candidate selections; runtime base uses a mutable Debian release tag and image digests are not resolved yet. Review direct and transitive dependency advisories before acceptance.

## Decisions

Caddy selected for future reverse proxy (not deployed yet); no open-source license assumed. PostgreSQL 17.12 bootstrap skeleton, exact direct crate versions, Rust 1.95.0, development-only environment configuration and static health OpenAPI are described in ADR-001. README's user notes unchanged. The 15-PR baseline is maintained because the suggested consolidation was not explicitly adopted. No unrelated feature work.

## Remaining acceptance gates

On a connected development host, generate Cargo.lock, review dependency resolution and run rustfmt; commit resulting lock and reviewed formatting. Run the complete locked checks, native smoke and Compose smoke from README. Resolve any compile/test defects, check image digests and platform support, and collect platform evidence. Once NOTE-01 acceptance is established, merge the feature branch into main and annotate `note-01`. Next planned scope is NOTE-02 (real PostgreSQL schema, SQLx migration roles and readiness). This is a continuation of NOTE-01 qualification, not an invented new PR or a reason to rewrite the service.
