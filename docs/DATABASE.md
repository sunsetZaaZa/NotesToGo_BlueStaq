# Database setup and schema (NOTE-11 candidate)

## Model and decisions

PostgreSQL 17, SQLx 0.8.6. One immutable individual owner per resource; team membership does not expose personal resources. Root/unorganized notes are allowed. NOTE-05 adds read-side RLS and direct/inherited/delegated grant evaluation. NOTE-09 adds guarded share mutations and actor-scoped projections. NOTE-06 exposes guarded collection mutations and permission-filtered list/get endpoints.

```mermaid
erDiagram
    USERS ||--o{ TEAM_MEMBERS : joins
    TEAMS ||--o{ TEAM_MEMBERS : has
    TEAMS ||--o{ TEAM_INVITATIONS : issues
    USERS ||--o{ RESOURCES : owns
    RESOURCES ||--o{ RESOURCES : contains
    RESOURCES ||--o| COLLECTIONS : details
    RESOURCES ||--o| NOTES : details
    NOTES ||--o{ NOTE_REVISIONS : snapshots
    RESOURCES ||--o{ SHARES : shared
    SHARES ||--o{ SHARE_RECIPIENTS : grants
    SHARE_RECIPIENTS ||--o{ SHARE_RECIPIENTS : delegates
    NOTES ||--o{ ATTACHMENTS : contains
    NOTE_REVISIONS ||--o{ REVISION_ATTACHMENTS : references
    ATTACHMENTS ||--o{ REVISION_ATTACHMENTS : referenced
    NOTES ||--o{ NOTE_TAGS : labeled
    TAGS ||--o{ NOTE_TAGS : labels
    RESOURCES ||--o{ USER_RESOURCE_PREFERENCES : organized
```

Migration order: 0001 identity/team, 0002 resource catalog, 0003 note/revisions, 0004 sharing, 0005 organization/audit, 0006 attachment metadata/jobs, 0007 role boundary/source owner, 0008 default function privileges, 0009 restricted user/team administration grants, 0010 bounded ACL evaluation, 0011 resource RLS, 0012 collection helpers, 0013 guarded collection mutations, 0014 batch trash/restore, 0015 note creation/update, 0016 note move/delete/restore, 0017 snapshot integrity, 0018 historical content restore, 0019 version conflict metadata, 0020 share projections, 0021 guarded share mutations/cascade, 0022 tags/preferences, 0023 duplicate/archive, 0024 trash/purge. `resources` has generated subtype detail keys and deferred reciprocal foreign keys, preventing incomplete or wrong-kind rows at commit. Team owner must match exactly one member with role owner; transfer updates both in one transaction. Same-owner parent FK prohibits cross-owner and non-collection parents; cycle/depth checks enforced by NOTE-06 collection mutations. Note format checks are shallow JSONB shape checks, not rich-text semantic validation. Generated `simple` search vector indexes title and server-extracted text. Grant source must refer to a grant received by the grantor under the same owner, and source is mandatory unless grantor is owner. Exact ancestry, capability ceilings and source state/cycles are evaluated centrally in 0010; NOTE-09 materializes durable cascade revocation/downgrade and advances affected share versions. The numeric permission mask is documented in 0004; collection responses expose effective masks, not delegation authority. Revisions have no runtime DML; audit permits append-only INSERT for user/team actions with no runtime read, update or delete. NOTE-05/08 must restrict future DML. Contiguous revisions and full semantic invariants are not claimed solely from the DDL.

## Roles and lifecycle

| Role | Access |
|---|---|
| postgres | Dedicated cluster bootstrap only; no API credential |
| notes_migrator | Owner of notes_service; schema and migration ledger; no Rauthy DB connect |
| notes_runtime | CONNECT to notes_service, USAGE public, SELECT migration ledger; scoped column grants for profiles, teams/members/invitations, append-only audit; RLS-filtered resource/content/history reads, no raw content writes or schema DDL; narrow guarded collection functions only |
| rauthy_service | Owner of rauthy; no notes_service connect; Rauthy process isolated in NOTE-03 |

The migration runner checks database and role names; runtime pool checks its role and denies elevated role flags. NOTE-04 administration authorization is enforced in the REST layer under the ACL lock; NOTE-05 adds content read RLS before resource routes. See [AUTHORIZATION.md](AUTHORIZATION.md) for scope and limits. Use a dedicated cluster or have a DBA provision equivalent roles/database privileges; do not execute the development bootstrap on a shared production cluster. The SQLx migration ledger checks exact embedded versions, success and checksums; it is not a full schema drift detector. Bootstrap reasserts configured application role passwords; keep generated files, credential volumes and DB volume private. Do not change bootstrap password file on an existing cluster without explicit password rotation. Secrets in volume snapshots are sensitive. Use LF for generated secrets; prior Windows bootstrap CRLF is preserved for existing NOTE-01 clusters. No Rauthy admin secret is present.

