# NOTE-10 implementation report

State: **BLOCKED (implementation candidate, runtime qualification pending)**. Baseline: `004934d` (published NOTE-09). Branch: `feature/NOTE-10-organization`. The report is part of the result commit; the exact result hash is recorded by the distributed Git bundle.

## Scope delivered

- `0022_organization.sql`: private owner-scoped tags, visible same-owner assignment/removal, version and snapshot for changed note associations, personal favorite/pin toggles and permission-filtered listings.
- `0023_duplicate_archive.sql`: versioned note archive/unarchive, independent note or whole active collection-tree duplication with read+duplicate on every included resource. No original ACL, old revisions, tags or preferences copied. Explicit confirmation for owner copying to a shared destination; non-owner copying into shared destinations denied. Current archive flags copied, deleted branches excluded, internal links retained as content. Limit 10,000 copied resources and existing depth bounds.
- `0024_trash_purge.sql`: owner-only paginated trash projection, irreversible versioned/confirmed purge under the ACL lock, including old deletion batches of a purged subtree. Remove revoked lineage dependencies, audit them and bump surviving share versions; preserve independent grants. Clear preferences/tags/revisions and detail/catalog records. Reject attachment-bearing copy/purge pending NOTE-12 durable storage. No automated purge.
- `src/accounts/organization.rs` and router: 23 primary API operations and five automatic HEAD operations. Existing collection/note restore and collection archive endpoints reused. No dependency additions. OpenAPI/README and full organization examples added.
- Security regression tests for anonymous route access, tag privacy and uniqueness, personal preferences, duplicate rights, shared destination rejection, archive snapshots, revocation, owner-only purge, stale and unconfirmed purge, actual revision deletion, older deletion batches and concurrent purge/restore. Tests use synthetic OIDC and real disposable PostgreSQL when run; not a substitute for actual Rauthy qualification. Database role checks and CI updated.

## Design decisions and limitations

Tags are owned by individual users; an editor may assign a same-owner tag only if already exposed on a readable note, avoiding tag-directory disclosure. Tag label updates are serialized and use last-write behavior, as permitted in design. Tag association changes and deletion increment affected notes and create snapshots; content restore does not restore tags. Favorites/pins are per-user, not resource revisions; dormant preferences are hidden rather than removed on access loss, may reappear if independently authorized later, and are deleted on purge. Integrated list/search tag/favorite/pin filters remain NOTE-11. Duplication grants explicit authority to create a separate new owned copy, not to reshare the original; the owner of that copy can subsequently share it. A client must not grant duplicate if that is unwanted. Root version protects duplication; descendants are read consistently at transaction time, not bound to previously read descendant versions. Purge confirmation covers all deleted descendants, including older batches; restore continues to restore only its own batch. Audit records and backups can retain information after purge. Attachment-bearing copy/purge returns 422 rather than risking data loss or dangling references. Attachment copy, reference rewriting and durable file cleanup remain NOTE-12.

## Evidence

Executed: Git diff whitespace check, Git fsck, README marker guard and its two unit tests, Python AST and Bash syntax checks, TOML/YAML/JSON parsing, all OpenAPI component JSON Schema checks, unique operation IDs, path parameter consistency, new router method inventory, previous OpenAPI path/schema preservation, migration sequence 1–24 and byte-for-byte comparison of migrations 1–21. These are static or repository checks, not PostgreSQL execution. Artifact checks (bundle clone, patch and mailbox replay, ZIP integrity and checksums) are performed during packaging outside the report commit.

Not run: Cargo formatting, compilation, Clippy, Rust tests, SQL migrations/functions, database role checks, actual Rauthy login, Docker Compose, cross-platform runtime. `cargo`, `rustc`, `psql` and `docker` are absent from this environment; Cargo.lock remains absent. No complete milestone tag or release created. Earlier qualification blockers remain in force. The new tests and CI gates must be executed and failures corrected before production or acceptance.

## Next

NOTE-11 full-text search and pagination. Reuse existing `notes.search_vector`, ACL and organization metadata; preserve the 15-PR roadmap and do not introduce a separate search service.
