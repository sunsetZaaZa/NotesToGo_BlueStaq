# Organization and resource lifecycle (NOTE-10 candidate)

All operations use `/api/v1`, a Rauthy bearer access token, and the same transaction-local actor/ACL lock as earlier PRs. No raw organization table access is given to the runtime. GET routes also accept HEAD. Use `BASE_URL=http://127.0.0.1:8080` and a fresh `ACCESS_TOKEN` from the browser PKCE helper in [IDENTITY.md](IDENTITY.md). `NOTE_ID`, `COLLECTION_ID`, and `TAG_ID` are UUIDs returned by creation calls. `V` is the current resource version. `after` is the last UUID returned as `nextAfter`; limit defaults to 50 and is 1–100. `nextAfter:null` means no further results.

## REST contract

| Method | Path | Input (besides path UUID) | Success / permissions |
|---|---|---|---|
| GET | `/tags` | `after?`, `limit?` | 200 `{items:[{id,label}],nextAfter}`; caller-owned tags only |
| POST | `/tags` | `{label}` (1–128 characters, trimmed) | 201 `{id,label}`; owner-created tag |
| PATCH | `/tags/{id}` | `{label}` | 200 tag; owner only; last serialized write wins |
| DELETE | `/tags/{id}` | none | 204; owner; removes all assignments and versions affected notes |
| GET | `/notes/{id}/tags` | `after?`, `limit?` | 200 tag page; read permission on note |
| POST | `/notes/{id}/tags` | `{tagId,expectedVersion}` | 200 current note; owner or authorized editor, same-owner visible tag |
| DELETE | `/notes/{id}/tags/{tagId}` | `expectedVersion` query | 200 current note; same assignment authority |
| PUT / DELETE | `/notes/{id}/favorite` | none | 204; caller-specific flag; read |
| PUT / DELETE | `/notes/{id}/pin` | none | 204; caller-specific flag; read |
| PUT / DELETE | `/collections/{id}/favorite` | none | 204; caller-specific flag; read |
| PUT / DELETE | `/collections/{id}/pin` | none | 204; caller-specific flag; read |
| GET | `/favorites` | `after?`, `limit?` | 200 `{items:[{id,kind,name,favorite,pinned,version}],nextAfter}` |
| GET | `/pins` | `after?`, `limit?` | 200 same page format |
| POST | `/notes/{id}/archive` | `{expectedVersion}` | 200 current note; edit |
| POST | `/notes/{id}/unarchive` | `{expectedVersion}` | 200 current note; edit |
| POST | `/notes/{id}/duplicate` | `{expectedVersion,destinationCollectionId?,confirmExposure?}` | 201 independent note; read and duplicate |
| POST | `/collections/{id}/duplicate` | `{expectedVersion,destinationParentId?,confirmExposure?}` | 201 independent collection; read and duplicate for all included resources |
| GET | `/trash` | `type?` (`note` or `collection`), `after?`, `limit?` | 200 `{items:[{id,kind,name,parentId,version,deletedAt,deletionBatchId}],nextAfter}`; owner |
| DELETE | `/trash/{id}` | `expectedVersion`, `confirm=true` query | 204 permanent purge; owner only |

Archive and unarchive collections and restore deleted collections/notes using the existing endpoints in [COLLECTIONS.md](COLLECTIONS.md) and [NOTES.md](NOTES.md). All new request objects reject unknown fields. Errors use the existing error envelope: 400 invalid input/confirmation, 401 invalid/missing token, 403 disabled user/permission denied, 404 hidden/missing object or tag, 409 version conflict or `TAG_EXISTS`, 412 exposure confirmation, 422 invalid hierarchy or `ATTACHMENT_REFERENCE_INVALID`, 503 unavailable. The machine-readable specification identifies parameters and response schemas.

## Semantics and safety

