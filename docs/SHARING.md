# Grantor-controlled note and collection sharing (NOTE-09)

Implementation candidate; not runtime-qualified. Use a real Rauthy access token and the application UUID of each recipient (`GET /api/v1/users/me`); the scoped directory can find co-members. Team membership alone never gives content access. Known user UUIDs can be shared with across teams. There are no anonymous links, team-wide grants, expiry, approval requests, or new authentication endpoints.

## Authority and lifecycle

A share configuration has immutable resource, owner and grantor. Each recipient has an immutable `grantId` and `sourceGrantId`. A non-owner must choose **one** valid incoming grant (`grantId` from `shared-with-me`) covering the target; rights from separate incoming grants cannot be combined to distribute broader rights. Owners omit the source. Every grant defaults to read only. The following flags are supported:

| Flag | Default | Meaning |
|---|---|---|
| read | true | Required on every active grant; remove recipient to revoke read |
| edit | false | Modify resource content or metadata |
| readHistory | false | View historical note content (including inherited access) |
| share | false | Share within the source's capability ceiling |
| delegateSharing | false | Give others share/delegate authority; requires share |
| duplicate | false | Permission for duplication when NOTE-10 is implemented |
| export | false | Permission for backend export when supported |
| createChildren | false | Collection only; create child resources |
| deleteChildren | false | Collection only; delete permitted children |
| moveChildren | false | Collection only; move permitted children |

Flags omitted from a permission object use defaults, including during an edit. Permissions are **replaced**, not merged. To keep edit when enabling share, send both. A non-owner cannot grant flags not present in the specific source, cannot share to themselves, the owner, or a user already in the grant chain, and cannot extend past 16 grant edges. A note grant cannot contain child-management flags. Shared collections cover active descendants including future children; an individually shared child does not reveal private ancestors. Existing move/restore exposure checks still apply. A readable note can be copied outside the service by a reader; no backend can guarantee prevention of that behavior.

The grantor can add, replace, edit and remove their recipients; owner can inspect and revoke any configuration rooted in their owned resource, but cannot edit or add recipients as another grantor. A grantor must still have current share authority to add or edit. Grantor and owner can revoke their configuration or remove recipients even when it is dormant; a recipient can leave their own individual grant, not modify or inspect the full recipient set. Full inspection requires owner or grantor with current share authority; ordinary recipients see only their own grant. Owners can inspect dormant/revoked configurations. Normal incoming list omits dormant, revoked and otherwise invalid grants; outgoing/resource lists include inspectable revoked configurations, for audit. A share with no active recipients can remain open until explicitly revoked. Stored non-revoked entries in a configuration can be dormant and do not imply effective access.

When a grant is removed, or loses share, all descendants of that edge are permanently revoked. Other reductions intersect descendant permissions with their source. Removing delegateSharing strips both share and delegateSharing from downstream grants, then revokes their dependent grants as necessary. Independent paths are not affected. Restoration/upgrades never reinstate revoked edges or automatically increase downstream permissions. Re-adding a recipient creates a new grant UUID. Updating an existing recipient retains its grant UUID and source; supply the original source or omit it. To change source, remove and explicitly re-add. Each mutation and all affected downstream configurations advance their respective versions once per operation. Audit events record changes and versions in the same transaction. Current authorization is evaluated on every request; revocation cannot recall data already delivered or an operation authorized before revocation commits.

## API contract

All routes use Bearer access tokens. IDs in paths, recipient IDs and cursor IDs are UUIDs. JSON writes require `Content-Type: application/json`. Mutations other than create require `expectedVersion` (positive integer) in the body or DELETE query. Create requires 1–100 distinct recipients; add requires 1–100 new recipients without exceeding 100 live stored entries; replace requires 0–100 distinct recipients (empty removes everyone without closing the configuration). Omitted permission object means read only. `PATCH /shares/{id}` is a complete recipient-set replacement, and requires `recipients`; omitted users are removed, included existing users retain their grant IDs. An existing source is immutable. Unknown fields and duplicate typed JSON keys are rejected. Duplicate recipient IDs fail the request. The service is transactional; a bad entry rolls back the entire operation.

