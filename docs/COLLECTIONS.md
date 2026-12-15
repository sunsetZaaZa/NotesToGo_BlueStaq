# Collections API (NOTE-06 candidate)

All routes require a Rauthy bearer access token. Use the configured development base URL, `http://127.0.0.1:8080`. The API provisions the local application identity via the existing account session. IDs are UUIDs. Collections are the sole folder-like container, not separate notebooks and folders. Root collections have no parent. A direct grant to a child of an inaccessible parent appears as a virtual root, with `parentId: null`; no private parent name, ID or path is returned. Notes may eventually be unorganized (NOTE-07). The collections note-list endpoint reads authorized metadata only, not note content; there is no public note CRUD yet.

## Operations

| Method | Path (under `/api/v1`) | Inputs | Permission and result |
|---|---|---|---|
| GET/HEAD | `/collections` | `parentId` optional, `after`, `limit`, `archived` | Visible root/virtual root by default, otherwise children of readable parent; 200 page |
| POST | `/collections` | `name`, `description?`, `parentId?`, `acceptInheritedAccess?` | Own root or createChildren on parent; 201 collection |
| GET/HEAD | `/collections/{id}` | none | Read; 200 collection, even if archived |
| PATCH | `/collections/{id}` | `expectedVersion`, `name` and/or `description` | Edit; 200 collection |
| DELETE | `/collections/{id}` | `expectedVersion` query | Owner or parent deleteChildren; 204 |
| GET/HEAD | `/collections/{id}/children` | `after`, `limit`, `archived` | Read parent; 200 visible collection page |
| GET/HEAD | `/collections/{id}/notes` | same | Read parent; 200 visible note-summary page |
| POST | `/collections/{id}/move` | `expectedVersion`, explicit `parentId` UUID or null, `confirmExposure?` | Owner or edit + source/destination moveChildren; 200 |
| POST | `/collections/{id}/archive` | `expectedVersion` | Edit; 200 |
| POST | `/collections/{id}/unarchive` | `expectedVersion` | Edit; 200 |
| POST | `/collections/{id}/restore` | `expectedVersion`, `confirmExposure?` | Owner only; 200 restored collection |

Unknown fields rejected. Names 1–512 Unicode characters, nonblank, no NUL; descriptions <=8192 characters, default empty, no NUL. Expected version is a positive signed 64-bit integer. Create starts at 1; successful actual mutations increment version. A no-op move or archive state is not incremented. A stale authorized update returns 409, not a silent overwrite. Pages ordered by UUID, `limit` defaults to 50, range 1–100, `after` is the last item UUID, `nextAfter` null if no more. `archived=true` includes both archived and unarchived items; default false excludes effective archive through any ancestor. HEAD returns headers and status only.

Collection response fields: `id`, `ownerId`, `createdBy`, `parentId` (nullable/redacted), `name`, `description`, `version`, `archivedAt` (nullable RFC3339 timestamp), `effectivelyArchived`, `createdAt`, `updatedAt`, `permissions` (integer effective mask, see [AUTHORIZATION.md](AUTHORIZATION.md)). A page is `{"items":[...],"nextAfter":null}`. Note summaries substitute `title`, `contentFormat`, `contentSchemaVersion` for `name`/`description`; never include content or history. The mask is ordinary effective access, not a share-delegation decision. OpenAPI: [openapi.json](openapi.json).

## Hierarchy and exposure

The existing global ACL transaction lock serializes writes; these routes reuse the provisioning session, which currently also takes an exclusive lock for reads. Database functions independently enforce the actor, capabilities, same-owner hierarchy, depth (32 collections, note leaf allowed), cycles and explicit exposure checks. Child resources inherit the parent's immutable owner; `createdBy` records the actual creator. Creating under a shared parent requires explicit `acceptInheritedAccess:true`, including for owner; a root has no inherited audience. Archived destinations are not allowed for new children, moves or restore.

Moves cannot change owners; non-owner moves require edit on the collection and moveChildren on readable old and new parents, so a recipient cannot move to root or from a hidden parent. A newly introduced valid destination grant scope is conservatively treated as possible audience expansion, even if an independent grant already gives equivalent access. Non-owners cannot make that move; owners must send `confirmExposure:true` for the current expected version. Confirmation acknowledges current inheritance under the lock; it is not an audience snapshot or a general sharing entitlement. Moving out invalidates delegated grants whose source no longer covers the resource. Those grant rows and dependent edges are revoked permanently, affected shares get a new version and audit event, and moving back never reactivates them. Invalid paths already present in the moved subtree are sealed before changing ancestry; this conservatively also revokes dormant grants scoped to trashed descendants of a moved subtree. Ordinary direct valid grants on active resources remain independent. NOTE-09 will complete editable grant APIs and permanent downgrade/revocation on source changes, including dormant grants.

