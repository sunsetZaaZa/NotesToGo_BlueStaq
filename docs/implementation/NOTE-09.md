# NOTE-09 — Controlled sharing implementation report

**Status: implementation candidate, not runtime-qualified.** Baseline `7e18774` (NOTE-08), 95 genuine commits. This PR continues the existing authorization engine, session transaction lock, schema, notes, collections and revisions, without introducing a second identity or resource authority. It implements the shared note-taking milestone in source.

## Delivered

- Migrations 0020 and 0021: private, actor-bound share/detail/list/history projections; guarded create, replace, add, edit, remove, revoke and recipient leave; immutable grant lineage; atomic version changes and audit; durable monotonic cascading reductions and revocations, including dormant grants. Owner can inspect/revoke downstream shares, never edit as their grantor. Ordinary recipients only see their own incoming grant.
- `src/accounts/shares.rs`: typed recipient and permission input, duplicate-recipient rejection, explicit read default and delegation requirement, 15 authenticated REST operations (including note/collection creation/listing, config/recipient management, history and incoming/outgoing lists); HEAD on GET routes. Central database evaluator remains the authority, with RLS content filtering; no raw grant-table runtime SELECT/DML.
- Existing collections/notes use dynamic inheritance and exposure checks. Existing revision permission and restoration rules unchanged. No new dependency.
- Tests: synthetic OIDC + real PostgreSQL opt-in fixtures for read/edit/no-share, explicit reshare, single-source capability ceilings, no implicit delegation, independent paths, downstream downgrades, no automatic reactivation, replacement, add/remove/leave, history/projection privacy, inherited descendants, concurrent share changes, revoke vs save/share/list, and revocation during trash; authenticated route inventory and role restrictions. CI commands prepared. These tests were NOT executed here.
- README, SHARING.md, DATABASE.md, AUTHORIZATION.md, OpenAPI and changelog updated. Prior 19 migrations and existing OpenAPI operations/schemas preserved byte-for-byte or semantically unchanged, respectively. Personal Project Notes block preserved byte-for-byte.

## Design decisions and limits

- Follow D03/D09: explicit per-recipient source, full flag replacement (omitted flags default false except read true), no read=false active grant; replacement list required for PATCH and empty list removes everyone. 100 stored active recipients per share, depth 16, UUID cursor pagination. Existing recipient source cannot change; remove/re-add yields a new grant ID. A configuration can remain open with no recipients. Revocation can occur during trash or after loss of share authority; rights additions/edits require active authority. Owner or authorized grantor sees non-revoked stored entries (may be dormant); owner can see revoked config/history; incoming list only effective valid grants. No team-wide/public links, approval or expiry. Audit sorted by UUID with timestamps. Share version covers all its recipients, including cascade changes.
- Existing global advisory lock serializes authorization-relevant requests; operation authorized before revocation may complete, but subsequent requests re-evaluate. No API can prevent external copying by a person with read access.
- Duplicating authorized subtrees and attachment download/revocation cannot be fully qualified until NOTE-10 and NOTE-12 respectively. No export/duplicate operations are introduced here, even though the permission flags are carried. No real-time editing.

## Checks actually run

- Git ancestry and integrity, `git diff --check`, README byte preservation, two README marker unit tests, Python AST and Bash syntax, TOML/YAML/JSON parsing, 21 consecutive migrations and exact preservation of 0001–0019, OpenAPI component schema and reference checks, unique operation IDs, 15 new primary operations matching new Rust route paths, example payload schema validation, unchanged prior OpenAPI paths and schemas: PASS.
- Rust/Cargo, PostgreSQL (`psql`/`postgres`), Docker executables absent. No Cargo.lock generation, Rust compilation/format/Clippy/unit or integration tests, SQL execution/RLS behavior, real Rauthy sign-in or recovery, Docker startup or native/cross-platform/cloud deployment tests performed. Source presence and static schema checks are not evidence of runtime correctness. No qualified tag; main remains design baseline.
- Packaging: bundle, incremental diff and commit mailbox are supplied; verification is performed after this report commit. Check the external report for artifact replay results.

## Next work

NOTE-10: tags, favorites, pins, note archive/unarchive, duplication, trash listing/purge. Preserve source-bound sharing and immutable revisions. NOTE-11 search, NOTE-12 attachments, NOTE-13 API client packages, NOTE-14 security/backup/restore qualification, NOTE-15 release qualification. Existing runtime gates remain mandatory.
