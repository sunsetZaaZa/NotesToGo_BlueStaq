# Notes Service | Consolidated Implementation PR Plan

**Post-NOTE-15 user-directed adjustment:** the original roadmap below is historical. One-shot startup and independent API testing are now required. SMTP/Mailpit, email confirmation/recovery and email-targeted invitations are superseded by email-free direct-password registration and UUID-only invitations; see [IDENTITY.md](IDENTITY.md) and [API_TESTING.md](API_TESTING.md).

**Status:** NOTE-01 implementation candidate; qualification blocked · **Revision:** 1.1 · **Date:** 2026-12-14

Companion: [Technical design](DESIGN.md). D01–D07 are agreed requirements; D08–D17 are proposed defaults. The roadmap assumes these defaults unless changed before the relevant PR. All 15 PRs are consolidated implementation targets, not placeholders for dozens of micro-PRs. Each produces working changes, tests, documentation and genuine Git commits; never mark a PR complete based on static inspection alone if a required runtime test was not performed.

## 1. Execution rules

- Continue from this repository/bundle or latest user-modified repository. Verify clean baseline or preserve existing edits; inspect `git log`, `git status` and current README personal notes block. Never overwrite user notes or recreate Git history.
- Implement full scope of the numbered PR in one logical effort; update existing architecture rather than creating parallel subsystems. Use feature branch `feature/NOTE-XX-...`, meaningful conventional commits with NOTE ID, review diff and merge only when applicable gates pass. A local branch/merge is not a hosted PR; disclose if no remote exists.
- Check dependencies/security, format, lint, test and build with locked dependency graph. Run real PostgreSQL/Rauthy/Compose tests when relevant; tests skipped due to unavailable tooling are NOT RUN, not PASS. Maintain a route inventory and OpenAPI examples from the first route, not all at end.
- Each PR report lists actual files/commits, implemented contracts, exact commands/results, tests not run and reasons, design changes, security implications, next PR and genuine blockers. Update changelog and README below protected block. Verify protected bytes against input baseline. Tag `note-XX` only upon acceptance; otherwise retain branch and mark blocked/partial. Do not create fake commits or backdate history.
- Use `git bundle create Notes_Service_NOTE-XX.bundle --all`, verify bundle and clone + fsck, archive source including `.git` (exclude secrets/ignored runtime state), generate binary-capable patch against preceding baseline, checksums. Do not include build cache. User can clone bundle and resume. Use actual commit hash in report. Release tags only after gate.
- No unplanned features or framework rewrites. Defects within scope are fixed in that PR, not deferred to arbitrary follow-up numbers. If optional enhancement not agreed, defer transparently. Record external constraints without inflating the roadmap.

## 2. Dependency and milestone map

| PR | Scope | Dependencies | Planned result |
|---|---|---|---|
| NOTE-01 | Git, Rust API foundation, deployment skeleton | design | Buildable skeleton, health endpoints |
| NOTE-02 | DB schema and migrations | 01 | Validated empty database initialization |
| NOTE-03 | Rauthy OIDC deployment/integration | 01–02 | Real authenticated API requests |
| NOTE-04 | Users, teams, membership and invites | 02–03 | Users organize into teams |
| NOTE-05 | Authorization engine and RLS | 02–04 | Central resource access guard |
| NOTE-06 | Collections and hierarchy | 05 | Folder-like organization |
| NOTE-07 | Note CRUD and three formats | 06 | Versioned notes usable |
| NOTE-08 | Revision and optimistic concurrency | 07 | Shared editing primitives and restore |
| NOTE-09 | Sharing, recipient editing, delegation | 05–08 | Complete secure collaboration |
| NOTE-10 | Organization, trash, preferences | 09 | Lifecycle and organization |
| NOTE-11 | Search and pagination | 09–10 | Authorized search |
| NOTE-12 | Attachments | 08–11 | Persistent local file support |
| NOTE-13 | API contract and clients | 01–12 | Every endpoint documented and executable |
| NOTE-14 | Integration/security/backup | 01–13 | Qualified primary runtime candidate |
| NOTE-15 | Release, platform verification, README | 14 | Final runnable release when all gates met |

