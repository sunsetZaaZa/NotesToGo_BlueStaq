# Resource authorization (NOTE-06 candidate)

## Boundary and transaction protocol

Rauthy validates identity; the application provisions the local user by `(issuer, subject)` and checks `enabled`. Team membership never implies note access. The existing `accounts::Session` binds its resolved user after the exclusive `begin_acl` lock. `authorization::begin_existing_actor` is available for already-provisioned actors, including shared-lock reads. Future resource endpoints must provision a first-time actor through the account session before using the existing-user helper. Never accept an actor ID from HTTP. All ACL-sensitive reads and mutations use the same advisory lock (`0x4e4f5445535f4150`) in READ COMMITTED transactions; no lock upgrade, no network I/O under the lock. `set_config('notes.actor_id', ..., true)` is transaction-local; begin clears the context before binding. Always commit/rollback before releasing the connection. Unauthorized/missing resource => 404; visible but insufficient capability => 403; dependency failure => 503; check permissions before returning versions or metadata.

## Capabilities

| Flag | Bit | Semantics |
|---|---:|---|
| Read | 1 | Active resource content |
| Edit | 2 | Current content/metadata, not sharing |
| ReadHistory | 4 | Historical snapshots; restore also requires edit |
| Share | 8 | May give access within one named source's ceiling |
| DelegateSharing | 16 | May give another user share/delegate authority; requires share |
| Duplicate | 32 | Explicit duplication permission; entire subtree must qualify |
| Export | 64 | Explicit server export permission |
| CreateChildren | 128 | Collection child creation |
| DeleteChildren | 256 | Collection child deletion, not purge or deleting the collection itself |
| MoveChildren | 512 | Collection child reorganization, not authority to expose new users |

Owner mask 127 for notes, 1023 for collections. Every grant requires read; recipient default read only. Collection child-operation flags are removed when evaluating a note. Ordinary access may combine independently valid paths; delegation MUST NOT use the combined mask. A prospective grant needs one valid source ID for a non-owner and cannot exceed its capabilities. A source with share but no delegate cannot confer share or delegate. No self-share, sharing to owner, repeated principal, or extension beyond 16 grant edges. A valid ancestry path has at most 32 collections (plus a note leaf); cycles, missing ancestors and deleted ancestors fail closed even for owner. Archived resources remain readable; NOTE-06 collection/child lists suppress archived ancestors by default. Disabled actors, resource owners and grantors fail closed. A directly shared note does not expose the parent; `acl_visible_parent` returns null unless both resources are visible. Raw parent column is not granted. Root/virtual-root display belongs to the consuming API.

## Central SQL evaluator and RLS

Migrations 0010/0011 introduce the private path/actor/lineage functions and the three runtime-callable functions `acl_mask(uuid)`, `acl_can_delegate(uuid,uuid,uuid,integer)` and `acl_visible_parent(uuid)`. Rust guards in `src/authorization.rs` use exactly those functions, plus a bounded visible-resource projection. No new REST routes in NOTE-05. Only owner, active direct/inherited grants and fully valid source chains can expose a resource. Invalid or over-ceiling edges return zero rather than optimistically trimming rights. Unrelated valid edges survive. Source mutation and move APIs must materialize permanent revocation or narrowed descendant rights in the same locked transaction before granting any data mutation capability (NOTE-06/09). The live evaluator alone cannot ensure that a temporarily invalid edge never becomes valid again after an administrator manually restores a source or scope. No runtime grant mutation yet.

`notes_runtime` has RLS-filtered SELECT on resources (specific columns), collections, notes and history. History policy requires read plus history. Unfiltered queries/aggregates on content are filtered; no context means no rows. Raw content DML remains denied, even to the owner. NOTE-06 provides narrow SECURITY DEFINER collection mutations with reviewed capability, lock and hierarchy checks. ACL source tables (`resources`, `shares`, `share_recipients`) enable RLS but intentionally do not FORCE RLS because fixed SECURITY DEFINER helpers owned by notes_migrator must read their own ACL sources without recursion. Runtime cannot execute private helpers or read raw grants. Collections, notes and note_revisions FORCE RLS with an explicit trusted migration-owner policy. Attachment/organization tables enable RLS and remain inaccessible. Account/team tables continue the NOTE-04 REST authorization model; no claim of universal RLS.

Review references: PostgreSQL 17 [row security](https://www.postgresql.org/docs/17/ddl-rowsecurity.html) and [CREATE POLICY](https://www.postgresql.org/docs/17/sql-createpolicy.html). The runtime role is not the schema/table owner, is NOBYPASSRLS, has no temporary table privilege and cannot assume the migration role. Every helper uses fixed search_path (pg_catalog, public, pg_temp) and qualified application relations. Private helper execution is revoked; public-to-runtime helpers never accept arbitrary actor identity. The migration owner is trusted and can change schema, functions and policies. The actor GUC is not a cryptographic database identity: arbitrary SQL execution or a compromised runtime credential can set it. RLS defends against accidental unfiltered application queries, not SQL injection, compromised backend or DBA. Do not expose a generic SQL endpoint or reuse this credential for untrusted clients. NOTE-09 exposes only guarded share mutation/projection functions, not raw share-table access. Storage and owner-only trash listing remain deferred.

## Tests and qualification

`docker compose run --rm --no-deps --entrypoint bash db-bootstrap /tests/check.sh` after starting a **disposable** development deployment runs schema, roles, ACL and RLS fixture checks. Fixtures switch roles on an isolated administrator connection and roll back; independent connection checks use real runtime credentials. The Rust `tests/authorization.rs` opt-in test uses an actual one-connection pool and disposable database with `NOTES_TEST_FRESH_DATABASE=1`, `NOTES_DATABASE_URL` and `NOTES_MIGRATION_DATABASE_URL` supplied by CI. It creates committed fixtures in that disposable database; never run against production. `cargo test --locked --test authorization -- --ignored` exercises commit/rollback actor isolation and guard/RLS agreement. Existing database tests cover advisory-lock contention. CI additionally verifies actual compilation, migrations, OIDC and startup; none of those runtime checks ran in the current environment.

NOTE-06 introduced collection writes, NOTE-07 versioned note writes, NOTE-08 revision reads/restores, and NOTE-09 public share mutations and audit. Each share config has one optimistic version covering all recipient grants; downstream mutations bump affected config versions. See [SHARING.md](SHARING.md). Attachment and organization/trash access remain future PRs. Runtime qualification remains pending.

## Collection mutation boundary (NOTE-06)

Runtime executes only named collection create, update, move, archive, delete and restore functions, with actor resolved from transaction context. Private subtree, exposure, grant revocation and note snapshot helpers remain inaccessible. Direct collection mutations cannot set owner or author. Move confirmation, durable invalidation and dormant grant handling are described in [COLLECTIONS.md](COLLECTIONS.md). PostgreSQL RLS still filters reads. Live PostgreSQL execution remains required for qualification.
