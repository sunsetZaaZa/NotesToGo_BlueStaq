# Revision API (NOTE-08 implementation candidate)

All paths are prefixed `/api/v1`; every operation requires a Rauthy access token and an enabled local user. Revision access is separate from normal read or edit access. The ACL and RLS checks use the current note, not historical permissions. No real-time collaboration, WebSocket, CRDT, server-side merge, or editing-session lock is introduced.

| Method/path | Inputs | Permission | Success |
|---|---|---|---|
| GET /notes/{id}/revisions | `after` positive version, optional; `limit` 1–100, default 50 | read + readHistory | 200 metadata page |
| GET /notes/{id}/revisions/{version} | positive version | read + readHistory | 200 snapshot |
| GET /notes/{id}/revisions/compare | required `fromVersion`, `toVersion`, positive integers | read + readHistory | 200 comparison |
| POST /notes/{id}/revisions/{version}/restore | positive historical version; body `{"expectedVersion":4}` | read + edit + readHistory | 200 current note |

HEAD is available for the three GET routes. All resource IDs are UUIDs. The page is ascending by version with exclusive `after`; `nextAfter` is an integer or null, and `currentVersion` is the note version observed in the same transaction. Page items contain `noteId`, `version`, `title`, `contentFormat`, `contentSchemaVersion`, `authorId`, `createdAt` (UTC timestamp), `restoredFromVersion` (integer or null). Detail adds `content`. Compare returns `{from,to,changedFields}`: two complete snapshots, with changed field names selected from `title`, `contentFormat`, `contentSchemaVersion`, `content`, in that order. Comparing identical versions is valid. JSONB object key order is insignificant; this is a structured before/after comparison, not a text diff. Page responses exclude document bodies to keep the payload bounded. Compare can include two full 2 MiB content documents.

Restoring an older version validates the original document using the current content validator and recalculates search text. It creates a new contiguous snapshot with the restoring actor and a reference to the selected source version. The note's owner, collection placement, lifecycle state, and access grants are unchanged. All prior revisions remain. The current version cannot be selected as a historical source. Restoring content with managed attachment references in either the source or current revision is rejected until NOTE-12 implements the corresponding storage semantics. Historical snapshots do not reveal former parent IDs or access grants. A currently authorized history reader can see all versions; there is no per-version visibility window. Revoking current access or history permission also revokes access to past revisions through the API, but cannot erase copies previously downloaded.

## Example requests (Bash)

Acquire a token using `scripts/oidc-login.py` as described in [IDENTITY.md](IDENTITY.md). Set `NOTE_ID` to a note with at least two revisions and `BASE_URL=http://127.0.0.1:8080`.

```bash
curl -fsS "$BASE_URL/api/v1/notes/$NOTE_ID/revisions?limit=10" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS "$BASE_URL/api/v1/notes/$NOTE_ID/revisions/1" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS "$BASE_URL/api/v1/notes/$NOTE_ID/revisions/compare?fromVersion=1&toVersion=2" -H "Authorization: Bearer $ACCESS_TOKEN"
# Use the actual current version instead of 2 if it has changed.
curl -fsS -X POST "$BASE_URL/api/v1/notes/$NOTE_ID/revisions/1/restore" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d '{"expectedVersion":2}'
```

PowerShell: use `curl.exe`, `$env:ACCESS_TOKEN`/`$env:NOTE_ID` (or normal variables if already set). For JSON request bodies, save `{"expectedVersion":2}` in a UTF-8 file and pass `--data-binary '@restore.json'`. Postman/Bruno: import `docs/openapi.json`, set base URL and Bearer token, substitute note ID, version and query fields. Dedicated client collections are scheduled for NOTE-13.

## Errors and concurrency

- 400 `INVALID_INPUT`: malformed parameters, nonpositive version, current source version, invalid body.
- 401: missing/invalid bearer authentication.
- 403 `FORBIDDEN`: insufficient history or edit permission, or disabled user.
- 404 `NOT_FOUND`: hidden or missing note, collection ID used as note ID, or unavailable source revision. A revoked reader does not receive current version metadata.
- 409 `VERSION_CONFLICT`: stale expected version; after authorization, note and collection mutation responses include `error.expectedVersion` and `error.currentVersion` (positive integers). Refetch current content and reconcile before retrying.
- 413/422: content validation limits or unsupported schema/content; `REVISION_ATTACHMENTS_UNSUPPORTED` for historical attachment restoration.
- 503 `DATABASE_NOT_READY`: dependency/transaction failure; no committed partial content or revision changes.

The existing ACL transaction lock serializes short database operations, not the user's editing session. Two clients submitting the same expected version cannot both commit. Deletion, moves, archive state changes affecting a note's own version, and content edits use the same version sequence. Constraint triggers check the latest snapshot and previous-version existence at commit; preexisting inconsistent histories cause migration failure rather than synthetic repair. Runtime roles cannot update or delete snapshots. Privileged maintenance remains a trusted boundary, and purge is deferred. No runtime qualification is claimed; use the real PostgreSQL integration suite and CI before deploying.
