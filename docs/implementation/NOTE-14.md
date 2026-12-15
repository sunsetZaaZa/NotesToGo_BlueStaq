# NOTE-14 implementation report

**Status: implementation candidate; NOT QUALIFIED.** Extends NOTE-13 `bef36a5` (149 commits). No new application features, no new dependencies, no new endpoints, no new migrations. Do not use publicly or for production data. The initial development stack has not been compiled or run in this environment.

## Work delivered

- Correct obsolete native smoke assertion: `/api/v1/notes` is protected (401 without a token), whereas an unregistered route is 404. Qualification scripts reject disabled Python assertions, and the API example transport avoids HTTP proxies for loopback addresses. Static route inventory handles multiline router registrations.
- Require configured usable local storage before readiness 200. Reject symlinked storage root or lock entries in the readiness probe; add real-DB/synthetic-provider readiness regression. Document `STORAGE_NOT_READY` in GET/HEAD readiness and regenerate client reference. This is a shallow readiness probe, not a capacity or integrity scan.
- Add `scripts/backup-restore.py`: cold backup of all six local Compose volumes (including both PostgreSQL databases, Rauthy data/config and attachments) and seven original secrets. Record exact tree, Compose checksum, image IDs and file hashes; reject running containers, unsafe archive entries, missing files, existing target projects, mismatched source/images and nonempty restore volumes. Restore creates isolated stopped containers; no automatic deletion or restart. This is an implementation candidate, not a completed real backup or restore.
- Add `scripts/test-backup-restore.py`: host-side manifest/corruption/traversal/link/special-file/missing-secret and restore-isolation tests; add CI across Windows, Ubuntu, macOS.
- Add `scripts/backup-fixture.py`: real authenticated two-user fixture for data, prior revision, fresh identity, active grant, revoked grant denial, edit denial and attachment hash verification before/after recovery. Prepare off-host backup/restore and rollback guide. The fixture was not run against live services.
- Add `tests/postgres/security-audit.sql` to the existing database check suite: 38 explicit runtime-callable routine signatures, definer owner/search-path/public execute, role memberships, RLS and raw table access. This is a prepared catalog audit, not executed against PostgreSQL.
- Add `scripts/qualify-security.sh`: collect exact locked Cargo dependency/license metadata, RustSec audit, Trivy vulnerability and CycloneDX SBOMs for four installed image IDs. It fails if lock is missing or scan fails. Manual license/advisory review remains required. No scanner was run.
- Document qualification gates, existing threat model, remaining revocation and deployment limits, exact recovery procedure and rollback restrictions. Preserve user-owned README block and existing implementation history.

## Actual checks in this environment

| Check | Result |
|---|---|
| Backup verifier host unit tests | 9 passed |
| API contract/loopback HTTP stub transport | 8 passed |
| README guard | 2 passed |
| README byte comparison with NOTE-13 | Pass |
| OpenAPI generated artifact reproducibility | 127 operations, pass |
| OpenAPI compatibility | 125 unrelated operations and all component schemas unchanged; only readiness GET/HEAD updated |
| Previous migrations | All 28 byte-for-byte unchanged |
| Python grammar (3.10), Bash syntax, YAML, TOML and JSON | Pass |
| Git ancestry, filesystem integrity and whitespace | Pass |
| Rust/cargo and Cargo.lock | Blocked: no tools, no lockfile; registry DNS unavailable |
| Rust formatting, lint, compile, unit/integration tests | Not run; formatting baseline is not qualified |
| PostgreSQL, Rauthy and Docker | Not run: no executables/daemon available |
| Real two-user workflows, recovery/rotation, role audit, races | Not run |
| Workload performance | Not measured |
| Cargo audit, Trivy, license clearance | Not run |
| Actual cold backup, off-host transfer, restart and restore | Not run |
| Native cross-platform and real Postman/Bruno/Swagger UI | Not run |

Static/host checks cannot demonstrate security of live authorization or recovery. The cURL transport tests used a local test stub, not Notes/Rauthy/PostgreSQL. No genuine runtime release gate, security clearance, completed tag or production release is asserted.

## Decisions and limitations

Cold physical backup selected for the dedicated default development Compose deployment. No live backup, portable logical dump, external DB backup, automatic scheduler, or cross-major/cross-architecture restore. Exact source tree and image IDs are required. Trusted local daemon, exclusive maintenance window and a fresh isolated target are required; the helper cannot prevent another administrator from racing it. Archives and fixtures are sensitive plaintext; use encrypted private storage and independently authenticated manifests, with restricted Windows ACLs. Numeric ownership and tar metadata are preserved inside Linux containers; actual Docker restoration and image volume initialization behavior require qualification. A partial target is never automatically started or overwritten. Real login, account recovery, authorization and attachment integrity must be verified after restore. No dependency versions changed, and the original 15-PR roadmap is retained.

## Next action

NOTE-15 is the last planned numbered PR, for production single-server HTTPS Compose and release/platform qualification. First close the existing build, dependency, PostgreSQL, Rauthy, integration, security and backup gates on a connected Docker-capable machine. No additional application features or broad redesign are needed for this qualification step. Only documented evidence can establish the initial service is runnable and release-qualified.
