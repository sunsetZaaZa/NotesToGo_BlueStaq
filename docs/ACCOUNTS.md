# Application profiles and team administration (NOTE-04)

Implementation candidate, not runtime-qualified. Rauthy manages accounts, login, recovery and email verification; this service manages profiles and membership only. A first successfully authorized request provisions one internal UUID keyed by `(issuer, subject)`; email is never an ownership key. When a DB is configured, the identity probe also provisions/checks local access. With no DB the probe remains an OIDC-only diagnostic; all application routes fail closed. Disabled users are rejected with 403; no profile API can update `enabled`, `issuer`, `subject` or identity-provider attributes. A privileged operator may disable local accounts in the database while using the application's exclusive ACL transaction lock (see below). Provider logout/suspension remains subject to the existing JWT expiration policy.

## Decisions and security boundaries

D13 working decision: personal resource ownership, direct named-user sharing in NOTE-09, team membership for organization and scoped directory discovery only. No implicit access to private resources, even for team owners/admins. No global directory or exact global email lookup. Team members see their own team membership; directory returns enabled users only within selected team, or exact ID/display-name matches among self and co-members. Known user UUIDs may be used for invitations outside the caller's teams; invalid, disabled and already-member targets receive the same 404. Email invitations do not query user existence. Team deletion removes team-specific invitations and memberships, retains users, audit and personal resources. No actual email is sent by Notes; sharer delivers the one-time invitation token privately. This is distinct from Rauthy's account enrollment/recovery email.

All requests use an exclusive transaction-scoped advisory lock before provisioning/authorization reads (`0x4e4f5445535f4150`; use SQL hex expression below). This intentionally serializes administration for small teams and avoids lock upgrades. Membership, invitation changes and append-only audit writes are atomic. RLS and content grants remain NOTE-05; the runtime role currently has broad user/team administration table reads and bounded column writes but no content or audit read permission. Direct DB clients are outside the application authorization boundary. Operator changes affecting authorization must take the same lock:

```sql
BEGIN;
SELECT pg_advisory_xact_lock(('x4e4f5445535f4150')::bit(64)::bigint);
UPDATE public.users SET enabled=false WHERE id='REPLACE-WITH-USER-UUID';
COMMIT;
```

Use the migrator/authorized DBA role; never expose this as a public endpoint. Account lifecycle synchronization with Rauthy is not implemented. UUID cursor paging is not a stable snapshot across writes; each page rechecks membership. Default 50, range 1–100; `nextAfter` null means no additional items at query time.

| Action | Owner | Admin | Member |
|---|---|---|---|
| View team and members | Yes | Yes | Yes |
| Edit name/description | Yes | Yes | No |
| Invite member | Yes | Yes | No |
| Invite admin | Yes | No | No |
| List/revoke member invitations | Yes | Yes | No |
| List/revoke admin invitations | Yes | No | No |
| Promote/demote admins | Yes | No | No |
| Remove another member | Yes | Yes | No |
| Remove another admin | Yes | No | No |
| Leave team | Transfer first | Yes | Yes |
| Transfer ownership / delete team | Yes | No | No |

Owner transfer requires an enabled existing member; former owner becomes admin. The unique owner index and deferred FK preserve exactly one owner. Demotion/removal permanently revokes outstanding invitations issued under lost authority. Ownership transfer revokes old owner's outstanding admin invitations. Acceptance checks current issuer authority and local enabled status as well as token expiry/revocation/usage. The token comprises two OS-generated UUIDv4 values (244 random bits), represented as 64 lowercase hexadecimal characters; only SHA-256 is persisted. Token is returned only at creation, never in list/audit. Default expiry 24 hours, range 60–604800 seconds. Wrong subject, unverified/wrong email, already-member, expired, revoked, replayed, missing or unauthorized-issuer token all return the same 404 `INVITATION_INVALID`. Email matching is exact, case-sensitive, using a current signed access-token `email` claim with `email_verified=true` and scope `email`; no caller-supplied acceptance email or stale cached profile is trusted. The signed claim may remain valid for the JWT lifetime. For existing Rauthy deployments enable `email` in allowed/default scopes of `notes-cli` manually, since bootstrap does not update existing clients. ID-targeted invitations do not require email scope.

## REST contracts

All routes below are prefixed `/api/v1`. All require `Authorization: Bearer <access-token>`. `Content-Type: application/json` for bodies, including versioned DELETE. Unknown body/query fields rejected. UUID path parameters are internal application IDs. JSON response keys use camelCase. Errors: 400 invalid input (including bad JSON or query), 401 missing/invalid token, 403 insufficient scope/local disabled/forbidden action, 404 unknown or out-of-scope team or invalid invitation, 409 stale `expectedVersion`, 503 unavailable DB/identity. Error envelope has `error.code`, `error.message`, `error.requestId`; body never echoes tokens. GET also supports HEAD. `204` has no body. Profile display name max 512 chars; empty clears it; preferences object replaces previous preferences, max serialized 16 KiB. Team name 1–512 nonblank chars, description up to 8192; expectedVersion positive integer, starts at 1, increments on metadata or membership changes. Invitation create/revoke do not change team version; their own lifecycle state is serialized by lock. No-op role update does not bump version. All UUIDs server-generated.

