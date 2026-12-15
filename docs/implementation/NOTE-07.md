# NOTE-07 implementation report: notes and three content formats

**Status: implementation candidate, NOT runtime-qualified.** Baseline NOTE-06 `d86f002` (74 commits). The original 15-PR plan remains unchanged; NOTE-07 is the first basic note-taking source milestone. It does not yet include public sharing administration or revision-history retrieval, and cannot be described as verified runnable until compilation and the deployment checks succeed.

## Delivered

- Migrations 0015 and 0016: narrow guarded note create/update/move/delete/restore functions; permission checks under the existing ACL lock; title/JSONB envelope checks; no unrestricted runtime content DML. All 14 prior migrations unchanged.
- REST create, list, detail, PATCH, move, DELETE and restore, plus automatic HEAD on GET. All use the same Rauthy-authenticated Session, transaction-local actor, RLS and audit pattern as collections. List metadata omits bodies and redacts invisible parent IDs. Root, nested and virtual-root listing; cursor and archived filter.
- Three formats: original Unicode/plain text and Markdown strings, and restricted versioned ProseMirror-compatible rich JSON. Reject unknown format/schema/node/attribute, unsafe URLs, attachment nodes and duplicate object keys; validate nested lists/tasks, tables/spans, marks and limits. Use pulldown-cmark 0.13.4 to parse CommonMark with selected GFM extensions and derive searchable text; no HTML renderer or outbound fetch.
- Version 1 plus immutable snapshot at create. Title/body/move/delete/restore mutation and snapshot are atomic; stale saves reject with 409. Keep previous content on explicit format replacement. Current revision endpoints and conflict metadata are NOTE-08. Move and delete/restore reuse the established sharing scope, durable invalid-grant revocation and exposure policies.
- Updated README and OpenAPI, detailed NOTES.md including Bash cURL and PowerShell/Postman/Bruno usage, updated database docs and changelog. User notes preserved byte-for-byte.
- Prepared Rust validator unit tests, synthetic OIDC integration tests against disposable PostgreSQL for round-trip, permissions, foreign collection, inherited sharing, stale/concurrent writes and contiguous snapshots; updated CI and database-role shell checks. No live user/share data modified. Fixture grant creation is intentionally privileged test-only until NOTE-09.

## Implementation decisions and limitations

- Fixed initial limits: 2 MiB compact JSON content, 3 MiB HTTP request body and secondary JSONB representation guard, rich depth 32 and 20,000 nodes. Search extraction uses a 128 KiB UTF-8 prefix to protect the tsvector index; complete note source persists. Revisit full-content indexing in NOTE-11. Large/unsafe content rejection must be tested live.
- Restrict rich text to documented vocabulary; managed attachment/image nodes disabled until NOTE-12, Markdown source can contain validated external URLs; raw HTML stays inert untrusted source. No automatic format conversion, HTML rendering or external fetches. No public duplication endpoint until NOTE-10; note archive and trash listing/purge also NOTE-10.
- Note creation within a shared collection follows existing parent ownership; creator recorded independently. Non-owner exposure-expanding moves fail; non-owner moves which lose read permission also roll back when response cannot be obtained. Owner deletion is soft and existing valid grants remain dormant; restore requires confirmation for resumed exposure. Existing authorization model remains unchanged.
- HTTP validation runs in Rust; DB helper enforces storage envelope, authorization and atomic revisions, not complete rich-text semantic checks. Runtime DB credentials remain a trusted server boundary, not end-user credentials. Fixed limits and URL policy are implementation decisions, not user-specified exact values.
- Direct versioned update returns the established generic 409 error; current version metadata and revision browsing/restoration are next PR. Real-time editing and additional infrastructure remain excluded.

## Evidence and qualification gates

Executed successfully: README byte comparison and two guard tests; Python and Bash syntax; TOML/YAML/JSON parsing; JSON Schema 2020-12 component check and reference/operation-ID validation; representative request and incomplete PATCH schema checks; migration numbering, LF and immutable baseline migration byte comparison; Git whitespace and repository integrity. Packaging verification is recorded with the delivered artifact checksums.

Not executed: cargo fmt, clippy, test, build, real PostgreSQL migrations, SQL/RLS and REST integration tests, Rauthy deployment/account flow, Docker Compose and native platform qualification. `cargo`, `rustc`, `psql`, `docker` not installed; crate registry DNS resolution returned no address. Genuine Cargo.lock still absent. No fabricated test results, completion tag or release. Before deployment, generate/review lockfile, run existing build and qualification matrix, run migration tests on a dedicated empty database and the note integration test. Production mode remains disabled. See README and docs/IDENTITY.md.

Next: NOTE-08, complete revision list/get/compare/restore with history permissions, conflict metadata and transactional restore. NOTE-09 follows for public grantor-controlled sharing.