Archive is an effective subtree listing state, not a sharing revocation. A directly readable archived resource remains readable. Archive changes the collection's own version only; descendants inherit the flag through ancestry. Delete soft-deletes the live subtree in one transaction, assigns a deletion batch and increments affected versions, but preserves earlier independently trashed subtrees. Existing valid scoped grants become dormant; invalid grants are permanently revoked. The parent must be live/unarchived before restoring. Restore affects only the selected matching batch subtree, increments versions and revalidates dormant grants, permanently sealing invalid edges. If current inherited or dormant grants would expose restored content, the owner must explicitly confirm. Old revoked grants never reactivate. Note versions affected by trash/restore receive immutable snapshots and previous attachment references in the same transaction. A 204 delete has no body; if restoring before NOTE-10 provides trash listing, use known collection ID and pre-delete version + 1. Trash listing, purge, duplicate, note CRUD and full sharing management are not exposed yet.

## Errors

`400 INVALID_INPUT` (bad JSON/query/UUID/version), `401 INVALID_ACCESS_TOKEN`, `403 FORBIDDEN` (or insufficient scope), `404 NOT_FOUND` (inaccessible/wrong kind/deleted, or non-owner restore), `409 VERSION_CONFLICT`, `412 EXPOSURE_CONFIRMATION_REQUIRED` (retry only after user confirms), `422 INVALID_HIERARCHY` (cycle, depth, cross-owner or archived destination), `503 DATABASE_NOT_READY` / `IDENTITY_NOT_READY`. Errors are the common request-ID envelope; no SQL details, hidden parent ID or grant recipients. Failed requests roll back all changes. API validation and database constraints are both required.

## cURL examples

Use a short-lived token from the documented Rauthy login flow. Set `BASE_URL=http://127.0.0.1:8080` and substitute actual UUIDs for `PARENT_ID`, `COLLECTION_ID`, `DEST_ID`, and current version for `VERSION`. JSON variable interpolation below uses trusted UUIDs and positive integer versions. Windows uses `curl.exe` with PowerShell quoting or JSON files (`--data-binary @request.json`); import OpenAPI JSON into Postman/Bruno where supported or use their Bearer auth and JSON request editors. Generated client collections are planned for NOTE-13.

```sh
curl -fsS -H "Authorization: Bearer $ACCESS_TOKEN" "$BASE_URL/api/v1/collections?limit=50"
curl -fsS -X POST -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d '{"name":"Engineering"}' "$BASE_URL/api/v1/collections"
curl -fsS -X POST -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"name\":\"Meetings\",\"parentId\":\"$PARENT_ID\",\"acceptInheritedAccess\":true}" "$BASE_URL/api/v1/collections"
curl -fsS -H "Authorization: Bearer $ACCESS_TOKEN" "$BASE_URL/api/v1/collections/$COLLECTION_ID"
curl -fsS -X PATCH -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":$VERSION,\"name\":\"Planning\"}" "$BASE_URL/api/v1/collections/$COLLECTION_ID"
curl -fsS -H "Authorization: Bearer $ACCESS_TOKEN" "$BASE_URL/api/v1/collections/$COLLECTION_ID/children"
curl -fsS -H "Authorization: Bearer $ACCESS_TOKEN" "$BASE_URL/api/v1/collections/$COLLECTION_ID/notes?archived=true"
curl -fsS -X POST -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":$VERSION,\"parentId\":\"$DEST_ID\",\"confirmExposure\":false}" "$BASE_URL/api/v1/collections/$COLLECTION_ID/move"
curl -fsS -X POST -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":$VERSION}" "$BASE_URL/api/v1/collections/$COLLECTION_ID/archive"
curl -fsS -X POST -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":$VERSION}" "$BASE_URL/api/v1/collections/$COLLECTION_ID/unarchive"
curl -fsS -X DELETE -H "Authorization: Bearer $ACCESS_TOKEN" "$BASE_URL/api/v1/collections/$COLLECTION_ID?expectedVersion=$VERSION"
curl -fsS -X POST -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":$VERSION,\"confirmExposure\":false}" "$BASE_URL/api/v1/collections/$COLLECTION_ID/restore"
```

Refresh version after each successful mutation. Change confirmation flags to true only after understanding exposure. Examples are candidate contracts, not evidence of running service. Run the opt-in integration test on a disposable migrated database only (`NOTES_TEST_FRESH_DATABASE=1`, both DB URLs configured): `cargo test --locked --test identity collection_hierarchy_sharing_and_atomic_lifecycle -- --ignored`. CI also checks restricted runtime role and all anonymous route denials. Actual runtime qualification pending.
