# NOTE-12 — Attachments and durable storage

Status: implementation candidate, not runtime qualified. Baseline `811e4b0` (NOTE-11, 125 commits). Existing Git ancestry and previous migration bytes preserved. No release tag or merge into main.

## Scope implemented in source

- Five primary attachment REST operations and three implicit HEAD operations, existing authenticated Session boundary; stream one multipart file, compute SHA-256 and enforce 25 MiB file / 26 MiB body bounds, 120-second upload deadline, four concurrent staging slots, 1 GiB owner logical quota.
- Local immutable UUID-keyed objects on a dedicated private filesystem; atomic no-clobber hard-link publication and file/directory sync on Unix; cross-platform exclusive root lock. Storage location set by NOTES_STORAGE_ROOT, persistent Compose named volume; no direct web serving or client MIME trust. Downloads verify length and digest before streaming.
- Transactional preflight, quota reservation and staged state; final publication rechecks current actor, permission and expected note version; no automatic completion after abandonment. Staged rows older than 15 minutes are eligible for deletion. Periodic worker reconciles durable unreferenced object cleanup, bounded batch/retry intervals. Download authorization is reevaluated on every request; in-flight bytes are not retractable.
- Canonical managed Markdown tokens and typed rich-text image/attachment nodes. Revision insertion derives note-scoped references; rejects foreign, pending or deleted attachments. Historical-only removed files require current read and readHistory; content restoration reactivates only the selected revision's valid references.
- Authorized duplication creates fresh logical attachment IDs, rewriting only current references; immutable physical bytes are shared until the last logical reference is removed. Quota charges each logical copy. Purge removes logical references and schedules cleanup, preserving independent copies. No raw attachment table privileges granted to runtime.
- Migrations 0026 attachment storage, 0027 attachment references, 0028 attachment lifecycle. All 25 earlier migrations unchanged. Three direct dependencies: sha2 0.10.9, tokio-util 0.7.18, fs2 0.4.3; enabled Axum multipart and Tokio file/I/O features.
- README, ATTACHMENTS.md, related API docs and OpenAPI updated. Granular commits preserved.

## Checks actually executed

- README guard against NOTE-11 and two guard unit tests: PASS.
- Git diff whitespace, sequential migration file inventory (1–28), previous migration byte comparison: PASS.
- Python and Bash syntax, TOML/YAML/JSON parsing: PASS.
- OpenAPI JSON Schema component validation and unique operation IDs: PASS. Only five existing related routes extended for attachment errors; unrelated routes and preexisting component schemas preserved.
- Static Compose private attachment volume and PostgreSQL network isolation: PASS.
- Cargo/rustc, postgres/psql, docker unavailable; crate index DNS lookup returned no address. No Cargo.lock generated, no compilation, formatting, Clippy, Rust tests, real database migration execution, Rauthy, container or platform runtime qualification performed.

## Tests prepared, not executed

- Storage unit tests: immutable byte roundtrip, hash rejection, exclusive root lock, staging orphan removal, idempotent removal, oversize rejection, Unix symlink protection.
- Synthetic identity + PostgreSQL + filesystem tests: multipart upload/download, traversal rejection, unauthorized/stale operations, same-note reference enforcement, current-reference deletion rejection, history-only read permissions, restoration, duplicate ID rewriting, revocation, purge and last-reference file cleanup; simulated interrupted committed staged upload, revoked publication, process-handle restart and stale reservation cleanup.
- Database role regression checks and CI integration. No real process-kill, power-loss, quota race, load or OS matrix tests run. Those are release qualification gates, not passed tests.

## Decisions and known limitations

- Local filesystem only; no S3 adapter or object_store abstraction beyond the narrow LocalStorage API; no public or presigned URL, ranges, inline serving, malware scanning or provider-specific adapters. Single API process per database/storage root. Linux/macOS hard-link and fsync semantics and Windows NTFS ACL/lock/link behavior must be verified; Windows directory fsync not implemented.
- Immutable physical sharing is a reference-counted alternative to physically copying identical bytes. Logical copies are independently owned and quota charged; unreferenced uploads and historical revisions are not copied. Physical loss/corruption can affect all copies, so consistent backups are essential.
- Fixed size/quota/time/parallelism limits; temporary upload bytes exist before DB reservation. Startup cleans .part files; abandoned staged rows remain reserved until cleanup interval elapses. Cleanup retries indefinitely with capped delay; completed jobs retained. Storage readiness is directory/lock presence, not full integrity or free-space monitoring. Windows may retain transient .part files until restart if cancellation prevents unlink. No automatic repair of missing ready blobs.
- Markdown reserves literal canonical `attachment:UUID` tokens anywhere in source, including code/text; existing pre-NOTE-12 literal tokens must be removed before a new revision. No migration synthesizes historical references. Images are typed references to authenticated binary downloads, not trusted inline content.
- Runtime acceptance remains open: build, migration execution, live quota/concurrency and interruption tests, Rauthy account workflows, persistence and backups, production HTTPS and cross-platform qualification. Complete NOTE-13 API clients next, while preserving these gates.