Foundation 01–05; usable notes 06–08; collaboration 09; completion 10–13; qualification 14–15. NOTE-01 candidate is on its feature branch; see [implementation report](implementation/NOTE-01.md). No completion tag until the gate passes; decisions concerning team ownership, storage and history must be locked before affected schemas/permission implementation (D08–D17).

## 3. Detailed implementation work and exit criteria

### NOTE-01 | Foundation and Git continuity

**Implement:** Import design baseline, create Rust package (edition 2024, Axum/Tokio), pin supported toolchain, Cargo.lock and compatible crate/image versions; configuration loader with safe defaults and explicit dev mode; tracing/redacted error envelope, router assembly, `/health/live` and provisional `/health/ready` (503 until dependencies present), graceful shutdown; multi-stage Dockerfile non-root, `.dockerignore`, Compose skeleton with PostgreSQL and private network; document native prerequisites for Windows 11, Ubuntu and Intel/ARM macOS; scripts Bash/PowerShell and CI build matrix; choose proxy and license decision record (no assumption of public license). Keep README markers, dependencies and basic health usage; changelog and contributing guidance. Add protection test for user README notes.

**Acceptance:** `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, `cargo build --release --locked`; start binary and GET live 200, ready reflects actual dependency state, invalid configuration fails cleanly, shutdown works; `docker compose config` and actual container smoke where available, no public DB by default; verified baseline commit ancestry, no secrets, README block unchanged. Platform evidence per target; no claim of cross-platform execution from one host. Do not implement auth or notes here.

### NOTE-02 | PostgreSQL data model and migrations

**Implement:** SQLx pool and migrations, database/role initialization with separate identity DB, runtime/migration role separation; resources/subtypes, users/teams/invitations, notes/versions, shares/recipient lineage, audit, tags/preferences, attachment metadata and jobs as designed (feature migrations may be added in owning PR, not dummy tables). Decide final ownership and grant schema before migration; constraints/FKs/indexes, unique issuer+subject, subtype integrity, same-owner parent, immutable owner, positive versions, JSONB shape basic checks, owner uniqueness, source lineage constraints; PostgreSQL advisory lock helper with timeout; transaction and SQLx offline verification. Readiness checks actual schema and connectivity. Document ER diagram, migration and rollback policy.

**Acceptance:** Empty database migrates, second run idempotent, prior migration upgrade fixture; runtime cannot create/drop schema or query identity DB; test invalid FK/type/owner/duplicate and invalid version, concurrent migration lock, pool failure readiness; actual PostgreSQL tests, no SQLite substitute. Schema review confirms no hidden multiple owners, no unconstrained polymorphic IDs. No public resource routes until authz.

### NOTE-03 | Rauthy integration

**Implement:** Pin and configure Rauthy container, persistence, public issuer, trusted proxy, separate DB credentials, SMTP/Mailpit development, admin bootstrap instructions and secret cleanup; OIDC client config, PKCE S256, API audience binding and scopes, interactive device flow or PKCE CLI fallback; validate real access tokens using rauthy-client or vetted OIDC/JWT library with issuer/audience/type/algorithm/time/subject checks, key rotation and bounded caching, readiness and fail-closed behavior, local actor context middleware; document logout/suspension delay and optional introspection if qualified. Add authenticated probe or `/users/me` identity-only scaffold (real provisioning next PR). No login/password/refresh endpoints in Notes.

**Acceptance:** Real Rauthy clean start and discovery, registration/admin-created account, verification, password reset via development SMTP, login and access token acquisition; valid API token accepted, ID token/wrong issuer/wrong audience/expired/malformed/algorithm and missing scope rejected, key rotation tested, issuer reachable inside/outside containers without TLS bypass. Verify configured access lifetime and suspension/logout behavior explicitly. Tests must distinguish synthetic token unit tests from real provider qualification. No Rauthy admin secret in API container.

### NOTE-04 | Application users and teams

**Implement:** transactional first-login provisioning by issuer+subject, mutable profile/preferences/version, local disable enforcement, directory exact-match/co-member scoping, team creation/list/update/delete, membership roles, invitation creation/list/revoke/accept with hashed opaque token, verified target/expiry/one-time use, owner transfer, team version for membership changes, audit. Decide team model per D13 before implementation; team admins never implicitly access private notes. Document role matrix and invitations distinct from identity accounts.

**Acceptance:** two identities with same email but distinct subject cannot inherit ownership; repeat provisioning same ID; concurrent first login unique; invalid/unverified invite rejected, replay rejected, no enumeration, last owner protected, transfer atomic, cross-team directory isolation, membership removal immediate, disabled local user denied. Test every user/team endpoint and README examples. No generic identity administration duplicated.

### NOTE-05 | Central authorization and RLS

**Implement:** single authorization engine for resource actions and capability lattice; owner access, direct and inherited valid grant paths, source lineage/coverage, no cross-source authority combining, actor transaction context and shared/exclusive advisory lock protocol, lifecycle checks, authorized query/list helpers, audit, scoped RLS with runtime NOBYPASSRLS and fixed search paths, explicit privileged helper review; enforce default deny on future handlers. Unit fixtures for direct/inherited/delegated grants, with grant creation API in NOTE-09. Specify hidden-resource 404 vs visible-forbidden 403. Finalize default history/child operation permission semantics before public routes.

**Acceptance:** owner vs strangers vs read/edit/share/delegate distinct, invalid/cyclic grant rejected, source scope and ceilings honored; direct grant on child cannot reveal private ancestor, independent path logic, runtime RLS blocks unfiltered reads and writes; pooled actor context cannot leak across connections/transactions; lock/authorization ordering tests with concurrent mutation; no unsafe raw query escape hatch. Test service-level and DB-level denial; record RLS threat model limits.

### NOTE-06 | Collections and hierarchy

**Implement:** create root/nested collection, list/get/patch, child and note lists, move, lifecycle operations with atomic subtree semantics (trash actions completed NOTE-10), same-owner hierarchy, depth bound, cycle detection, creator/owner separation, parent metadata redaction; move/creation exposure checks wired to authz from day one; no placeholders allowing unrestricted move. Use recursive CTEs and resource version. Collection duplicate may be finalized after note/attachment handling in NOTE-10/12; do not advertise unsupported route as complete before then. Document nested collections vs previous notebook/folder split.

**Acceptance:** valid depth and nesting, invalid parent/type/cross-owner/cycle rejected, stale version 409, concurrent move no cycle, no hidden parent/path leakage, non-owner creation only when permitted, audience expansion denied, owner expansion requires confirmation, invalid delegated scope revoked. Test subtree delete/restore batch preservation as available, no partial mutation. Endpoint tests and OpenAPI/README.

### NOTE-07 | Notes and three content formats

**Implement:** note create/list/get/patch/delete, unorganized or collection placement, typed plain text/Markdown/rich text, schema version, restricted nodes/marks/attrs/link validation, byte/node/depth limits, Unicode and original Markdown retention, content extraction for search, note version 1 and immutable initial snapshot; atomic versioned saves + snapshots from first implementation, no last-write-wins interval. Add move/duplicate metadata hooks, respect owner/creation and ACL. Attachment refs rejected until actual support, not silently accepted. No format converter required; explicit replace with format retains revision.

**Acceptance:** round-trip all three formats including tables/lists/code/checklists and Unicode, reject unknown format/schema/node/unsafe link/oversize/foreign parent, reject unauthorized get/list/edit/delete, preserve whitespace and JSON structure, atomic current snapshot and version, stale save fails; actual DB test. Docs give all three payloads and error cases. Do not implement frontend or arbitrary HTML rendering.

### NOTE-08 | Versioned shared editing and revisions

**Implement:** complete revision list/get/compare/restore, immutable contiguous snapshots for metadata and content changes, author and timestamp, restored_from_version, restore current content only (not ACL or placement), readHistory checks, current authorization and version required, transaction failure handling, consistency between resource version and snapshots, expectedVersion semantics and error codes across notes/collections; race tests. Attachment history references finalized NOTE-12 but reject invalid references now.

**Acceptance:** two clients read v7, exactly one v8 commit, other 409 with current version only if still authorized; failed write leaves no snapshot gap, restore v3 creates v9 and leaves v4–8, history reader permission separated, cannot restore revoked share, no revision overwrite, unauthorized revision ID and compare denied. No locks across editing sessions, no real-time infrastructure. Full service test uses real PostgreSQL.

### NOTE-09 | Grantor-controlled sharing (critical)

**Implement:** create note/collection shares with recipient-specific permissions, immutable grantor and source grant IDs, get/list/patch/delete share, add/remove/replace recipient set, grant-level permissions edits, expectedVersion, audit history, incoming/outgoing resources, recipient leave; enforce explicit share vs delegateSharing and scope/ceiling for each source; cascade revoke/downgrade, independent paths preserved, no automatic reactivation, dynamic descendant inheritance including future children, scoped share history and metadata redaction; moves and lifecycle revalidate exposure and dependent scopes. No separate approval requests, team-wide sharing or expiry unless agreed first. Transaction lock protocol and RLS enforce across all routes.

**Acceptance:** implement every D03 user case: Alice creates Bob grant with edit/no share; Bob rejected sharing; Alice enables share; Bob shares Charlie only within authority; Bob cannot delegate without explicit permission; Alice removes Bob or share flag and dependent Charlie loses access while independent direct grant survives; downgrade edit/delegation; re-add does not reactivate; replace recipients atomically; duplicate recipient and stale version no side effects; inherited access on nested collection and new note, direct share does not reveal ancestors, move cannot leak, shared subtree duplication requires explicit rights. Race revoke vs save/share/list/download opening (download actual in NOTE-12), two concurrent recipient edits, and descendant cascade. Audit records correct grantor and version; no grant impersonation. Run adversarial tests with Alice/Bob/Charlie/David and DB runtime role; no bypass through alternate endpoints. This PR must not be declared done with only schema or placeholder endpoints.

### NOTE-10 | Organization and lifecycle

**Implement:** tags with same-owner constraints and authorized assignment/removal, favorites/pins per user, archive/unarchive, owner trash listing/restore/purge, note and collection duplicate with independent new ownership and no grants, subtree batch deletion and selective restoration, revalidate exposure and stale grants; attachment reference copying/final deletion finalized NOTE-12. Complete all collection and note actions planned in NOTE-06/07. Audit versioned lifecycle, cleanup preferences without access grant; document archive vs trash vs purge. Explicit irreversible purge confirmation, no automated retention.

**Acceptance:** tags cannot leak private note or tag owner metadata, favorites do not grant access, archived notes excluded by default, shared recipient cannot purge, restore only intended deletion batch and valid parent, no reactivated revoked grant, duplicate without authority denied; destination owner/audience verified, no source ACL cloned, revision consistency after lifecycle change, concurrent subtree operations atomic. Test owner and recipient flows and error cases.

### NOTE-11 | Full-text search and pagination

**Implement:** consistent server-derived search text and GIN vector, Markdown extraction and rich-text text nodes, safe parameterized query and language config, collection names search, stable pagination/filtering on all list routes, bounded limit and opaque cursor, tag/favorite/pin/archive filters, authorization before rank/count/snippet, no invisible parent leakage. Add index review and explain plans with fixture. No Elasticsearch or MongoDB.

**Acceptance:** matches each content format and Unicode, updates/restores reflect latest snapshot, archived/trash default exclusion, all searches honor current revocation and direct/ancestor grants, no result/count/snippet for unauthorized notes, cursor replay by different user cannot expose content, malformed query/cursor rejected, deterministic pagination for unchanged data, mutation semantics documented. Performance fixture and EXPLAIN results recorded, not invented.

### NOTE-12 | Attachments and durable storage

**Implement:** local persistent volume backend behind narrow storage interface, upload multipart limits/quota/sha256, opaque key and safe display filename, pending/ready state, durable staged publication and reauthorization, get metadata/download streaming with current/historical access checks, no public storage URL, deletion/reference retention, idempotent cleanup jobs and crash recovery; integrate rich-text/Markdown attachment references as documented, duplication with permission (copy current referenced attachments and rewrite IDs), purge and revision restore constraints. Optional S3 adapter only if approved; otherwise record deferred. Cross-platform path and durable operation tests.

**Acceptance:** upload/download bytes+hash through API, unauthorized ID and revoked user denied, history-only attachment requires readHistory, forged cross-note reference rejected, filename traversal/symlinks/oversize/quota race fail, interruption after staged write/DB failure/restart recovers, no dangling ready files or deletion of referenced history, no publication after revoke or stale version, storage survives container restart. Test Windows/Linux/macOS filesystem where available; document real durability limits. Attachment examples in README and clients.

### NOTE-13 | OpenAPI and complete API clients

**Implement:** audit router inventory against design, generate/pin OpenAPI with operation IDs, auth scheme, all methods/params/body constraints/status/response/error schemas, Swagger UI with production visibility config, README complete per-endpoint parameter and executable example reference, cURL Bash and PowerShell (JSON-file examples), importable Postman collection and Bruno collection with environment templates and assertions. Token acquisition through documented real Rauthy flow, no bundled secrets. End-to-end workflow: two users, team, nested collection, all formats, share/edit/stale conflict/revoke, revision restore, search, attachment, cleanup. Docs generated portions preserve user block.

**Acceptance:** every implemented route represented; no phantom routes or unsupported status claims, schema validation passes, examples executed against clean Compose with real Rauthy tokens, Postman/Bruno CLI or actual clients run and results recorded, cURL scripts test denied and success paths; Windows quoting tested; check user block with custom content; API changes reconciled against design. No final claim if API clients are merely exported but untested.

### NOTE-14 | Integration/security/backup qualification

**Implement:** cross-module adversarial test suite and defects, runtime role/ACL audit, concurrency/property tests, dependency advisory/license review and container scan, TLS/CORS/proxy/secret configuration review, workload fixture, startup/restart/graceful shutdown, quiesced backup+restore on isolated volumes with both DBs/Rauthy keys and attachment files, upgrade rehearsal and rollback guide. Test off-host backup manifest/hash and data restoration, login and grant denials after restore. Record evidence and remediation; no new feature work except fixes.

**Acceptance:** all initial feature flows on real PostgreSQL and Rauthy; no unresolved critical/high authz/security defects, no secret leakage, concurrent operations correct; measured performance results with hardware and dataset; clean install/restart, migration failure fail-closed, restore verified note content/revisions/grants/attachments and account login, failure/recovery tests pass; readiness/health accurate, documented token revocation bound. External runtime unavailable = blocked, not qualified. Primary Ubuntu Compose full evidence mandatory.

### NOTE-15 | Release and documentation

**Implement:** final clean source build and deployment instructions for Windows, Ubuntu, Intel/ARM macOS and physical/cloud VMs; native build/test matrix, AMD64/ARM64 images, platform binaries where verified, Compose production/dev config pinned, Rauthy bootstrap/recovery, complete README with personal block intact, env reference, exact dependencies, full API reference and curl/Postman/Bruno, operations/security/backup/upgrade/troubleshooting, AWS EC2/Azure VM/GCE VM guides, license decision, changelog, Git bundle, source archive with history, milestone patch, checksums, release manifest and evidence report. Run final clean-install test from shipped bundle/source, not developer workspace. Fix discovered defects before completion.

**Acceptance:** target matrix recorded with actual OS/architecture, commands, versions, PASS/FAIL/NOT RUN/BLOCKED; native and Compose requirements independently tested; primary full end-to-end from clean checkout, persistent restart, backup/restore, all endpoint examples and clients; package verifies checksums, `git bundle verify` and clean clone/fsck, commit ancestry from design baseline, README notes unchanged. Do not tag `v1.0.0` if mandatory qualification missing; candidate artifact allowed with explicit gaps. Provider-specific cloud deployment is verified only when real VM run performed; cloud guides alone count as documented compatibility, not actual test. No new PR series simply to add managed orchestration.

## 4. Release tracking and handoff

For each PR, use this record in its report:

```text
PR: NOTE-XX
State: NOT STARTED | IN PROGRESS | BLOCKED | ACCEPTED
Baseline commit:
Result commit:
Implemented routes / migrations:
Commands and test results:
Environment / OS / architecture:
Security and compatibility review:
Not-run tests and reason:
Remaining acceptance blockers:
README user notes preservation: PASS/FAIL
Artifacts and SHA-256:
Next numbered PR:
```

Current state: NOTE-01 through NOTE-15 source candidates prepared; mandatory runtime qualification remains BLOCKED. The original 15-PR roadmap is preserved. NOTE-15 is the final planned PR, not an accepted release. See [RELEASE_QUALIFICATION.md](RELEASE_QUALIFICATION.md) for remaining evidence, and individual implementation reports for changes and checks. Continue addressing measured defects and qualification within NOTE-15, not additional feature scope.