## Docker Compose (recommended)

From repository root after generating and committing reviewed Cargo.lock:

```sh
python scripts/init-dev-secret.py
docker compose config --quiet
docker compose up --build -d --wait --wait-timeout 180
docker compose ps -a
curl -i http://127.0.0.1:8080/health/ready
```

Expected API live 200; ready 200 when both database and identity keys are ready, 503 `IDENTITY_NOT_READY` when identity is unavailable; 503 `DATABASE_NOT_READY` when database is unavailable. Bootstrap and migrate exit 0; no public PostgreSQL port. Only bootstrap sees original host secrets; runtime and migrator have separate read-only URL volumes, non-root UID 10001. Existing NOTE-01 DB volume is retained; initialization runs even on an existing cluster, unlike entrypoint-only initial scripts. `docker compose down` preserves data. Reapply migrations with `docker compose run --rm --no-deps migrate` after bootstrap and while API traffic is stopped for future upgrades. Rebuild/recreate containers after code change. No production deployment yet.

## Native PostgreSQL + API (all operating systems)

Install PostgreSQL 17 and psql using your platform's PostgreSQL distribution. Have a DBA initialize a dedicated cluster and provision roles/databases using `infrastructure/postgres/bootstrap.sql` with `NOTES_RUNTIME_PASSWORD`, `NOTES_MIGRATOR_PASSWORD`, `RAUTHY_DB_PASSWORD` set securely in the environment of psql (the script uses `\\getenv`). Connect as cluster admin to `postgres` database and execute `psql -X -v ON_ERROR_STOP=1 -d postgres -f infrastructure/postgres/bootstrap.sql` with appropriate host/admin configuration. Do not put passwords on the command line. Protect your shell environment and secret files. Separate role URLs should use URL-encoded credentials; example format `postgresql://notes_runtime:ENCODED_SECRET@127.0.0.1:5432/notes_service?sslmode=verify-full`. Configure server TLS and CA verification; for isolated loopback development with no TLS use `sslmode=disable` explicitly. Use absolute URL-file paths for convenience.

Bash:

```sh
export NOTES_ENV=development
export NOTES_MIGRATION_DATABASE_URL_FILE=/secure/path/migrator-url
cargo run --release --locked -- --migrate
unset NOTES_MIGRATION_DATABASE_URL_FILE
export NOTES_DATABASE_URL_FILE=/secure/path/runtime-url
cargo run --release --locked
```

PowerShell:

```powershell
$env:NOTES_ENV = 'development'
$env:NOTES_MIGRATION_DATABASE_URL_FILE = 'C:\secure\migrator-url'
cargo run --release --locked -- --migrate
if ($LASTEXITCODE -ne 0) { throw 'Migration failed' }
Remove-Item Env:NOTES_MIGRATION_DATABASE_URL_FILE
$env:NOTES_DATABASE_URL_FILE = 'C:\secure\runtime-url'
cargo run --release --locked
```

Never configure migration credentials in the HTTP process. Runtime pool default 10/max 50, acquire timeout 2 seconds, statement timeout 5 seconds, readiness bounded 3 seconds. Migration dedicated connection, SQLx advisory locking, lock timeout 10 seconds, statement timeout 60 seconds, overall timeout 120 seconds. Future write/read authorization transactions use `begin_acl` with exclusive/shared transaction lock and READ COMMITTED, 2-second lock timeout; do not hold across external I/O. SQL queries use dynamic typed SQLx queries; no DB-bound query macros, so no `.sqlx` query cache is required at this stage. The embedded `migrate!` macro reads local files only and build.rs tracks migrations. Cargo.lock still required for reproducibility.

## Tests and upgrade policy

After starting disposable Compose stack:

```sh
docker compose run --rm --no-deps migrate
docker compose run --rm --no-deps --entrypoint bash db-bootstrap /tests/check.sh
```

