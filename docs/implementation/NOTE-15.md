# NOTE-15 | Production deployment, cross-platform qualification and release

State: **BLOCKED / final planned source candidate**, not accepted release.
Baseline: `d34ecef` (NOTE-14, 161 commits). Branch: `feature/NOTE-15-release`.

## Changes

- Explicit development and production config; production rejects documentation and dev transport, requires HTTPS identity, database and explicit absolute storage root for serving. The separate migration process still needs only migrator credentials. Existing development behavior is preserved.
- Standalone `compose.production.yaml`: Caddy TLS on 80/443, two hostnames, no published backend ports, private DB/edge networks, exact Caddy identity-edge address trusted by Rauthy, authenticated SMTP and restart policy. Rauthy outbound network is not restricted to specific destinations. Internal PostgreSQL and proxy hops assume a trusted single host. Existing identity and schema are reused.
- Production env example and preflight, dedicated fresh secrets and interactive SMTP password input, production Rauthy config and PKCE helper accepting canonical HTTPS issuer. SMTP credential format is deliberately limited to safe literal strings; no production SMTP or issuer discovery actually tested. Production Swagger disabled; static client documentation retained.
- Cold physical backup format 2 includes eight volumes, eight secret files, production env, exact source and PostgreSQL/Rauthy/Caddy image IDs. Format 1 remains compatible. Restore stays stopped, refuses existing targets or wrong mode; archives require independent encryption/authentication. Live backup/restore not executed, including Caddy volumes and native filesystem durability.
- HTTPS smoke script checks redirects, HSTS, canonical discovery/JWKS, liveness/readiness, unauthorized requests and hidden docs. Production image scan selects actual Caddy image rather than Mailpit. Candidate OCI build workflow targets AMD64/ARM64; no artifacts from that workflow have been generated here.
- Deployment, recovery, cloud/physical hosting and native OS matrix documented. No new application endpoints, Rust dependencies or migrations. All 127 API contracts and 28 prior migrations remain identical to NOTE-14, as does development Compose.

## Actual verification

Environment: Linux x86_64 container, Python 3.13.5. Git, Bash, Python, PyYAML and jsonschema available. Rustup, Rust, Cargo, Docker, psql, Caddy, Trivy absent. Cargo.lock absent. `bash scripts/check.sh` exited nonzero at missing-lock gate; no compilation attempted. No installed binary, Docker config validation, production HTTPS, Rauthy, database, SMTP, scans or cloud/native target runtime has been established.

- `python scripts/test-api-clients.py`: 8 passed (static and local HTTP stub, not service).
- `python scripts/test-backup-restore.py`: 10 passed (host archive and mode guards, no Docker).
- `python scripts/test-production-preflight.py`: 8 passed (host input validation, TOML rendering in a simulated directory with ownership changes omitted, no Docker).
- `python scripts/test-readme-guard.py`: 2 passed.
- `python scripts/generate-api-clients.py --check`: PASS, 127 operations.
- `python scripts/check-readme-notes.py d34ecef`: PASS.
- Python 3.10 grammar parse, JSON/TOML/YAML parsing, Bash syntax: PASS. Python 3.11+ required to execute the TOML-render regression test (CI uses 3.12).
- Static production Compose topology checks (only Caddy ports, DB private, no dev transport/Mailpit, private docs, exact proxy address, eight volumes) passed; not `docker compose config` or an actual network test.
- Git integrity and whitespace checks passed. Packaging verification is reported in the distributed report/manifest after this commit.

## Decisions / remaining acceptance blockers

Caddy, two independent public DNS names, manually provisioned Rauthy users, TLS SMTP on ports 465/587, fixed proxy network, cold physical backup and local attachment disk selected for single-host deployment. Image tags are version pins, not immutable digests. Docker base/package and image digests need qualification; exact Rauthy 0.38.3 settings and discovery must be verified against live service. SMTP and DNS operator values are not supplied. No license selected. No promise of portability beyond documented architecture. No cloud deployment or target native build executed. The production profile does not include HA, live backups, a CDN or managed cloud databases. No release tag, executable or image supplied. See RELEASE_QUALIFICATION.md for all outstanding gates.

Next numbered PR: none. Continue qualification/actual defect correction within NOTE-15; no new feature series required. The next concrete action is dependency resolution, committed lockfile, formatting/build/tests on a connected development host, then disposable Compose and end-to-end tests. Do not bypass qualification or use with real sensitive data until accepted.
