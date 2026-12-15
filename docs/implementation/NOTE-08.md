# NOTE-08 implementation report

Status: implementation candidate, not runtime-qualified. Baseline `fb9d58d` (NOTE-07, 85 commits). Branch `feature/NOTE-08-revisions`. Original 15-PR roadmap remains. No completion tag or merge to main.

## Implementation

- Four revision REST operations, plus three HEAD operations, use the existing Rauthy-authenticated account session, transaction-local actor, ACL lock and RLS. Separate readHistory is enforced; restore also requires edit. Unauthorized or revoked users cannot retrieve history or version conflicts.
- Ascending version cursor and metadata-only lists; detail returns immutable snapshot; comparison returns authorized structured before/after snapshots and changed fields, no merge algorithm.
- Historical restore revalidates content, regenerates search text, writes the next version and restored_from_version and audit in one transaction, leaving hierarchy, ownership, lifecycle and shares unchanged.
- Migration 0017 refuses inconsistent existing history and installs deferred snapshot consistency and predecessor checks. 0018 adds guarded restore. 0019 replaces version guard functions to include expected and current versions in authorized 409 errors. All 16 previously distributed migrations are untouched. Runtime raw revision writes remain denied.
- Added tests for actual NOTE-07 migration prefix, missing history failure, role boundaries, distinct-user concurrent writes, history access independent of editing, pagination, comparison, restore, stale/revoked requests and rollback. CI runs the opt-in PostgreSQL suites. Tests have not been executed here.
- Corrected request DTO visibility in earlier note/collection modules to match the existing parent route assembly; no new dependency, schema rewrite or unrelated feature.

## Decisions / limits

- Ascending integer cursor, default 50 and maximum 100. Same-version comparison allowed; selecting the current revision as a historical restore source returns 400. Comparison is a structured before/after response, not a text diff or automatic merge.
- A current authorized history reader can see all versions; historical ACL and location are not exposed. Restores with managed attachment references in either source or current version are denied (422) pending NOTE-12. Privileged maintenance remains trusted. No automatic retention/purge or fabricated repair of inconsistent history.
- Existing short exclusive transaction lock retained; no editing-session locks or realtime collaboration. Public sharing mutations remain NOTE-09. Actual concurrency performance, PostgreSQL deferred triggers and upgrade behavior require runtime testing.
- README personal notes preserved byte-for-byte. API contracts and examples are in README and docs/REVISIONS.md; OpenAPI updated. No additional crates.

## Available validation

PASS: Git ancestry and integrity, whitespace check, README byte preservation and two guard tests, Python and Bash syntax, TOML/YAML/JSON parse, OpenAPI component schemas and route inventory, migration numbering and byte preservation of prior 16 migrations. Distribution checks are performed separately after this report is committed.

NOT RUN: Cargo fmt/clippy/build/test, PostgreSQL migration or SQL/RLS tests, real Rauthy, Docker Compose, Windows/Ubuntu/macOS runtime qualification. Cargo, rustc, psql and Docker executables are unavailable; registry DNS resolution did not return an address. Cargo.lock remains missing. No source-level check can replace compiling or executing these tests. Resolve the lockfile and run scripts/check.sh, the disposable database upgrade/integration CI and Compose smoke on a suitable machine. Do not expose this candidate publicly.

## Next milestone

NOTE-09: grantor-controlled note/collection sharing, recipient edits, delegation, durable cascades and revocation. 8 of 15 implementation candidates (including NOTE-08) are prepared; 7 remain. All runtime qualification gates remain tracked.