| Method and route (prefix `/api/v1`) | Parameters | Result |
|---|---|---|
| GET `/notes/{id}/shares` | after?, limit? | 200 SharePage |
| POST `/notes/{id}/shares` | recipients | 201 ShareDetail |
| GET `/collections/{id}/shares` | after?, limit? | 200 SharePage |
| POST `/collections/{id}/shares` | recipients | 201 ShareDetail |
| GET `/shares/{id}` | share UUID | 200 ShareDetail |
| PATCH `/shares/{id}` | expectedVersion, recipients | 200 ShareDetail |
| DELETE `/shares/{id}` | expectedVersion query | 204 |
| GET `/shares/{id}/recipients` | share UUID | 200 version and recipients |
| POST `/shares/{id}/recipients` | expectedVersion, recipients | 200 ShareDetail |
| PATCH `/shares/{id}/recipients/{userId}` | expectedVersion, permissions | 200 ShareDetail |
| DELETE `/shares/{id}/recipients/{userId}` | expectedVersion query | 204 |
| DELETE `/shares/{id}/grants/{grantId}/leave` | expectedVersion query | 204 |
| GET `/shares/{id}/history` | after?, limit? | 200 ShareAuditPage |
| GET `/shared-with-me` | after?, limit? | 200 IncomingSharePage |
| GET `/shared-by-me` | after?, limit? | 200 SharePage |

HEAD is supported on GET routes (same status/headers, no body). Pages have `items` and `nextAfter` (UUID/null), default 50, 1–100. Cursors sort by UUID, not timestamps. Audit page order is stable UUID order, with timestamps per event; concurrent inserts may require a fresh traversal. Share summary fields: `id`, `resourceId`, `resourceType` (`note` or `collection`), `sharedBy`, `version`, `revokedAt` (null or timestamp), `createdAt`, `updatedAt`. Detail includes `recipients` (non-revoked grants: `grantId`, `userId`, `sourceGrantId` nullable, full ten boolean `permissions`). Incoming items use `id` equal to `grantId`, `shareId` for config ID, full grant `permissions` and `effectivePermissions` on the directly granted scope; no other recipient identities or upstream source ID. A collection grant may be used as source on any eligible descendant. Incoming list identifies each independent grant separately. Fetch resource detail using the corresponding notes/collections endpoint; its numeric effective mask remains unchanged. Audit event fields: `id`, `actorId`, `action`, `metadata` (grant, old/new flags, source and version as applicable), `createdAt`, `requestId`. See [OpenAPI](openapi.json) for exact machine-readable schemas.

Errors: 400 invalid flags, request, duplicate recipient IDs or malformed cursor; 401 invalid token; 403 insufficient authority, invalid grant target/source, wrong kind of capability; 404 missing/hidden resource, share or recipient; 409 stale version (authorized current/expected versions) or add of existing active recipient; 413 request exceeds body limit; 503 dependencies unavailable. Hidden-resource queries cannot obtain share details; leave is addressed to the specific recipient grant. The owner/grantor can revoke known dormant configs without content access, not modify rights on an unavailable scope.

## Executable cURL examples

Set `BASE_URL=http://127.0.0.1:8080`, `ACCESS_TOKEN` using `scripts/oidc-login.py`, `NOTE_ID`, `COLLECTION_ID`, `USER_ID` (recipient), `OTHER_USER_ID`, and `SHARE_ID` using actual API responses. Use each response's version instead of hard-coded demonstration values. Set `GRANT_ID` to your own incoming grant UUID before leaving. For a non-owner, obtain `SOURCE_GRANT_ID` from their incoming list. Switch to the appropriate user's access token for their operations. Do not put tokens in committed files. The requests below are examples of each operation, not a single linear sequence.

