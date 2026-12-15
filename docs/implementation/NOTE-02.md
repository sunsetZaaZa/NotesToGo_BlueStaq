# NOTE-02 implementation report

**Status: BLOCKED for qualification; implementation candidate prepared.** Based on NOTE-01 commit `001ab13`. No completion tag or stable merge. Original 15-PR roadmap unchanged. No new note endpoints or Rauthy deployment; these remain in their owning PRs.

## Implemented source and configuration

- SQLx 0.8.6 with Tokio, PostgreSQL, Rustls, migrations/macros/UUID/JSON; separate migration process and runtime pool; bounded query, lock, and migration timeouts. No Cargo.lock generated due to missing toolchain/registry.
- Eight versioned migrations: users and teams/invitations (unique issuer/subject, one owner), resource catalog and collections (immutable ownership, deferred subtype completeness, same-owner collection parent), notes/revisions (JSONB formats, positive versions and GIN search), share grantor/recipient lineage (source recipient and owner FK, permissions mask, immutable revocation), tags/audit/preferences, attachments/revision references/jobs, restricted grants and default privileges.
- Development Compose now provisions roles and separate Notes/Rauthy databases, then applies migrations via a one-shot non-root process before API starts. Runtime and migration credentials live in separate read-only volumes. PostgreSQL not published. No runtime content DML/SELECT grants; RLS and feature privileges are explicitly NOTE-05. Bootstrap reasserts supplied role passwords and refuses unexpected memberships/DB ownership. Bootstrap role secret is not shared with API. External database configuration and TLS guidance documented. Production mode still rejected.
- `/health/live` remains 200; `/health/ready` returns 503 with `DATABASE_NOT_READY` for no database/failed probe/checksum mismatch, or `NOT_READY` for DB ledger healthy but Rauthy missing. Readiness does not independently detect every kind of schema drift. Only health routes exposed.
- `begin_acl` shared/exclusive transaction advisory lock helper for future permissions implementation; SQLx own migration lock uses dedicated connection and bounded lock/statement timeouts. Dynamic typed SQLx queries are used; no query macros requiring online DB metadata. No `.sqlx` cache generated because there are no DB-bound query macros.
- Added actual PostgreSQL SQL regression fixtures, positive fixture and SQLSTATE assertions, runtime/identity isolation checks, upgrade from first real migration through full set, concurrent migration replay and lock contention checks, failure/recovery health smoke in CI. All runtime tests are prepared, not executed here.
- Updated README, database documentation, API contract, changelog and PR plan status. Existing user notes preserved byte-for-byte. Granular genuine commits within PR, not additional numbered PRs.

## Checks executed in this environment

| Check | Result |
|---|---|
| Git history ancestry / git fsck / git diff --check | PASS |
| README personal block vs NOTE-01 / marker tests | PASS; 2 marker tests |
| Python AST parse, TOML, JSON, YAML parse | PASS |
| Bash syntax (`bash -n`) | PASS |
| Static Compose network/credential mounts/dependency assertions | PASS |
| Secret generation: 4 files, distinct, LF for new files, preserve existing CRLF bootstrap, permissions/idempotence | PASS |
| Migration sequence 0001–0008 and LF checks | PASS (not SQL execution) |
| No tracked secret/data/backup paths | PASS |
| Rust compilation, Cargo.lock, rustfmt, Clippy and Rust tests | NOT RUN / BLOCKED |
| PostgreSQL schema initialization, constraint/role tests and lock/upgrade qualification | NOT RUN / BLOCKED |
| Docker Compose config/runtime | NOT RUN / BLOCKED |
| Native Windows/macOS/Ubuntu and cloud runtime | NOT RUN / BLOCKED |

Cargo, rustc, Docker, psql and postgres executables are absent; apt repository and crates registry connectivity checks did not succeed. No simulated PostgreSQL substitute or fabricated lockfile. Actual SQL syntax/DDL compatibility, binary behavior and dependency qualification remain unverified. CI is supplied but not run here.

## Design boundaries and decisions

- Applied proposed individual ownership model, explicit per-recipient grants, owner-only root authority, same-owner parenting, no automatic team-wide sharing. Deeper hierarchy/cycle checks, precise capability ceilings/inherited scope, authorization race handling and cascading grant revocation are feature-level invariants implemented in NOTE-05/06/09, not proven by these schema constraints. Note revision creation and semantic content validation belong to NOTE-07/08. Attachment file operations are NOTE-12. Schema is a candidate, not a claim that these features are enabled.
- Selected SQLx 0.8.6 and PostgreSQL 17.12 retained from NOTE-01. Migration ledger checks exact expected checksums; no automatic migration from HTTP process. Global app transaction lock remains the planned conservative model.
- Fixed role and database names simplify restricted single-server deployment. Runtime default-denies business data at this stage. Existing NOTE-01 bootstrap secret preserved, including Windows CRLF; new secret files LF. Development database bootstrap is for a dedicated cluster only. Native external database must have equivalent roles and TLS config.
- No Rauthy service configuration, no actual identity management, no production TLS or public deployment. No unrelated rewrite. Main remains design baseline; previous candidate branch preserved.

## Remaining qualification and next PR

On a connected Rust/Docker machine, generate and review Cargo.lock, run formatting/lint/tests/build, commit actual lockfile and any reviewed fixes, start the disposable Compose stack, run the real PostgreSQL checks and fresh upgrade/lock test per DATABASE.md. Verify cross-platform builds and native smoke. Record real results and only tag after acceptance. Next planned implementation: NOTE-03 Rauthy deployment and OIDC integration. NOTE-01/02 gates remain tracked, not converted into new numbered PRs.