- Tags are case-normalized with PostgreSQL `lower(btrim(label))` using the database collation, not universal Unicode case folding. Tag ownership is immutable. An editor can use a same-owner tag only if already visible on a readable note; arbitrary tag UUID guesses cannot reveal the private tag directory. The owner alone creates/renames/deletes tags. Assignment/removal changes the note version and writes a content snapshot; history restoration does not restore tags. Label rename changes tag metadata without rewriting note history. Tag deletion removes links and versions all affected notes (including trash). No assignment change means no new version.
- Favorites and pins are independent per-user flags, not sharing grants. PUT and DELETE are idempotent settings, with no note version change. Listings filter current ACL and effective archive state; trash or revoked access hides entries. Unsetting both flags removes the preference row; purge removes all preferences. A later independent legitimate access grant may reveal an old preference. No private names are included for inaccessible resources. NOTE-11 adds integrated list/search filters.
- Archive hides normal listings, not direct read access; a collection's archive state applies to descendants. Trash hides the content from all normal access. Restore is owner-only with valid parent and exposure revalidation; earlier deletion batches remain trashed. Note archive/unarchive snapshots maintain revision integrity.
- Duplication requires read+duplicate on every included live resource, copies current referenced attachments with new IDs, and is atomic under the shared ACL lock. The new tree belongs to the caller, starts at version 1, preserves current title/content/description and own archive flags, and excludes deleted subtrees, tags, favorites, pins, prior revisions and source shares. Internal note links are not rewritten or permissions; managed attachment IDs are rewritten. Root source version is checked; the entire subtree is read consistently during the transaction, not pinned to an earlier client-side descendant snapshot. Maximum 10,000 resources and existing depth limits. Destination must belong to caller and be active/unarchived. A non-owner cannot duplicate directly into a shared destination; an owner must explicitly confirm inherited exposure. Granting duplicate authorizes a separate caller-owned copy that can later be shared by that copy's owner; it does not grant resharing of the original. Do not enable duplicate if that distribution is unwanted.
- Purge is irreversible within the service. It requires current version, explicit `confirm=true`, owner and a wholly deleted subtree; it permanently deletes every descendant, including older deletion batches, unlike restore. Remove only the intended subtree; select a child if a smaller purge is wanted. Independent surviving grants are unaffected; dependent revoked lineage edges are removed with audit events to avoid dangling foreign keys. Audit IDs and metadata survive purge; backups may still contain content. No scheduled purge. Attachment purge enqueues durable cleanup for unreferenced objects; independent copies retain immutable bytes.

## cURL examples (Bash)

```bash
# Create a tag; copy the returned id into TAG_ID.
curl -fsS -X POST "$BASE_URL/api/v1/tags" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d '{"label":"Work"}'
curl -fsS "$BASE_URL/api/v1/tags?limit=20" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS -X PATCH "$BASE_URL/api/v1/tags/$TAG_ID" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d '{"label":"Projects"}'
curl -fsS -X POST "$BASE_URL/api/v1/notes/$NOTE_ID/tags" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"tagId\":\"$TAG_ID\",\"expectedVersion\":$V}"
curl -fsS "$BASE_URL/api/v1/notes/$NOTE_ID/tags" -H "Authorization: Bearer $ACCESS_TOKEN"
# Refresh V from the last successful response before removing.
curl -fsS -X DELETE "$BASE_URL/api/v1/notes/$NOTE_ID/tags/$TAG_ID?expectedVersion=$V" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS -X DELETE "$BASE_URL/api/v1/tags/$TAG_ID" -H "Authorization: Bearer $ACCESS_TOKEN"
for resource in "notes/$NOTE_ID" "collections/$COLLECTION_ID"; do
  for flag in favorite pin; do
    curl -fsS -X PUT "$BASE_URL/api/v1/$resource/$flag" -H "Authorization: Bearer $ACCESS_TOKEN"
    curl -fsS -X DELETE "$BASE_URL/api/v1/$resource/$flag" -H "Authorization: Bearer $ACCESS_TOKEN"
  done
done
curl -fsS "$BASE_URL/api/v1/favorites" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS "$BASE_URL/api/v1/pins" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS -X POST "$BASE_URL/api/v1/notes/$NOTE_ID/archive" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":$V}"
# Refresh V.
curl -fsS -X POST "$BASE_URL/api/v1/notes/$NOTE_ID/unarchive" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":$V}"
curl -fsS -X POST "$BASE_URL/api/v1/notes/$NOTE_ID/duplicate" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":$V}"
# CV is the collection version, not the note version.
curl -fsS -X POST "$BASE_URL/api/v1/collections/$COLLECTION_ID/duplicate" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":$CV}"
curl -fsS "$BASE_URL/api/v1/trash?type=note" -H "Authorization: Bearer $ACCESS_TOKEN"
# DELETED_ID and DV from trash response; intentionally destructive. Review descendants before use.
curl -fsS -X DELETE "$BASE_URL/api/v1/trash/$DELETED_ID?expectedVersion=$DV&confirm=true" -H "Authorization: Bearer $ACCESS_TOKEN"
```

These are separate operation examples, not an automatically executed script. In PowerShell use `curl.exe` and save a JSON payload to a UTF-8 file (e.g. `@{expectedVersion=1} | ConvertTo-Json | Set-Content -Encoding utf8NoBOM body.json` in PowerShell 7); use `--data-binary '@body.json'`. In Postman or Bruno select the method/path above, Bearer token, query parameters and raw JSON where applicable. Import `docs/openapi.json` for request shapes; curated client collections are planned for NOTE-13. Examples are not live-verified.