```bash
# Create note share (read + edit, no reshare).
curl -fsS -X POST "$BASE_URL/api/v1/notes/$NOTE_ID/shares" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"recipients\":[{\"userId\":\"$USER_ID\",\"permissions\":{\"edit\":true}}]}"
# Create collection share (read only).
curl -fsS -X POST "$BASE_URL/api/v1/collections/$COLLECTION_ID/shares" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"recipients\":[{\"userId\":\"$USER_ID\"}]}"
# List both kinds, and full share detail.
curl -fsS "$BASE_URL/api/v1/notes/$NOTE_ID/shares?limit=50" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS "$BASE_URL/api/v1/collections/$COLLECTION_ID/shares?limit=50" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS "$BASE_URL/api/v1/shares/$SHARE_ID" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS "$BASE_URL/api/v1/shares/$SHARE_ID/recipients" -H "Authorization: Bearer $ACCESS_TOKEN"
# Edit recipient permissions; enable sharing but not delegation.
curl -fsS -X PATCH "$BASE_URL/api/v1/shares/$SHARE_ID/recipients/$USER_ID" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d '{"expectedVersion":1,"permissions":{"edit":true,"share":true}}'
# Authorized recipient creates a downstream read-only share, using their own token.
curl -fsS -X POST "$BASE_URL/api/v1/notes/$NOTE_ID/shares" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"recipients\":[{\"userId\":\"$OTHER_USER_ID\",\"sourceGrantId\":\"$SOURCE_GRANT_ID\"}]}"
# Add a new recipient to the original owner's share.
curl -fsS -X POST "$BASE_URL/api/v1/shares/$SHARE_ID/recipients" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":2,\"recipients\":[{\"userId\":\"$OTHER_USER_ID\"}]}"
# Replace all recipients, revoking omitted users and their downstream grants.
curl -fsS -X PATCH "$BASE_URL/api/v1/shares/$SHARE_ID" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":3,\"recipients\":[{\"userId\":\"$OTHER_USER_ID\"}]}"
# Inspect incoming, outgoing and history.
curl -fsS "$BASE_URL/api/v1/shared-with-me?limit=50" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS "$BASE_URL/api/v1/shared-by-me?limit=50" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS "$BASE_URL/api/v1/shares/$SHARE_ID/history?limit=50" -H "Authorization: Bearer $ACCESS_TOKEN"
# Remove one recipient, leave an incoming grant, revoke the whole share.
curl -fsS -X DELETE "$BASE_URL/api/v1/shares/$SHARE_ID/recipients/$USER_ID?expectedVersion=4" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS -X DELETE "$BASE_URL/api/v1/shares/$SHARE_ID/grants/$GRANT_ID/leave?expectedVersion=4" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS -X DELETE "$BASE_URL/api/v1/shares/$SHARE_ID?expectedVersion=5" -H "Authorization: Bearer $ACCESS_TOKEN"
```

PowerShell: use `curl.exe`, store JSON in a file with `ConvertTo-Json -Depth 10` and pass `--data-binary '@payload.json'`. For example:

```powershell
@{recipients=@(@{userId=$USER_ID;permissions=@{edit=$true}})} | ConvertTo-Json -Depth 10 | Set-Content -Encoding utf8 payload.json
curl.exe -fsS -X POST "$BASE_URL/api/v1/notes/$NOTE_ID/shares" -H "Authorization: Bearer $ACCESS_TOKEN" -H "Content-Type: application/json" --data-binary '@payload.json'
```

Postman/Bruno: import `docs/openapi.json` or create the above requests with local variables for base URL, resource/recipient IDs and bearer token. Refresh current version before mutation. Do not sync bearer tokens. Full dedicated client collections are scheduled for NOTE-13.

## Qualification

Run the existing disposable PostgreSQL upgrade test before `cargo test --locked --test identity sharing_grantor_control_cascade_and_inheritance -- --ignored` and `cargo test --locked --test identity sharing_revoke_races_and_dormant_grants -- --ignored`. CI includes them. Synthetic signed OIDC fixtures exercise Rust routing plus actual PostgreSQL when executed; they do not substitute for real Rauthy tests. SQL role tests deny raw grant access and private cascade execution. Real Rust, PostgreSQL, Rauthy and Docker verification is still outstanding. Attachment download/revocation and authorized subtree duplication require NOTE-12/10 respectively; do not mark them qualified here.