The fixture inserts actual rows and rolls back; checks FK/check/unique violations and role connection/DDL denials. CI adds failure/recovery readiness. On a dedicated **empty** database provisioned as above, set `NOTES_TEST_FRESH_DATABASE=1`, runtime and migration URLs (`NOTES_DATABASE_URL` or file; migration URL directly for test), then run `cargo test --locked --test database -- --ignored --nocapture`. Test applies 0001 first and upgrades using two migration runners, tests replay, checksum mismatch and shared/exclusive ACL contention. Never run on production. It leaves schema installed. Tests require real PostgreSQL; no substitute database accepted. No actual runtime results available in current environment.

Migration files are append-only once distributed; never modify applied SQL or repair the ledger casually. For production upgrade, stop API/writers, back up PostgreSQL and attachment data, rehearse restore on separate cluster, run migrations with restricted migrator, verify ledger/readiness and release, then resume. Forward fix preferred. Roll back incompatible schema by restoring a consistent pre-upgrade backup and matching binary, not by destructive down migrations. Backup/restore and operational qualification are NOTE-14/15.

## NOTE-06 collection writes

The runtime role executes fixed-search-path guarded collection functions only, not unrestricted table DML. Mutation and audit share the ACL lock and transaction. Migrations 0012–0014 implement safe hierarchy, exposure checks, permanent invalid-grant revocation on moves, archive and batch delete/restore with note snapshots. See [COLLECTIONS.md](COLLECTIONS.md). Database migration/runtime tests are still unexecuted.

## NOTE-07 note writes

Migrations 0015–0016 add guarded note mutations. Note creation and every version bump atomically persist a full immutable snapshot via the existing private snapshot helper. Server-derived search text is bounded to 128 KiB; JSONB source remains complete. SQL validates the storage envelope; full semantic content validation is in Rust (trusted runtime boundary). No raw runtime DML on notes or revisions. See [NOTES.md](NOTES.md).

## NOTE-08 revision integrity and historical restoration

0017 validates existing revision continuity and current-content agreement before installing deferred snapshot checks. It refuses an inconsistent upgrade instead of generating fictional historical content. Constraint triggers use indexed lookups for latest and predecessor snapshots and run at transaction completion. Runtime has no raw revision mutation privileges. 0018 adds a narrow historical restore function with read/edit/history authorization; search text is recalculated by Rust, restored_from_version is stored, and ACL, hierarchy and lifecycle are not modified. NOTE-12 extends this function to restore retained managed attachments. 0019 replaces existing version guards with equivalent checks carrying expected/current version numbers for authorized conflicts. Earlier migrations are unchanged. See [REVISIONS.md](REVISIONS.md).

## NOTE-09 share projections and mutations

0020 adds actor-scoped share detail, incoming/outgoing/resource lists and share audit views. 0021 implements versioned recipient-set mutation and permanent cascade via private source lineage. The runtime role receives EXECUTE only on bounded share entry points, not SELECT or DML on `shares` or `share_recipients`; the existing RLS evaluator remains the live authority for content. Mutations use the established exclusive advisory transaction lock. Downstream reductions intersect existing masks, never increase them; revocation is durable even on dormant scopes. The migration files 0001–0019 remain unchanged. See [SHARING.md](SHARING.md) for API contracts and tests.

## NOTE-10 organization and purge

Runtime may execute scoped tag, preference, duplicate, archive and trash functions, but cannot read/write organization tables directly. Note tag assignment/removal and archive changes version and snapshot content. Purge deletes dependent rows, including revisions and revoked grant lineage, under the ACL transaction lock; audit metadata survives. NOTE-12 extends purge and duplicate to manage immutable attachment references. See [ORGANIZATION.md](ORGANIZATION.md).

## NOTE-11 search

Migration 0025 adds a GIN index over collection names using the simple dictionary and an actor-scoped search/list projection. Existing note vectors are reused, and no raw access to tag or preference tables is granted. Ranking occurs after current ACL filtering. No historical content indexing or snippets. The 128 KiB derived-text limit remains. See [SEARCH.md](SEARCH.md) for SQL planning fixture and test instructions.

### NOTE-12 attachment storage

0026 reserves quota and hides staged uploads, publishes only after current edit/version checks, and provides narrow metadata and cleanup functions. 0027 derives note-scoped attachment references for each revision, rather than copying the preceding revision's links, and restores only valid retained references. 0028 rewrites current attachment references on duplication and queues physical cleanup after the final logical reference is removed. Object keys may be shared across independently authorized logical attachments; they are immutable, never reused, and charged logically per owner. All mutations use the existing ACL lock. Runtime cannot read or modify raw attachment tables. See [ATTACHMENTS.md](ATTACHMENTS.md).