| Method / path | Request parameters/body | Success |
|---|---|---|
| GET /users/me | none | 200 profile |
| PATCH /users/me | expectedVersion, displayName and/or preferences | 200 profile |
| GET /users/directory | teamId and/or exact; after, limit | 200 page of `{id,displayName}` |
| GET /teams | after, limit | 200 page of teams |
| POST /teams | name, optional description | 201 team |
| GET /teams/{id} | team UUID | 200 team |
| PATCH /teams/{id} | expectedVersion, name and/or description | 200 team |
| DELETE /teams/{id} | expectedVersion | 204 |
| GET /teams/{id}/members | after, limit | 200 page of `{userId,displayName,role,enabled}` |
| PATCH /teams/{id}/members/{userId} | expectedVersion, role admin/member | 200 team |
| DELETE /teams/{id}/members/{userId} | expectedVersion | 204 |
| POST /teams/{id}/transfer-ownership | expectedVersion, userId | 200 team |
| GET /teams/{id}/invitations | after, limit | 200 page of invitations, no token |
| POST /teams/{id}/invitations | exactly one targetUserId/email, role admin/member, optional expiresInSeconds | 201 invitation including token |
| DELETE /teams/{id}/invitations/{inviteId} | no body | 204 |
| POST /team-invitations/accept | token | 200 team |

Profile: `{"id":"uuid","displayName":null,"preferences":{},"version":1,"verifiedEmail":null}`. `verifiedEmail` is derived from this request's validated token; no persistent email directory is maintained. Team: `{"id":"uuid","name":"Engineering","description":"","ownerId":"uuid","version":1,"role":"owner"}`. Page: `{"items":[],"nextAfter":null}`. Invitation creation returns `id,teamId,targetUserId,email,role,expiresAt,token`; listing includes `createdBy,usedAt,revokedAt` instead of token. One of targetUserId/email is null. Timestamps UTC in the default database configuration. Errors do not return current version of inaccessible objects; re-fetch an authorized resource to resolve conflicts.

## cURL examples (Bash)

Acquire separate short-lived tokens for owner and recipient via the PKCE helper in README. Keep tokens in local shell variables, never save them in source, screenshots, sync or logs. Replace identifiers/versions from the responses; examples are separate operations, not a blindly executable mutation sequence.

```sh
BASE=http://127.0.0.1:8080/api/v1
curl -fsS "$BASE/users/me" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS -X PATCH "$BASE/users/me" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d '{"expectedVersion":1,"displayName":"Alice","preferences":{"theme":"dark"}}'
curl -fsS "$BASE/users/directory?teamId=$TEAM_ID&limit=20" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS "$BASE/users/directory?exact=$USER_ID" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS "$BASE/teams?limit=20" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS -X POST "$BASE/teams" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d '{"name":"Engineering","description":"Small team"}'
curl -fsS "$BASE/teams/$TEAM_ID" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS -X PATCH "$BASE/teams/$TEAM_ID" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d '{"expectedVersion":1,"description":"Updated"}'
curl -fsS "$BASE/teams/$TEAM_ID/members" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS -X POST "$BASE/teams/$TEAM_ID/invitations" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"targetUserId\":\"$USER_ID\",\"role\":\"member\"}"
curl -fsS -X POST "$BASE/teams/$TEAM_ID/invitations" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d '{"email":"recipient@example.invalid","role":"member","expiresInSeconds":3600}'
curl -fsS "$BASE/teams/$TEAM_ID/invitations" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS -X DELETE "$BASE/teams/$TEAM_ID/invitations/$INVITE_ID" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS -X POST "$BASE/team-invitations/accept" -H "Authorization: Bearer $RECIPIENT_TOKEN" -H 'Content-Type: application/json' -d "{\"token\":\"$INVITE_TOKEN\"}"
curl -fsS -X PATCH "$BASE/teams/$TEAM_ID/members/$USER_ID" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":$TEAM_VERSION,\"role\":\"admin\"}"
curl -fsS -X POST "$BASE/teams/$TEAM_ID/transfer-ownership" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":$TEAM_VERSION,\"userId\":\"$USER_ID\"}"
curl -fsS -X DELETE "$BASE/teams/$TEAM_ID/members/$USER_ID" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":$TEAM_VERSION}"
curl -fsS -X DELETE "$BASE/teams/$TEAM_ID" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":$TEAM_VERSION}"
```

For PowerShell, use `curl.exe` for GET; for JSON bodies `Invoke-RestMethod -Uri "$BASE/teams" -Method Post -Headers @{Authorization="Bearer $ACCESS_TOKEN"} -ContentType 'application/json' -Body (@{name='Engineering'} | ConvertTo-Json)` avoids native argument escaping pitfalls. Other requests use the same URI/method/body contracts. Postman/Bruno: import `docs/openapi.json` (where supported) or create requests with the table; choose Bearer auth using local secret variables, set JSON bodies and path/query inputs, and avoid saving token responses. Full curated client collections are NOTE-13.

## Qualification

`cargo test --locked --test identity` runs synthetic OIDC checks; `cargo test --locked --test identity users_teams_invites_and_isolation -- --ignored` additionally requires a disposable migrated PostgreSQL with `NOTES_TEST_FRESH_DATABASE=1`, runtime/migrator URLs, and no production data. CI migration-upgrade job provisions it. `tests/postgres/check.sh` verifies roles, constraints and isolation. Run real Rauthy enrollment, login and verified email invitations on an actual Compose stack; synthetic JWT tests do not establish provider compatibility. Confirm owner/admin/member routes, disabled users, token replay, expiry, revocation, stale versions, and no access to note data. Current environment cannot execute Rust/Postgres/Docker.
