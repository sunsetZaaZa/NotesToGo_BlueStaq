# Changelog

## Unreleased | NOTE-02 database candidate

- Introduce eight SQLx migrations covering identities, teams, resource catalog, notes, revisions, sharing, audit, organization and attachments.
- Provision separate notes and Rauthy databases; separate runtime, migration and bootstrap credentials; default-deny runtime content access.
- Add bounded migration runner, schema checksum readiness and transaction-scoped advisory lock helper.
- Add real PostgreSQL constraint, privilege, upgrade and contention regression tests (not executed here).
- Preserve granular commits and README notes; qualification remains blocked without Rust, PostgreSQL, Docker and registry access.

## NOTE-01 foundation candidate

- Add Rust/Axum/Tokio development health service, configuration, redacted JSON logs, request IDs and signal shutdown.
- Add private PostgreSQL Compose skeleton, non-root API Dockerfile and local bootstrap-secret generator.
- Add native checks, health smoke tests, CI candidate matrix, route contract and cross-platform documentation.
- Qualification blocked: Cargo, Docker and network access unavailable in implementation environment. Cargo.lock and runtime results are not fabricated. No milestone tag yet.

## Design baseline

- Technical design and 15-PR plan established in actual Git commits.
