# Complete REST API reference

Generated from [OpenAPI](openapi.json). See [API clients](API_CLIENTS.md) for setup. The 127 documented operations include HEAD and opt-in documentation. All examples are candidates until executed against real services. IDs and versions must be filled from actual authorized responses. Do not run destructive examples on real data.

## GET `/health/live`

Operation: `getLiveness`. Process liveness, independent of database or Rauthy.

Authentication: None.

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Process is responding | `{"type": "object", "required": ["status"], "properties": {"status": {"const": "live"}}}` (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getLiveness
```

## HEAD `/health/live`

Operation: `getLivenessHead`. Process liveness, independent of database or Rauthy. HEAD returns no body.

Authentication: None.

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Process is responding (no body) | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getLivenessHead
```

## GET `/health/ready`

Operation: `getReadiness`. Database schema, Rauthy and configured storage readiness.

Authentication: None.

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Database, identity signing keys and configured attachment storage checks passed | `{"type": "object", "required": ["status"], "properties": {"status": {"const": "ready"}}}` (application/json) |
| 503 | Database/schema, OIDC signing keys or attachment storage unavailable (DATABASE_NOT_READY, IDENTITY_NOT_READY, STORAGE_NOT_READY). | `{"type": "object", "required": ["error"], "properties": {"error": {"type": "object", "required": ["code", "message", "requestId"], "properties": {"code": {"enum": ["DATABASE_NOT_READY", "IDENTITY_NOT_READY", "STORAGE_NOT_READY"]}, "message": {"type": "string"}, "requestId": {"type": "string", "format": "uuid"}}}}}` (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getReadiness
```

## HEAD `/health/ready`

Operation: `getReadinessHead`. Database schema, Rauthy and configured storage readiness. HEAD returns no body.

Authentication: None.

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Database, identity signing keys and configured attachment storage checks passed | No body |
| 503 | Database/schema, OIDC signing keys or attachment storage unavailable (DATABASE_NOT_READY, IDENTITY_NOT_READY, STORAGE_NOT_READY). | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getReadinessHead
```

## GET `/api/v1/identity`

Operation: `getIdentity`. Validated Rauthy issuer and subject; provisions local profile when database is configured.

Authentication: Rauthy bearer access token.

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Validated OIDC identity; local profile provisioned/checked if DB configured. | `{"type": "object", "required": ["issuer", "subject"], "properties": {"issuer": {"type": "string"}, "subject": {"type": "string"}}}` (application/json) |
| 401 | INVALID_ACCESS_TOKEN | No body |
| 403 | INSUFFICIENT_SCOPE or FORBIDDEN (locally disabled) | No body |
| 503 | IDENTITY_NOT_READY or DATABASE_NOT_READY | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getIdentity
```

## HEAD `/api/v1/identity`

Operation: `headIdentity`. Validated Rauthy issuer and subject; provisions local profile when database is configured. HEAD returns no body.

Authentication: Rauthy bearer access token.

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Validated OIDC identity; local profile provisioned/checked if DB configured. | No body |
| 401 | INVALID_ACCESS_TOKEN | No body |
| 403 | INSUFFICIENT_SCOPE or FORBIDDEN (locally disabled) | No body |
| 503 | IDENTITY_NOT_READY or DATABASE_NOT_READY | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py headIdentity
```

## GET `/api/v1/users/me`

Operation: `getProfile`. Current enabled identity, provisions on successful first request.

Authentication: Rauthy bearer access token.

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Profile`](#schema-profile) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getProfile
```

## HEAD `/api/v1/users/me`

Operation: `getProfileHead`. Current enabled identity, provisions on successful first request.

Authentication: Rauthy bearer access token.

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 409 | Stale version | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getProfileHead
```

## PATCH `/api/v1/users/me`

Operation: `updateProfile`. Self only; expected version required.

Authentication: Rauthy bearer access token.

Request body: [`ProfileUpdate`](#schema-profileupdate). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1,
  "displayName": "Example profile"
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Profile`](#schema-profile) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py updateProfile --set expectedVersion=REPLACE_ME --allow-write
```

## GET `/api/v1/users/directory`

Operation: `directory`. Require teamId and/or exact. Scope to self or co-members; no global listing.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `teamId` | query | No | `{"type": "string", "format": "uuid"}` |
| `exact` | query | No | `{"type": "string", "maxLength": 512}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`DirectoryPage`](#schema-directorypage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py directory
```

## HEAD `/api/v1/users/directory`

Operation: `directoryHead`. Require teamId and/or exact. Scope to self or co-members; no global listing.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `teamId` | query | No | `{"type": "string", "format": "uuid"}` |
| `exact` | query | No | `{"type": "string", "maxLength": 512}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 409 | Stale version | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py directoryHead
```

## GET `/api/v1/teams`

Operation: `listTeams`. Own memberships only.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`TeamPage`](#schema-teampage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listTeams
```

## HEAD `/api/v1/teams`

Operation: `listTeamsHead`. Own memberships only.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 409 | Stale version | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listTeamsHead
```

## POST `/api/v1/teams`

Operation: `createTeam`. Creator becomes owner.

Authentication: Rauthy bearer access token.

Request body: [`TeamCreate`](#schema-teamcreate). Example (replace placeholder IDs and current version):

```json
{
  "name": "Example team",
  "description": "Disposable API example"
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 201 | Success | [`Team`](#schema-team) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py createTeam --allow-write
```

## GET `/api/v1/teams/{id}`

Operation: `getTeam`. Members only.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Team`](#schema-team) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getTeam --set teamId=REPLACE_ME
```

## HEAD `/api/v1/teams/{id}`

Operation: `getTeamHead`. Members only.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 409 | Stale version | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getTeamHead --set teamId=REPLACE_ME
```

## PATCH `/api/v1/teams/{id}`

Operation: `updateTeam`. Owner/admin only.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`TeamUpdate`](#schema-teamupdate). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1,
  "name": "Updated example team"
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Team`](#schema-team) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py updateTeam --set expectedVersion=REPLACE_ME --set teamId=REPLACE_ME --allow-write
```

## DELETE `/api/v1/teams/{id}`

Operation: `deleteTeam`. Owner only. No personal content deleted.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`ExpectedVersion`](#schema-expectedversion). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py deleteTeam --set expectedVersion=REPLACE_ME --set teamId=REPLACE_ME --allow-write
```

## GET `/api/v1/teams/{id}/members`

Operation: `listMembers`. Members only.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`MemberPage`](#schema-memberpage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listMembers --set teamId=REPLACE_ME
```

## HEAD `/api/v1/teams/{id}/members`

Operation: `listMembersHead`. Members only.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 409 | Stale version | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listMembersHead --set teamId=REPLACE_ME
```

## PATCH `/api/v1/teams/{id}/members/{userId}`

Operation: `changeRole`. Owner/admin role ceiling; cannot assign owner.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `userId` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`RoleUpdate`](#schema-roleupdate). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1,
  "role": "admin"
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Team`](#schema-team) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py changeRole --set expectedVersion=REPLACE_ME --set teamId=REPLACE_ME --set userId=REPLACE_ME --allow-write
```

## DELETE `/api/v1/teams/{id}/members/{userId}`

Operation: `removeMember`. Owner/admin role ceiling or self; owner cannot leave before transfer.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `userId` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`ExpectedVersion`](#schema-expectedversion). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py removeMember --set expectedVersion=REPLACE_ME --set teamId=REPLACE_ME --set userId=REPLACE_ME --allow-write
```

## POST `/api/v1/teams/{id}/transfer-ownership`

Operation: `transferOwnership`. Owner only; enabled existing member; old owner becomes admin.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`OwnershipTransfer`](#schema-ownershiptransfer). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1,
  "userId": "11111111-1111-4111-8111-111111111111"
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Team`](#schema-team) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py transferOwnership --set expectedVersion=REPLACE_ME --set teamId=REPLACE_ME --set userId=REPLACE_ME --allow-write
```

## GET `/api/v1/teams/{id}/invitations`

Operation: `listInvitations`. Owner/admin; admin sees member invitations only; no token.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`InvitationPage`](#schema-invitationpage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listInvitations --set teamId=REPLACE_ME
```

## HEAD `/api/v1/teams/{id}/invitations`

Operation: `listInvitationsHead`. Owner/admin; admin sees member invitations only; no token.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 409 | Stale version | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listInvitationsHead --set teamId=REPLACE_ME
```

## POST `/api/v1/teams/{id}/invitations`

Operation: `createInvitation`. Owner/admin role ceiling. Token returned once; no email is sent.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`InvitationCreate`](#schema-invitationcreate). Example (replace placeholder IDs and current version):

```json
{
  "targetUserId": "11111111-1111-4111-8111-111111111111",
  "role": "member"
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 201 | Success | [`InvitationCreated`](#schema-invitationcreated) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py createInvitation --set teamId=REPLACE_ME --set userId=REPLACE_ME --allow-write
```

## DELETE `/api/v1/teams/{id}/invitations/{inviteId}`

Operation: `revokeInvitation`. Owner/admin role ceiling.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `inviteId` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py revokeInvitation --set inviteId=REPLACE_ME --set teamId=REPLACE_ME --allow-write
```

## POST `/api/v1/team-invitations/accept`

Operation: `acceptInvitation`. Matching user ID or current verified email claim. Single use, expiry and issuer authority checked.

Authentication: Rauthy bearer access token.

Request body: [`InvitationAccept`](#schema-invitationaccept). Example (replace placeholder IDs and current version):

```json
{
  "token": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Team`](#schema-team) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py acceptInvitation --set invitationToken=REPLACE_ME --allow-write
```

## GET `/api/v1/collections`

Operation: `listCollections`. List visible root/virtual-root collections or children of visible parent; archived=true includes archived. Supports authorized text, preference and sort filters; UUID after is legacy id order only. See SEARCH.md.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `parentId` | query | No | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |
| `archived` | query | No | `{"type": "boolean", "default": false}` |
| `q` | query | No | `{"type": "string", "minLength": 1, "maxLength": 256}` |
| `favorite` | query | No | `{"type": "boolean"}` |
| `pinned` | query | No | `{"type": "boolean"}` |
| `sort` | query | No | `{"type": "string", "enum": ["id", "name", "updated", "relevance"], "default": "id"}` |
| `cursor` | query | No | `{"type": "string", "maxLength": 4096}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`CollectionPage`](#schema-collectionpage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listCollections
```

## HEAD `/api/v1/collections`

Operation: `listCollectionsHead`. List visible root/virtual-root collections or children of visible parent; archived=true includes archived.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `parentId` | query | No | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |
| `archived` | query | No | `{"type": "boolean", "default": false}` |
| `q` | query | No | `{"type": "string", "minLength": 1, "maxLength": 256}` |
| `favorite` | query | No | `{"type": "boolean"}` |
| `pinned` | query | No | `{"type": "boolean"}` |
| `sort` | query | No | `{"type": "string", "enum": ["id", "name", "updated", "relevance"], "default": "id"}` |
| `cursor` | query | No | `{"type": "string", "maxLength": 4096}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 409 | Stale version | No body |
| 412 | Exposure confirmation required | No body |
| 422 | Invalid hierarchy or destination | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listCollectionsHead
```

## POST `/api/v1/collections`

Operation: `createCollection`. Create root or child. Child needs createChildren and accepts inherited access if shared.

Authentication: Rauthy bearer access token.

Request body: [`CollectionCreate`](#schema-collectioncreate). Example (replace placeholder IDs and current version):

```json
{
  "name": "Example collection"
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 201 | Success | [`Collection`](#schema-collection) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py createCollection --allow-write
```

## GET `/api/v1/collections/{id}`

Operation: `getCollection`. Read visible collection, including archived; hidden parent redacted.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Collection`](#schema-collection) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getCollection --set collectionId=REPLACE_ME
```

## HEAD `/api/v1/collections/{id}`

Operation: `getCollectionHead`. Read visible collection, including archived; hidden parent redacted.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 409 | Stale version | No body |
| 412 | Exposure confirmation required | No body |
| 422 | Invalid hierarchy or destination | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getCollectionHead --set collectionId=REPLACE_ME
```

## PATCH `/api/v1/collections/{id}`

Operation: `updateCollection`. Edit and expectedVersion required.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`CollectionUpdate`](#schema-collectionupdate). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1,
  "name": "Renamed collection"
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Collection`](#schema-collection) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py updateCollection --set collectionId=REPLACE_ME --set expectedVersion=REPLACE_ME --allow-write
```

## DELETE `/api/v1/collections/{id}`

Operation: `deleteCollection`. Owner or authorized parent deleteChildren; soft delete live subtree.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `expectedVersion` | query | Yes | `{"type": "integer", "minimum": 1}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py deleteCollection --set collectionId=REPLACE_ME --set expectedVersion=REPLACE_ME --allow-write
```

## GET `/api/v1/collections/{id}/children`

Operation: `listCollectionChildren`. Read parent; visible children only. archived=true includes archived. Note listing returns metadata only. Supports authorized text, preference and sort filters; UUID after is legacy id order only. See SEARCH.md.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |
| `archived` | query | No | `{"type": "boolean", "default": false}` |
| `q` | query | No | `{"type": "string", "minLength": 1, "maxLength": 256}` |
| `favorite` | query | No | `{"type": "boolean"}` |
| `pinned` | query | No | `{"type": "boolean"}` |
| `sort` | query | No | `{"type": "string", "enum": ["id", "name", "updated", "relevance"], "default": "id"}` |
| `cursor` | query | No | `{"type": "string", "maxLength": 4096}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`CollectionPage`](#schema-collectionpage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listCollectionChildren --set collectionId=REPLACE_ME
```

## HEAD `/api/v1/collections/{id}/children`

Operation: `listCollectionChildrenHead`. Read parent; visible children only. archived=true includes archived. Note listing returns metadata only.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |
| `archived` | query | No | `{"type": "boolean", "default": false}` |
| `q` | query | No | `{"type": "string", "minLength": 1, "maxLength": 256}` |
| `favorite` | query | No | `{"type": "boolean"}` |
| `pinned` | query | No | `{"type": "boolean"}` |
| `sort` | query | No | `{"type": "string", "enum": ["id", "name", "updated", "relevance"], "default": "id"}` |
| `cursor` | query | No | `{"type": "string", "maxLength": 4096}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 409 | Stale version | No body |
| 412 | Exposure confirmation required | No body |
| 422 | Invalid hierarchy or destination | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listCollectionChildrenHead --set collectionId=REPLACE_ME
```

## GET `/api/v1/collections/{id}/notes`

Operation: `listCollectionNotes`. Read parent; visible children only. archived=true includes archived. Note listing returns metadata only. Supports authorized text, preference and sort filters; UUID after is legacy id order only. See SEARCH.md.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |
| `archived` | query | No | `{"type": "boolean", "default": false}` |
| `q` | query | No | `{"type": "string", "minLength": 1, "maxLength": 256}` |
| `favorite` | query | No | `{"type": "boolean"}` |
| `pinned` | query | No | `{"type": "boolean"}` |
| `sort` | query | No | `{"type": "string", "enum": ["id", "name", "updated", "relevance"], "default": "id"}` |
| `cursor` | query | No | `{"type": "string", "maxLength": 4096}` |
| `tagId` | query | No | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`CollectionNoteSummaryPage`](#schema-collectionnotesummarypage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listCollectionNotes --set collectionId=REPLACE_ME
```

## HEAD `/api/v1/collections/{id}/notes`

Operation: `listCollectionNotesHead`. Read parent; visible children only. archived=true includes archived. Note listing returns metadata only.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |
| `archived` | query | No | `{"type": "boolean", "default": false}` |
| `q` | query | No | `{"type": "string", "minLength": 1, "maxLength": 256}` |
| `favorite` | query | No | `{"type": "boolean"}` |
| `pinned` | query | No | `{"type": "boolean"}` |
| `sort` | query | No | `{"type": "string", "enum": ["id", "name", "updated", "relevance"], "default": "id"}` |
| `cursor` | query | No | `{"type": "string", "maxLength": 4096}` |
| `tagId` | query | No | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 409 | Stale version | No body |
| 412 | Exposure confirmation required | No body |
| 422 | Invalid hierarchy or destination | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listCollectionNotesHead --set collectionId=REPLACE_ME
```

## POST `/api/v1/collections/{id}/move`

Operation: `moveCollection`. Explicit nullable parentId. Same owner, bounded hierarchy; non-owner audience expansion denied; owner must confirm new exposure.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`CollectionMove`](#schema-collectionmove). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1,
  "parentId": null
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Collection`](#schema-collection) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py moveCollection --set collectionId=REPLACE_ME --set expectedVersion=REPLACE_ME --allow-write
```

## POST `/api/v1/collections/{id}/archive`

Operation: `archiveCollection`. Edit permission; hide subtree from default lists.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`ExpectedVersion`](#schema-expectedversion). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Collection`](#schema-collection) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py archiveCollection --set collectionId=REPLACE_ME --set expectedVersion=REPLACE_ME --allow-write
```

## POST `/api/v1/collections/{id}/unarchive`

Operation: `unarchiveCollection`. Edit permission; restore normal listing unless ancestor archived.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`ExpectedVersion`](#schema-expectedversion). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Collection`](#schema-collection) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py unarchiveCollection --set collectionId=REPLACE_ME --set expectedVersion=REPLACE_ME --allow-write
```

## POST `/api/v1/collections/{id}/restore`

Operation: `restoreCollection`. Owner only. Restore matching deletion batch; confirm current exposure.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`CollectionRestore`](#schema-collectionrestore). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Collection`](#schema-collection) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py restoreCollection --set collectionId=REPLACE_ME --set expectedVersion=REPLACE_ME --allow-write
```

## GET `/api/v1/notes`

Operation: `listNotes`. Permission-filtered metadata for all visible notes; collectionId filters direct children, rootOnly selects visible roots (including hidden parents). archived=true includes archived. Supports authorized text, preference and sort filters; UUID after is legacy id order only. See SEARCH.md.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `collectionId` | query | No | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |
| `archived` | query | No | `{"type": "boolean", "default": false}` |
| `rootOnly` | query | No | `{"type": "boolean", "default": false}` |
| `q` | query | No | `{"type": "string", "minLength": 1, "maxLength": 256}` |
| `favorite` | query | No | `{"type": "boolean"}` |
| `pinned` | query | No | `{"type": "boolean"}` |
| `sort` | query | No | `{"type": "string", "enum": ["id", "name", "updated", "relevance"], "default": "id"}` |
| `cursor` | query | No | `{"type": "string", "maxLength": 4096}` |
| `tagId` | query | No | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`NotePage`](#schema-notepage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listNotes
```

## HEAD `/api/v1/notes`

Operation: `listNotesHead`. Same status and headers as GET, no body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `collectionId` | query | No | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |
| `archived` | query | No | `{"type": "boolean", "default": false}` |
| `rootOnly` | query | No | `{"type": "boolean", "default": false}` |
| `q` | query | No | `{"type": "string", "minLength": 1, "maxLength": 256}` |
| `favorite` | query | No | `{"type": "boolean"}` |
| `pinned` | query | No | `{"type": "boolean"}` |
| `sort` | query | No | `{"type": "string", "enum": ["id", "name", "updated", "relevance"], "default": "id"}` |
| `cursor` | query | No | `{"type": "string", "maxLength": 4096}` |
| `tagId` | query | No | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 409 | Stale version | No body |
| 412 | Exposure confirmation required | No body |
| 422 | Invalid hierarchy or destination | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listNotesHead
```

## POST `/api/v1/notes`

Operation: `createNote`. Create a note with initial immutable revision; collection placement requires createChildren and explicit inherited exposure acceptance.

Authentication: Rauthy bearer access token.

Request body: [`NoteCreate`](#schema-notecreate). Example (replace placeholder IDs and current version):

```json
{
  "title": "Example note",
  "contentFormat": "markdown",
  "contentSchemaVersion": 1,
  "content": {
    "text": "# Example\n\nDatabase requirements"
  }
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 201 | Success | [`Note`](#schema-note) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 413 | Request or content exceeds limit | [`Error`](#schema-error) (application/json) |
| 422 | Invalid document, hierarchy or note-scoped attachment reference | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py createNote --allow-write
```

## GET `/api/v1/notes/{id}`

Operation: `getNote`. Retrieve current document if readable.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Note`](#schema-note) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getNote --set noteId=REPLACE_ME
```

## HEAD `/api/v1/notes/{id}`

Operation: `getNoteHead`. Same status and headers as GET, no body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 409 | Stale version | No body |
| 412 | Exposure confirmation required | No body |
| 422 | Invalid hierarchy or destination | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getNoteHead --set noteId=REPLACE_ME
```

## PATCH `/api/v1/notes/{id}`

Operation: `updateNote`. Title-only or complete format/schema/content replacement; requires edit and expectedVersion.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`NoteUpdate`](#schema-noteupdate). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1,
  "title": "Updated example note"
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Note`](#schema-note) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 413 | Request or content exceeds limit | [`Error`](#schema-error) (application/json) |
| 422 | Invalid document, hierarchy or note-scoped attachment reference | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py updateNote --set expectedVersion=REPLACE_ME --set noteId=REPLACE_ME --allow-write
```

## DELETE `/api/v1/notes/{id}`

Operation: `deleteNote`. Soft delete; owner or parent deleteChildren permission, expectedVersion query.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `expectedVersion` | query | Yes | `{"type": "integer", "minimum": 1}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py deleteNote --set expectedVersion=REPLACE_ME --set noteId=REPLACE_ME --allow-write
```

## POST `/api/v1/notes/{id}/move`

Operation: `moveNote`. Move within same owner; explicit collectionId (null means root), version and exposure checks.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`NoteMove`](#schema-notemove). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1,
  "collectionId": null
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Note`](#schema-note) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py moveNote --set expectedVersion=REPLACE_ME --set noteId=REPLACE_ME --allow-write
```

## POST `/api/v1/notes/{id}/restore`

Operation: `restoreNote`. Owner restores individually deleted note; exposure confirmation may be required.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`NoteRestore`](#schema-noterestore). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Note`](#schema-note) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy or destination | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py restoreNote --set expectedVersion=REPLACE_ME --set noteId=REPLACE_ME --allow-write
```

## GET `/api/v1/notes/{id}/revisions`

Operation: `listRevisions`. Read + readHistory; ascending version cursor, metadata only.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "integer", "minimum": 1}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`RevisionPage`](#schema-revisionpage) (application/json) |
| 400 | Invalid parameters or version | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission denied | [`Error`](#schema-error) (application/json) |
| 404 | Resource or revision not found | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listRevisions --set noteId=REPLACE_ME
```

## HEAD `/api/v1/notes/{id}/revisions`

Operation: `listRevisionsHead`. Same status and headers as GET, no body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "integer", "minimum": 1}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid parameters or version | No body |
| 401 | Missing or invalid access token | No body |
| 403 | Permission denied | No body |
| 404 | Resource or revision not found | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listRevisionsHead --set noteId=REPLACE_ME
```

## GET `/api/v1/notes/{id}/revisions/compare`

Operation: `compareRevisions`. Read + readHistory; two snapshots and changed field names, not automatic merge.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `fromVersion` | query | Yes | `{"type": "integer", "minimum": 1}` |
| `toVersion` | query | Yes | `{"type": "integer", "minimum": 1}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`RevisionComparison`](#schema-revisioncomparison) (application/json) |
| 400 | Invalid parameters or version | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission denied | [`Error`](#schema-error) (application/json) |
| 404 | Resource or revision not found | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py compareRevisions --set fromVersion=REPLACE_ME --set noteId=REPLACE_ME --set toVersion=REPLACE_ME
```

## HEAD `/api/v1/notes/{id}/revisions/compare`

Operation: `compareRevisionsHead`. Same status and headers as GET, no body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `fromVersion` | query | Yes | `{"type": "integer", "minimum": 1}` |
| `toVersion` | query | Yes | `{"type": "integer", "minimum": 1}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid parameters or version | No body |
| 401 | Missing or invalid access token | No body |
| 403 | Permission denied | No body |
| 404 | Resource or revision not found | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py compareRevisionsHead --set fromVersion=REPLACE_ME --set noteId=REPLACE_ME --set toVersion=REPLACE_ME
```

## GET `/api/v1/notes/{id}/revisions/{version}`

Operation: `getRevision`. Read + readHistory; retrieve immutable content snapshot.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `version` | path | Yes | `{"type": "integer", "minimum": 1}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Revision`](#schema-revision) (application/json) |
| 400 | Invalid parameters or version | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission denied | [`Error`](#schema-error) (application/json) |
| 404 | Resource or revision not found | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getRevision --set noteId=REPLACE_ME --set version=REPLACE_ME
```

## HEAD `/api/v1/notes/{id}/revisions/{version}`

Operation: `getRevisionHead`. Same status and headers as GET, no body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `version` | path | Yes | `{"type": "integer", "minimum": 1}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid parameters or version | No body |
| 401 | Missing or invalid access token | No body |
| 403 | Permission denied | No body |
| 404 | Resource or revision not found | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getRevisionHead --set noteId=REPLACE_ME --set version=REPLACE_ME
```

## POST `/api/v1/notes/{id}/revisions/{version}/restore`

Operation: `restoreRevision`. Read + edit + readHistory; restore older content only as a new version.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `version` | path | Yes | `{"type": "integer", "minimum": 1}` |

Request body: [`ExpectedVersion`](#schema-expectedversion). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Note`](#schema-note) (application/json) |
| 400 | Invalid parameters or version | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission denied | [`Error`](#schema-error) (application/json) |
| 404 | Resource or revision not found | [`Error`](#schema-error) (application/json) |
| 409 | Stale version (includes expectedVersion and currentVersion after authorization) | [`Error`](#schema-error) (application/json) |
| 413 | Historical content exceeds validation limit | [`Error`](#schema-error) (application/json) |
| 422 | Invalid document, hierarchy or note-scoped attachment reference | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py restoreRevision --set expectedVersion=REPLACE_ME --set noteId=REPLACE_ME --set version=REPLACE_ME --allow-write
```

## GET `/api/v1/notes/{id}/shares`

Operation: `listNotesShares`. Owner or authorized grantor; only inspectable share configurations on this resource.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`SharePage`](#schema-sharepage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission or source authority denied | [`Error`](#schema-error) (application/json) |
| 404 | Missing or inaccessible resource or grant | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listNotesShares --set noteId=REPLACE_ME
```

## HEAD `/api/v1/notes/{id}/shares`

Operation: `listNotesSharesHead`. Same status and headers as GET, no response body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Missing or invalid access token | No body |
| 403 | Permission or source authority denied | No body |
| 404 | Missing or inaccessible resource or grant | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listNotesSharesHead --set noteId=REPLACE_ME
```

## POST `/api/v1/notes/{id}/shares`

Operation: `createNotesShare`. Create per-recipient grants; non-owner must supply an individual valid source grant.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`ShareCreate`](#schema-sharecreate). Example (replace placeholder IDs and current version):

```json
{
  "recipients": [
    {
      "userId": "11111111-1111-4111-8111-111111111111",
      "permissions": {
        "read": true,
        "edit": false,
        "share": false
      }
    }
  ]
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 201 | Success | [`ShareDetail`](#schema-sharedetail) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission or source authority denied | [`Error`](#schema-error) (application/json) |
| 404 | Missing or inaccessible resource or grant | [`Error`](#schema-error) (application/json) |
| 409 | Stale share version or duplicate active recipient | [`Error`](#schema-error) (application/json) |
| 413 | Request body too large | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py createNotesShare --set noteId=REPLACE_ME --set userId=REPLACE_ME --allow-write
```

## GET `/api/v1/collections/{id}/shares`

Operation: `listCollectionsShares`. Owner or authorized grantor; only inspectable share configurations on this resource.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`SharePage`](#schema-sharepage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission or source authority denied | [`Error`](#schema-error) (application/json) |
| 404 | Missing or inaccessible resource or grant | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listCollectionsShares --set collectionId=REPLACE_ME
```

## HEAD `/api/v1/collections/{id}/shares`

Operation: `listCollectionsSharesHead`. Same status and headers as GET, no response body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Missing or invalid access token | No body |
| 403 | Permission or source authority denied | No body |
| 404 | Missing or inaccessible resource or grant | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listCollectionsSharesHead --set collectionId=REPLACE_ME
```

## POST `/api/v1/collections/{id}/shares`

Operation: `createCollectionsShare`. Create per-recipient grants; non-owner must supply an individual valid source grant.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`ShareCreate`](#schema-sharecreate). Example (replace placeholder IDs and current version):

```json
{
  "recipients": [
    {
      "userId": "11111111-1111-4111-8111-111111111111",
      "permissions": {
        "read": true,
        "edit": false,
        "share": false
      }
    }
  ]
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 201 | Success | [`ShareDetail`](#schema-sharedetail) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission or source authority denied | [`Error`](#schema-error) (application/json) |
| 404 | Missing or inaccessible resource or grant | [`Error`](#schema-error) (application/json) |
| 409 | Stale share version or duplicate active recipient | [`Error`](#schema-error) (application/json) |
| 413 | Request body too large | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py createCollectionsShare --set collectionId=REPLACE_ME --set userId=REPLACE_ME --allow-write
```

## GET `/api/v1/shares/{id}`

Operation: `getShare`. Owner or currently authorized grantor only.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`ShareDetail`](#schema-sharedetail) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission or source authority denied | [`Error`](#schema-error) (application/json) |
| 404 | Missing or inaccessible resource or grant | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getShare --set shareId=REPLACE_ME
```

## HEAD `/api/v1/shares/{id}`

Operation: `getShareHead`. Same status and headers as GET, no response body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Missing or invalid access token | No body |
| 403 | Permission or source authority denied | No body |
| 404 | Missing or inaccessible resource or grant | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getShareHead --set shareId=REPLACE_ME
```

## PATCH `/api/v1/shares/{id}`

Operation: `replaceShareRecipients`. Grantor only; atomically replace recipient set, retain unchanged grant IDs, revoke omitted entries. Empty set removes everyone.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`ShareReplace`](#schema-sharereplace). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1,
  "recipients": [
    {
      "userId": "11111111-1111-4111-8111-111111111111",
      "permissions": {
        "read": true
      }
    }
  ]
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`ShareDetail`](#schema-sharedetail) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission or source authority denied | [`Error`](#schema-error) (application/json) |
| 404 | Missing or inaccessible resource or grant | [`Error`](#schema-error) (application/json) |
| 409 | Stale share version or duplicate active recipient | [`Error`](#schema-error) (application/json) |
| 413 | Request body too large | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py replaceShareRecipients --set expectedVersion=REPLACE_ME --set shareId=REPLACE_ME --set userId=REPLACE_ME --allow-write
```

## DELETE `/api/v1/shares/{id}`

Operation: `revokeShare`. Owner or grantor; permanently revoke configuration and dependent grants.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `expectedVersion` | query | Yes | `{"type": "integer", "minimum": 1}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission or source authority denied | [`Error`](#schema-error) (application/json) |
| 404 | Missing or inaccessible resource or grant | [`Error`](#schema-error) (application/json) |
| 409 | Stale share version or duplicate active recipient | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py revokeShare --set expectedVersion=REPLACE_ME --set shareId=REPLACE_ME --allow-write
```

## GET `/api/v1/shares/{id}/recipients`

Operation: `listShareRecipients`. Owner or currently authorized grantor; at most 100 active stored grants.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`ShareRecipients`](#schema-sharerecipients) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission or source authority denied | [`Error`](#schema-error) (application/json) |
| 404 | Missing or inaccessible resource or grant | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listShareRecipients --set shareId=REPLACE_ME
```

## HEAD `/api/v1/shares/{id}/recipients`

Operation: `listShareRecipientsHead`. Same status and headers as GET, no response body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Missing or invalid access token | No body |
| 403 | Permission or source authority denied | No body |
| 404 | Missing or inaccessible resource or grant | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listShareRecipientsHead --set shareId=REPLACE_ME
```

## POST `/api/v1/shares/{id}/recipients`

Operation: `addShareRecipients`. Grantor only; append new recipients without changing existing grants.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`ShareAdd`](#schema-shareadd). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1,
  "recipients": [
    {
      "userId": "11111111-1111-4111-8111-111111111111",
      "permissions": {
        "read": true
      }
    }
  ]
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`ShareDetail`](#schema-sharedetail) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission or source authority denied | [`Error`](#schema-error) (application/json) |
| 404 | Missing or inaccessible resource or grant | [`Error`](#schema-error) (application/json) |
| 409 | Stale share version or duplicate active recipient | [`Error`](#schema-error) (application/json) |
| 413 | Request body too large | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py addShareRecipients --set expectedVersion=REPLACE_ME --set shareId=REPLACE_ME --set userId=REPLACE_ME --allow-write
```

## PATCH `/api/v1/shares/{id}/recipients/{userId}`

Operation: `editShareRecipient`. Grantor only; replace flags on one existing recipient without changing source lineage.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `userId` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`ShareEdit`](#schema-shareedit). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1,
  "permissions": {
    "read": true,
    "edit": true,
    "share": false
  }
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`ShareDetail`](#schema-sharedetail) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission or source authority denied | [`Error`](#schema-error) (application/json) |
| 404 | Missing or inaccessible resource or grant | [`Error`](#schema-error) (application/json) |
| 409 | Stale share version or duplicate active recipient | [`Error`](#schema-error) (application/json) |
| 413 | Request body too large | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py editShareRecipient --set expectedVersion=REPLACE_ME --set shareId=REPLACE_ME --set userId=REPLACE_ME --allow-write
```

## DELETE `/api/v1/shares/{id}/recipients/{userId}`

Operation: `removeShareRecipient`. Owner or grantor; permanently remove recipient and dependent grants.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `userId` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `expectedVersion` | query | Yes | `{"type": "integer", "minimum": 1}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission or source authority denied | [`Error`](#schema-error) (application/json) |
| 404 | Missing or inaccessible resource or grant | [`Error`](#schema-error) (application/json) |
| 409 | Stale share version or duplicate active recipient | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py removeShareRecipient --set expectedVersion=REPLACE_ME --set shareId=REPLACE_ME --set userId=REPLACE_ME --allow-write
```

## DELETE `/api/v1/shares/{id}/grants/{grantId}/leave`

Operation: `leaveShareGrant`. Recipient only; revoke own incoming grant, leaving independent grants untouched.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `grantId` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `expectedVersion` | query | Yes | `{"type": "integer", "minimum": 1}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission or source authority denied | [`Error`](#schema-error) (application/json) |
| 404 | Missing or inaccessible resource or grant | [`Error`](#schema-error) (application/json) |
| 409 | Stale share version or duplicate active recipient | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py leaveShareGrant --set expectedVersion=REPLACE_ME --set grantId=REPLACE_ME --set shareId=REPLACE_ME --allow-write
```

## GET `/api/v1/shares/{id}/history`

Operation: `getShareHistory`. Owner or currently authorized grantor; UUID-paginated audit records.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`ShareAuditPage`](#schema-shareauditpage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission or source authority denied | [`Error`](#schema-error) (application/json) |
| 404 | Missing or inaccessible resource or grant | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getShareHistory --set shareId=REPLACE_ME
```

## HEAD `/api/v1/shares/{id}/history`

Operation: `getShareHistoryHead`. Same status and headers as GET, no response body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Missing or invalid access token | No body |
| 403 | Permission or source authority denied | No body |
| 404 | Missing or inaccessible resource or grant | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getShareHistoryHead --set shareId=REPLACE_ME
```

## GET `/api/v1/shared-with-me`

Operation: `listIncomingShares`. Only active grants addressed to current user, not other recipients.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`IncomingSharePage`](#schema-incomingsharepage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission or source authority denied | [`Error`](#schema-error) (application/json) |
| 404 | Missing or inaccessible resource or grant | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listIncomingShares
```

## HEAD `/api/v1/shared-with-me`

Operation: `listIncomingSharesHead`. Same status and headers as GET, no response body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Missing or invalid access token | No body |
| 403 | Permission or source authority denied | No body |
| 404 | Missing or inaccessible resource or grant | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listIncomingSharesHead
```

## GET `/api/v1/shared-by-me`

Operation: `listOutgoingShares`. Own inspectable share configurations, including revoked configurations.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`SharePage`](#schema-sharepage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Missing or invalid access token | [`Error`](#schema-error) (application/json) |
| 403 | Permission or source authority denied | [`Error`](#schema-error) (application/json) |
| 404 | Missing or inaccessible resource or grant | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listOutgoingShares
```

## HEAD `/api/v1/shared-by-me`

Operation: `listOutgoingSharesHead`. Same status and headers as GET, no response body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Missing or invalid access token | No body |
| 403 | Permission or source authority denied | No body |
| 404 | Missing or inaccessible resource or grant | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listOutgoingSharesHead
```

## GET `/api/v1/tags`

Operation: `listTags`. List caller-owned tags; no cross-owner directory.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`TagPage`](#schema-tagpage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listTags
```

## HEAD `/api/v1/tags`

Operation: `listTagsHead`. Same status and headers as GET, no body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listTagsHead
```

## POST `/api/v1/tags`

Operation: `createTag`. Create owner tag; trimmed case-normalized uniqueness.

Authentication: Rauthy bearer access token.

Request body: [`TagLabel`](#schema-taglabel). Example (replace placeholder IDs and current version):

```json
{
  "label": "Example tag"
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 201 | Success | [`Tag`](#schema-tag) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 409 | Tag label already exists for owner | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py createTag --allow-write
```

## PATCH `/api/v1/tags/{id}`

Operation: `updateTag`. Owner-only label change; serialized last-write behavior.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`TagLabel`](#schema-taglabel). Example (replace placeholder IDs and current version):

```json
{
  "label": "Example tag"
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Tag`](#schema-tag) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Tag label already exists for owner | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py updateTag --set tagId=REPLACE_ME --allow-write
```

## DELETE `/api/v1/tags/{id}`

Operation: `deleteTag`. Owner-only deletion; removes assignments and versions affected notes.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py deleteTag --set tagId=REPLACE_ME --allow-write
```

## GET `/api/v1/notes/{id}/tags`

Operation: `listNoteTags`. Read-authorized tags on this note only.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`TagPage`](#schema-tagpage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listNoteTags --set noteId=REPLACE_ME
```

## HEAD `/api/v1/notes/{id}/tags`

Operation: `listNoteTagsHead`. Same status and headers as GET, no body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listNoteTagsHead --set noteId=REPLACE_ME
```

## POST `/api/v1/notes/{id}/tags`

Operation: `assignNoteTag`. Versioned assignment; editor may use only same-owner tags already visible on readable notes.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`TagAssignment`](#schema-tagassignment). Example (replace placeholder IDs and current version):

```json
{
  "tagId": "11111111-1111-4111-8111-111111111111",
  "expectedVersion": 1
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Note`](#schema-note) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py assignNoteTag --set expectedVersion=REPLACE_ME --set noteId=REPLACE_ME --set tagId=REPLACE_ME --allow-write
```

## DELETE `/api/v1/notes/{id}/tags/{tagId}`

Operation: `removeNoteTag`. Versioned removal; returns current note.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `tagId` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `expectedVersion` | query | Yes | `{"type": "integer", "minimum": 1}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Note`](#schema-note) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py removeNoteTag --set expectedVersion=REPLACE_ME --set noteId=REPLACE_ME --set tagId=REPLACE_ME --allow-write
```

## PUT `/api/v1/notes/{id}/favorite`

Operation: `setNoteFavorite`. Per-user setting; current read required; no resource version increment.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py setNoteFavorite --set noteId=REPLACE_ME --allow-write
```

## DELETE `/api/v1/notes/{id}/favorite`

Operation: `clearNoteFavorite`. Per-user setting; current read required; no resource version increment.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py clearNoteFavorite --set noteId=REPLACE_ME --allow-write
```

## PUT `/api/v1/notes/{id}/pin`

Operation: `setNotePin`. Per-user setting; current read required; no resource version increment.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py setNotePin --set noteId=REPLACE_ME --allow-write
```

## DELETE `/api/v1/notes/{id}/pin`

Operation: `clearNotePin`. Per-user setting; current read required; no resource version increment.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py clearNotePin --set noteId=REPLACE_ME --allow-write
```

## PUT `/api/v1/collections/{id}/favorite`

Operation: `setCollectionFavorite`. Per-user setting; current read required; no resource version increment.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py setCollectionFavorite --set collectionId=REPLACE_ME --allow-write
```

## DELETE `/api/v1/collections/{id}/favorite`

Operation: `clearCollectionFavorite`. Per-user setting; current read required; no resource version increment.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py clearCollectionFavorite --set collectionId=REPLACE_ME --allow-write
```

## PUT `/api/v1/collections/{id}/pin`

Operation: `setCollectionPin`. Per-user setting; current read required; no resource version increment.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py setCollectionPin --set collectionId=REPLACE_ME --allow-write
```

## DELETE `/api/v1/collections/{id}/pin`

Operation: `clearCollectionPin`. Per-user setting; current read required; no resource version increment.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py clearCollectionPin --set collectionId=REPLACE_ME --allow-write
```

## GET `/api/v1/favorites`

Operation: `listFavorites`. Caller preferences, current readable non-archived resources only.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`ResourcePreferencePage`](#schema-resourcepreferencepage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listFavorites
```

## HEAD `/api/v1/favorites`

Operation: `listFavoritesHead`. Same status and headers as GET, no body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listFavoritesHead
```

## GET `/api/v1/pins`

Operation: `listPins`. Caller preferences, current readable non-archived resources only.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`ResourcePreferencePage`](#schema-resourcepreferencepage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listPins
```

## HEAD `/api/v1/pins`

Operation: `listPinsHead`. Same status and headers as GET, no body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listPinsHead
```

## POST `/api/v1/notes/{id}/archive`

Operation: `archiveNote`. Versioned note lifecycle; edit required; snapshot on state change.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`ExpectedVersion`](#schema-expectedversion). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Note`](#schema-note) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py archiveNote --set expectedVersion=REPLACE_ME --set noteId=REPLACE_ME --allow-write
```

## POST `/api/v1/notes/{id}/unarchive`

Operation: `unarchiveNote`. Versioned note lifecycle; edit required; snapshot on state change.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`ExpectedVersion`](#schema-expectedversion). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Note`](#schema-note) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py unarchiveNote --set expectedVersion=REPLACE_ME --set noteId=REPLACE_ME --allow-write
```

## POST `/api/v1/notes/{id}/duplicate`

Operation: `duplicateNote`. New caller-owned copy, all included resources require duplicate rights. No source ACL, tags, preferences or history. Confirm owner exposure; non-owner exposure denied.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`NoteDuplicate`](#schema-noteduplicate). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 201 | Success | [`Note`](#schema-note) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 413 | Logical attachment quota exceeded | [`Error`](#schema-error) (application/json) |
| 422 | Invalid document, hierarchy or note-scoped attachment reference | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py duplicateNote --set expectedVersion=REPLACE_ME --set noteId=REPLACE_ME --allow-write
```

## POST `/api/v1/collections/{id}/duplicate`

Operation: `duplicateCollection`. New caller-owned copy, all included resources require duplicate rights. No source ACL, tags, preferences or history. Confirm owner exposure; non-owner exposure denied.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

Request body: [`CollectionDuplicate`](#schema-collectionduplicate). Example (replace placeholder IDs and current version):

```json
{
  "expectedVersion": 1
}
```

| Status | Meaning | Response schema |
|---|---|---|
| 201 | Success | [`Collection`](#schema-collection) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 412 | Exposure confirmation required | [`Error`](#schema-error) (application/json) |
| 413 | Logical attachment quota exceeded | [`Error`](#schema-error) (application/json) |
| 422 | Invalid document, hierarchy or note-scoped attachment reference | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py duplicateCollection --set collectionId=REPLACE_ME --set expectedVersion=REPLACE_ME --allow-write
```

## GET `/api/v1/trash`

Operation: `listTrash`. Owner-only soft-deleted resources, including deletion batch ID.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |
| `type` | query | No | `{"type": "string", "enum": ["note", "collection"]}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`TrashResourcePage`](#schema-trashresourcepage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listTrash
```

## HEAD `/api/v1/trash`

Operation: `listTrashHead`. Same status and headers as GET, no body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |
| `type` | query | No | `{"type": "string", "enum": ["note", "collection"]}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listTrashHead
```

## DELETE `/api/v1/trash/{id}`

Operation: `purgeTrash`. Owner-only irreversible purge of entire deleted subtree including older batches; confirm=true and version required.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `expectedVersion` | query | Yes | `{"type": "integer", "minimum": 1}` |
| `confirm` | query | Yes | `{"type": "boolean", "const": true}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale version | [`Error`](#schema-error) (application/json) |
| 422 | Invalid hierarchy, destination or attachment-bearing resource not supported yet | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py purgeTrash --set expectedVersion=REPLACE_ME --set trashId=REPLACE_ME --allow-write
```

## GET `/api/v1/search`

Operation: `searchResources`. Search current readable note titles/content prefixes and collection names; no snippets, total counts or raw document content.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `q` | query | Yes | `{"type": "string", "minLength": 1, "maxLength": 256}` |
| `favorite` | query | No | `{"type": "boolean"}` |
| `pinned` | query | No | `{"type": "boolean"}` |
| `sort` | query | No | `{"type": "string", "enum": ["id", "name", "updated", "relevance"], "default": "relevance"}` |
| `cursor` | query | No | `{"type": "string", "maxLength": 4096}` |
| `tagId` | query | No | `{"type": "string", "format": "uuid"}` |
| `type` | query | No | `{"type": "string", "enum": ["all", "note", "collection"], "default": "all"}` |
| `collectionId` | query | No | `{"type": "string", "format": "uuid"}` |
| `archived` | query | No | `{"type": "boolean", "default": false}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`SearchPage`](#schema-searchpage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py searchResources --set query=REPLACE_ME
```

## HEAD `/api/v1/search`

Operation: `searchResourcesHead`. Same status and headers as GET, no body.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `q` | query | Yes | `{"type": "string", "minLength": 1, "maxLength": 256}` |
| `favorite` | query | No | `{"type": "boolean"}` |
| `pinned` | query | No | `{"type": "boolean"}` |
| `sort` | query | No | `{"type": "string", "enum": ["id", "name", "updated", "relevance"], "default": "relevance"}` |
| `cursor` | query | No | `{"type": "string", "maxLength": 4096}` |
| `tagId` | query | No | `{"type": "string", "format": "uuid"}` |
| `type` | query | No | `{"type": "string", "enum": ["all", "note", "collection"], "default": "all"}` |
| `collectionId` | query | No | `{"type": "string", "format": "uuid"}` |
| `archived` | query | No | `{"type": "boolean", "default": false}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py searchResourcesHead --set query=REPLACE_ME
```

## GET `/api/v1/notes/{id}/attachments`

Operation: `listAttachments`. Ready attachments for readable note.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`AttachmentPage`](#schema-attachmentpage) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listAttachments --set noteId=REPLACE_ME
```

## HEAD `/api/v1/notes/{id}/attachments`

Operation: `listAttachmentsHead`. Ready attachments for readable note.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `after` | query | No | `{"type": "string", "format": "uuid"}` |
| `limit` | query | No | `{"type": "integer", "minimum": 1, "maximum": 100, "default": 50}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py listAttachmentsHead --set noteId=REPLACE_ME
```

## POST `/api/v1/notes/{id}/attachments`

Operation: `uploadAttachment`. Stream one file; note edit and current expectedVersion required. Publish increments note version.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `expectedVersion` | query | Yes | `{"type": "integer", "minimum": 1}` |

Request body: multipart/form-data with one file field named `file`. Choose a local file in the client.

| Status | Meaning | Response schema |
|---|---|---|
| 201 | Success | [`AttachmentCreated`](#schema-attachmentcreated) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 408 | Upload deadline | [`Error`](#schema-error) (application/json) |
| 409 | Stale note version | [`Error`](#schema-error) (application/json) |
| 413 | File/body or logical quota limit | [`Error`](#schema-error) (application/json) |
| 422 | Invalid or referenced attachment | [`Error`](#schema-error) (application/json) |
| 429 | Upload concurrency limit | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py uploadAttachment --set expectedVersion=REPLACE_ME --set filePath=REPLACE_ME --set noteId=REPLACE_ME --allow-write
```

## GET `/api/v1/attachments/{id}`

Operation: `getAttachment`. Current note read or authorized historical reference.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | [`Attachment`](#schema-attachment) (application/json) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getAttachment --set attachmentId=REPLACE_ME
```

## HEAD `/api/v1/attachments/{id}`

Operation: `getAttachmentHead`. Current note read or authorized historical reference.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getAttachmentHead --set attachmentId=REPLACE_ME
```

## DELETE `/api/v1/attachments/{id}`

Operation: `deleteAttachment`. Edit and current note version required. Current content references prevent deletion; historical references retain bytes.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |
| `expectedVersion` | query | Yes | `{"type": "integer", "minimum": 1}` |

| Status | Meaning | Response schema |
|---|---|---|
| 204 | Success | No body |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 409 | Stale note version | [`Error`](#schema-error) (application/json) |
| 422 | Invalid or referenced attachment | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py deleteAttachment --set attachmentId=REPLACE_ME --set expectedVersion=REPLACE_ME --allow-write
```

## GET `/api/v1/attachments/{id}/content`

Operation: `downloadAttachment`. Verified immutable file bytes; always attachment disposition.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | `{"type": "string", "format": "binary"}` (application/octet-stream) |
| 400 | Invalid input | [`Error`](#schema-error) (application/json) |
| 401 | Invalid or missing access token | [`Error`](#schema-error) (application/json) |
| 403 | Insufficient scope, disabled identity or forbidden operation | [`Error`](#schema-error) (application/json) |
| 404 | Resource inaccessible or invitation invalid | [`Error`](#schema-error) (application/json) |
| 503 | Dependency unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py downloadAttachment --set attachmentId=REPLACE_ME
```

## HEAD `/api/v1/attachments/{id}/content`

Operation: `downloadAttachmentHead`. Verified immutable file bytes; always attachment disposition.

Authentication: Rauthy bearer access token.

| Input | Location | Required | Schema |
|---|---|---|---|
| `id` | path | Yes | `{"type": "string", "format": "uuid"}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Success | No body |
| 400 | Invalid input | No body |
| 401 | Invalid or missing access token | No body |
| 403 | Insufficient scope, disabled identity or forbidden operation | No body |
| 404 | Resource inaccessible or invitation invalid | No body |
| 503 | Dependency unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py downloadAttachmentHead --set attachmentId=REPLACE_ME
```

## GET `/openapi.json`

Operation: `getOpenApi`. Embedded OpenAPI document, available only when NOTES_DOCS_ENABLED=true.

Authentication: None.

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Documentation resource | `{"type": "object"}` (application/json) |
| 404 | Documentation disabled or asset not found | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getOpenApi
```

## HEAD `/openapi.json`

Operation: `getOpenApiHead`. Embedded OpenAPI document, available only when NOTES_DOCS_ENABLED=true. HEAD returns no body.

Authentication: None.

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Documentation resource | No body |
| 404 | Documentation disabled or asset not found | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getOpenApiHead
```

## GET `/docs`

Operation: `getDocs`. Interactive Swagger UI, opt-in only.

Authentication: None.

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Documentation resource | `{"type": "string"}` (text/html) |
| 404 | Documentation disabled or asset not found | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getDocs
```

## HEAD `/docs`

Operation: `getDocsHead`. Interactive Swagger UI, opt-in only. HEAD returns no body.

Authentication: None.

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Documentation resource | No body |
| 404 | Documentation disabled or asset not found | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getDocsHead
```

## GET `/docs/`

Operation: `getDocsSlash`. Interactive Swagger UI, opt-in only.

Authentication: None.

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Documentation resource | `{"type": "string"}` (text/html) |
| 404 | Documentation disabled or asset not found | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getDocsSlash
```

## HEAD `/docs/`

Operation: `getDocsSlashHead`. Interactive Swagger UI, opt-in only. HEAD returns no body.

Authentication: None.

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Documentation resource | No body |
| 404 | Documentation disabled or asset not found | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getDocsSlashHead
```

## GET `/docs/{asset}`

Operation: `getDocsAsset`. Allowlisted local Swagger UI assets, opt-in only.

Authentication: None.

| Input | Location | Required | Schema |
|---|---|---|---|
| `asset` | path | Yes | `{"type": "string", "enum": ["init.js", "swagger-ui.css", "swagger-ui-bundle.js"]}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Documentation resource | `{"type": "string"}` (application/javascript); `{"type": "string"}` (text/css) |
| 404 | Documentation disabled or asset not found | [`Error`](#schema-error) (application/json) |
| 503 | Embedded asset unavailable | [`Error`](#schema-error) (application/json) |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getDocsAsset --set asset=REPLACE_ME
```

## HEAD `/docs/{asset}`

Operation: `getDocsAssetHead`. Allowlisted local Swagger UI assets, opt-in only. HEAD returns no body.

Authentication: None.

| Input | Location | Required | Schema |
|---|---|---|---|
| `asset` | path | Yes | `{"type": "string", "enum": ["init.js", "swagger-ui.css", "swagger-ui-bundle.js"]}` |

| Status | Meaning | Response schema |
|---|---|---|
| 200 | Documentation resource | No body |
| 404 | Documentation disabled or asset not found | No body |
| 503 | Embedded asset unavailable | No body |

Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):

```sh
python3 scripts/api-example.py getDocsAssetHead --set asset=REPLACE_ME
```

## Schema catalog

The full JSON Schemas below use local `#/components/schemas/...` references in the OpenAPI file. Rich-text semantic limits are additionally documented in NOTES.md.

<a id="schema-attachment"></a>
### Attachment

```json
{
  "type": "object",
  "required": [
    "id",
    "noteId",
    "name",
    "bytes",
    "sha256",
    "contentType",
    "createdAt"
  ],
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "noteId": {
      "type": "string",
      "format": "uuid"
    },
    "name": {
      "type": "string",
      "minLength": 1,
      "maxLength": 255
    },
    "bytes": {
      "type": "integer",
      "minimum": 0,
      "maximum": 26214400
    },
    "sha256": {
      "type": "string",
      "pattern": "^[0-9a-f]{64}$"
    },
    "contentType": {
      "type": "string",
      "const": "application/octet-stream"
    },
    "createdAt": {
      "type": "string",
      "format": "date-time"
    }
  }
}
```

<a id="schema-attachmentcreated"></a>
### AttachmentCreated

```json
{
  "allOf": [
    {
      "$ref": "#/components/schemas/Attachment"
    },
    {
      "type": "object",
      "required": [
        "noteVersion"
      ],
      "properties": {
        "noteVersion": {
          "type": "integer",
          "minimum": 1
        }
      }
    }
  ]
}
```

<a id="schema-attachmentpage"></a>
### AttachmentPage

```json
{
  "type": "object",
  "required": [
    "items",
    "nextAfter"
  ],
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/Attachment"
      }
    },
    "nextAfter": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    }
  }
}
```

<a id="schema-collection"></a>
### Collection

```json
{
  "type": "object",
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "ownerId": {
      "type": "string",
      "format": "uuid"
    },
    "createdBy": {
      "type": "string",
      "format": "uuid"
    },
    "parentId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "version": {
      "type": "integer",
      "minimum": 1
    },
    "archivedAt": {
      "type": [
        "string",
        "null"
      ],
      "format": "date-time"
    },
    "effectivelyArchived": {
      "type": "boolean"
    },
    "createdAt": {
      "type": "string",
      "format": "date-time"
    },
    "updatedAt": {
      "type": "string",
      "format": "date-time"
    },
    "permissions": {
      "type": "integer",
      "minimum": 1,
      "maximum": 1023,
      "description": "Effective permission bitmask; does not imply delegation authority."
    },
    "name": {
      "type": "string",
      "minLength": 1,
      "maxLength": 512
    },
    "description": {
      "type": "string",
      "maxLength": 8192
    }
  },
  "required": [
    "id",
    "ownerId",
    "createdBy",
    "parentId",
    "version",
    "archivedAt",
    "effectivelyArchived",
    "createdAt",
    "updatedAt",
    "permissions",
    "name",
    "description"
  ],
  "additionalProperties": false
}
```

<a id="schema-collectioncreate"></a>
### CollectionCreate

```json
{
  "type": "object",
  "properties": {
    "name": {
      "type": "string",
      "minLength": 1,
      "maxLength": 512
    },
    "description": {
      "type": "string",
      "maxLength": 8192
    },
    "parentId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "acceptInheritedAccess": {
      "type": "boolean",
      "default": false
    }
  },
  "required": [
    "name"
  ],
  "additionalProperties": false
}
```

<a id="schema-collectionduplicate"></a>
### CollectionDuplicate

```json
{
  "type": "object",
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    },
    "destinationParentId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "confirmExposure": {
      "type": "boolean",
      "default": false
    }
  },
  "required": [
    "expectedVersion"
  ],
  "additionalProperties": false
}
```

<a id="schema-collectionmove"></a>
### CollectionMove

```json
{
  "type": "object",
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    },
    "parentId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "confirmExposure": {
      "type": "boolean",
      "default": false
    }
  },
  "required": [
    "expectedVersion",
    "parentId"
  ],
  "additionalProperties": false
}
```

<a id="schema-collectionnotesummary"></a>
### CollectionNoteSummary

```json
{
  "type": "object",
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "ownerId": {
      "type": "string",
      "format": "uuid"
    },
    "createdBy": {
      "type": "string",
      "format": "uuid"
    },
    "parentId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "version": {
      "type": "integer",
      "minimum": 1
    },
    "archivedAt": {
      "type": [
        "string",
        "null"
      ],
      "format": "date-time"
    },
    "effectivelyArchived": {
      "type": "boolean"
    },
    "createdAt": {
      "type": "string",
      "format": "date-time"
    },
    "updatedAt": {
      "type": "string",
      "format": "date-time"
    },
    "permissions": {
      "type": "integer",
      "minimum": 1,
      "maximum": 1023,
      "description": "Effective permission bitmask; does not imply delegation authority."
    },
    "title": {
      "type": "string",
      "minLength": 1,
      "maxLength": 512
    },
    "contentFormat": {
      "type": "string",
      "enum": [
        "plain_text",
        "markdown",
        "rich_text"
      ]
    },
    "contentSchemaVersion": {
      "type": "integer",
      "minimum": 1
    }
  },
  "required": [
    "id",
    "ownerId",
    "createdBy",
    "parentId",
    "version",
    "archivedAt",
    "effectivelyArchived",
    "createdAt",
    "updatedAt",
    "permissions",
    "title",
    "contentFormat",
    "contentSchemaVersion"
  ],
  "additionalProperties": false
}
```

<a id="schema-collectionnotesummarypage"></a>
### CollectionNoteSummaryPage

```json
{
  "type": "object",
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/CollectionNoteSummary"
      }
    },
    "nextAfter": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "nextCursor": {
      "type": [
        "string",
        "null"
      ],
      "maxLength": 4096
    }
  },
  "required": [
    "items",
    "nextAfter",
    "nextCursor"
  ],
  "additionalProperties": false
}
```

<a id="schema-collectionpage"></a>
### CollectionPage

```json
{
  "type": "object",
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/Collection"
      }
    },
    "nextAfter": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "nextCursor": {
      "type": [
        "string",
        "null"
      ],
      "maxLength": 4096
    }
  },
  "required": [
    "items",
    "nextAfter",
    "nextCursor"
  ],
  "additionalProperties": false
}
```

<a id="schema-collectionrestore"></a>
### CollectionRestore

```json
{
  "type": "object",
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    },
    "confirmExposure": {
      "type": "boolean",
      "default": false
    }
  },
  "required": [
    "expectedVersion"
  ],
  "additionalProperties": false
}
```

<a id="schema-collectionsearchresult"></a>
### CollectionSearchResult

```json
{
  "type": "object",
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "ownerId": {
      "type": "string",
      "format": "uuid"
    },
    "createdBy": {
      "type": "string",
      "format": "uuid"
    },
    "parentId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "version": {
      "type": "integer",
      "minimum": 1
    },
    "archivedAt": {
      "type": [
        "string",
        "null"
      ],
      "format": "date-time"
    },
    "effectivelyArchived": {
      "type": "boolean"
    },
    "createdAt": {
      "type": "string",
      "format": "date-time"
    },
    "updatedAt": {
      "type": "string",
      "format": "date-time"
    },
    "permissions": {
      "type": "integer",
      "minimum": 1,
      "maximum": 1023,
      "description": "Effective permission bitmask; does not imply delegation authority."
    },
    "name": {
      "type": "string",
      "minLength": 1,
      "maxLength": 512
    },
    "description": {
      "type": "string",
      "maxLength": 8192
    },
    "kind": {
      "type": "string",
      "const": "collection"
    },
    "score": {
      "type": "number",
      "minimum": 0
    }
  },
  "required": [
    "id",
    "ownerId",
    "createdBy",
    "parentId",
    "version",
    "archivedAt",
    "effectivelyArchived",
    "createdAt",
    "updatedAt",
    "permissions",
    "name",
    "description",
    "kind",
    "score"
  ],
  "additionalProperties": false
}
```

<a id="schema-collectionupdate"></a>
### CollectionUpdate

```json
{
  "type": "object",
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    },
    "name": {
      "type": "string",
      "minLength": 1,
      "maxLength": 512
    },
    "description": {
      "type": "string",
      "maxLength": 8192
    }
  },
  "required": [
    "expectedVersion"
  ],
  "additionalProperties": false,
  "anyOf": [
    {
      "required": [
        "name"
      ]
    },
    {
      "required": [
        "description"
      ]
    }
  ]
}
```

<a id="schema-directorypage"></a>
### DirectoryPage

```json
{
  "type": "object",
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/DirectoryUser"
      }
    },
    "nextAfter": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    }
  },
  "required": [
    "items",
    "nextAfter"
  ],
  "additionalProperties": false
}
```

<a id="schema-directoryuser"></a>
### DirectoryUser

```json
{
  "type": "object",
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "displayName": {
      "type": [
        "string",
        "null"
      ]
    }
  },
  "required": [
    "id",
    "displayName"
  ],
  "additionalProperties": false
}
```

<a id="schema-error"></a>
### Error

```json
{
  "type": "object",
  "properties": {
    "error": {
      "type": "object",
      "properties": {
        "code": {
          "type": "string"
        },
        "message": {
          "type": "string"
        },
        "requestId": {
          "type": "string",
          "format": "uuid"
        },
        "expectedVersion": {
          "type": "integer",
          "minimum": 1
        },
        "currentVersion": {
          "type": "integer",
          "minimum": 1
        }
      },
      "required": [
        "code",
        "message",
        "requestId"
      ],
      "additionalProperties": false
    }
  },
  "required": [
    "error"
  ],
  "additionalProperties": false
}
```

<a id="schema-expectedversion"></a>
### ExpectedVersion

```json
{
  "type": "object",
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    }
  },
  "required": [
    "expectedVersion"
  ],
  "additionalProperties": false
}
```

<a id="schema-incomingshare"></a>
### IncomingShare

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "resourceId": {
      "type": "string",
      "format": "uuid"
    },
    "resourceType": {
      "type": "string",
      "enum": [
        "note",
        "collection"
      ]
    },
    "sharedBy": {
      "type": "string",
      "format": "uuid"
    },
    "version": {
      "type": "integer",
      "minimum": 1
    },
    "revokedAt": {
      "type": [
        "string",
        "null"
      ],
      "format": "date-time"
    },
    "createdAt": {
      "type": "string",
      "format": "date-time"
    },
    "updatedAt": {
      "type": "string",
      "format": "date-time"
    },
    "shareId": {
      "type": "string",
      "format": "uuid"
    },
    "grantId": {
      "type": "string",
      "format": "uuid"
    },
    "permissions": {
      "$ref": "#/components/schemas/SharePermissions"
    },
    "effectivePermissions": {
      "$ref": "#/components/schemas/SharePermissions"
    }
  },
  "required": [
    "id",
    "resourceId",
    "resourceType",
    "sharedBy",
    "version",
    "revokedAt",
    "createdAt",
    "updatedAt",
    "shareId",
    "grantId",
    "permissions",
    "effectivePermissions"
  ],
  "description": "id is the recipient grant UUID, equal to grantId; shareId identifies its configuration. No other recipients are exposed."
}
```

<a id="schema-incomingsharepage"></a>
### IncomingSharePage

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/IncomingShare"
      },
      "minItems": 0,
      "maxItems": 100
    },
    "nextAfter": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    }
  },
  "required": [
    "items",
    "nextAfter"
  ]
}
```

<a id="schema-invitation"></a>
### Invitation

```json
{
  "type": "object",
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "teamId": {
      "type": "string",
      "format": "uuid"
    },
    "targetUserId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "email": {
      "type": [
        "string",
        "null"
      ]
    },
    "role": {
      "type": "string",
      "enum": [
        "admin",
        "member"
      ]
    },
    "expiresAt": {
      "type": "string",
      "format": "date-time"
    },
    "createdBy": {
      "type": "string",
      "format": "uuid"
    },
    "usedAt": {
      "type": [
        "string",
        "null"
      ],
      "format": "date-time"
    },
    "revokedAt": {
      "type": [
        "string",
        "null"
      ],
      "format": "date-time"
    }
  },
  "required": [
    "id",
    "teamId",
    "targetUserId",
    "email",
    "role",
    "expiresAt",
    "createdBy",
    "usedAt",
    "revokedAt"
  ],
  "additionalProperties": false
}
```

<a id="schema-invitationaccept"></a>
### InvitationAccept

```json
{
  "type": "object",
  "properties": {
    "token": {
      "type": "string",
      "pattern": "^[a-f0-9]{64}$"
    }
  },
  "required": [
    "token"
  ],
  "additionalProperties": false
}
```

<a id="schema-invitationcreate"></a>
### InvitationCreate

```json
{
  "type": "object",
  "properties": {
    "targetUserId": {
      "type": "string",
      "format": "uuid"
    },
    "email": {
      "type": "string",
      "maxLength": 320
    },
    "role": {
      "type": "string",
      "enum": [
        "admin",
        "member"
      ]
    },
    "expiresInSeconds": {
      "type": "integer",
      "minimum": 60,
      "maximum": 604800,
      "default": 86400
    }
  },
  "required": [
    "role"
  ],
  "additionalProperties": false,
  "oneOf": [
    {
      "required": [
        "targetUserId"
      ],
      "not": {
        "required": [
          "email"
        ]
      }
    },
    {
      "required": [
        "email"
      ],
      "not": {
        "required": [
          "targetUserId"
        ]
      }
    }
  ]
}
```

<a id="schema-invitationcreated"></a>
### InvitationCreated

```json
{
  "type": "object",
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "teamId": {
      "type": "string",
      "format": "uuid"
    },
    "targetUserId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "email": {
      "type": [
        "string",
        "null"
      ]
    },
    "role": {
      "type": "string",
      "enum": [
        "admin",
        "member"
      ]
    },
    "expiresAt": {
      "type": "string",
      "format": "date-time"
    },
    "token": {
      "type": "string",
      "pattern": "^[a-f0-9]{64}$"
    }
  },
  "required": [
    "id",
    "teamId",
    "targetUserId",
    "email",
    "role",
    "expiresAt",
    "token"
  ],
  "additionalProperties": false
}
```

<a id="schema-invitationpage"></a>
### InvitationPage

```json
{
  "type": "object",
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/Invitation"
      }
    },
    "nextAfter": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    }
  },
  "required": [
    "items",
    "nextAfter"
  ],
  "additionalProperties": false
}
```

<a id="schema-member"></a>
### Member

```json
{
  "type": "object",
  "properties": {
    "userId": {
      "type": "string",
      "format": "uuid"
    },
    "displayName": {
      "type": [
        "string",
        "null"
      ]
    },
    "role": {
      "type": "string",
      "enum": [
        "owner",
        "admin",
        "member"
      ]
    },
    "enabled": {
      "type": "boolean"
    }
  },
  "required": [
    "userId",
    "displayName",
    "role",
    "enabled"
  ],
  "additionalProperties": false
}
```

<a id="schema-memberpage"></a>
### MemberPage

```json
{
  "type": "object",
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/Member"
      }
    },
    "nextAfter": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    }
  },
  "required": [
    "items",
    "nextAfter"
  ],
  "additionalProperties": false
}
```

<a id="schema-note"></a>
### Note

```json
{
  "type": "object",
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "ownerId": {
      "type": "string",
      "format": "uuid"
    },
    "createdBy": {
      "type": "string",
      "format": "uuid"
    },
    "parentId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "version": {
      "type": "integer",
      "minimum": 1
    },
    "archivedAt": {
      "type": [
        "string",
        "null"
      ],
      "format": "date-time"
    },
    "effectivelyArchived": {
      "type": "boolean"
    },
    "createdAt": {
      "type": "string",
      "format": "date-time"
    },
    "updatedAt": {
      "type": "string",
      "format": "date-time"
    },
    "permissions": {
      "type": "integer",
      "minimum": 1,
      "maximum": 127,
      "description": "Effective permission bitmask; does not imply delegation authority."
    },
    "title": {
      "type": "string",
      "minLength": 1,
      "maxLength": 512
    },
    "contentFormat": {
      "type": "string",
      "enum": [
        "plain_text",
        "markdown",
        "rich_text"
      ]
    },
    "contentSchemaVersion": {
      "type": "integer",
      "minimum": 1
    },
    "content": {
      "type": "object",
      "description": "Format-specific JSONB document. See docs/NOTES.md for the restricted v1 schema and limits."
    }
  },
  "required": [
    "id",
    "ownerId",
    "createdBy",
    "parentId",
    "version",
    "archivedAt",
    "effectivelyArchived",
    "createdAt",
    "updatedAt",
    "permissions",
    "title",
    "contentFormat",
    "contentSchemaVersion",
    "content"
  ],
  "additionalProperties": false
}
```

<a id="schema-notecreate"></a>
### NoteCreate

```json
{
  "type": "object",
  "properties": {
    "title": {
      "type": "string",
      "minLength": 1,
      "maxLength": 512
    },
    "contentFormat": {
      "type": "string",
      "enum": [
        "plain_text",
        "markdown",
        "rich_text"
      ]
    },
    "contentSchemaVersion": {
      "type": "integer",
      "const": 1
    },
    "content": {
      "type": "object",
      "description": "Format-specific JSONB document. See docs/NOTES.md for the restricted v1 schema and limits."
    },
    "collectionId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "acceptInheritedAccess": {
      "type": "boolean",
      "default": false
    }
  },
  "required": [
    "title",
    "contentFormat",
    "contentSchemaVersion",
    "content"
  ],
  "additionalProperties": false
}
```

<a id="schema-noteduplicate"></a>
### NoteDuplicate

```json
{
  "type": "object",
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    },
    "destinationCollectionId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "confirmExposure": {
      "type": "boolean",
      "default": false
    }
  },
  "required": [
    "expectedVersion"
  ],
  "additionalProperties": false
}
```

<a id="schema-notemove"></a>
### NoteMove

```json
{
  "type": "object",
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    },
    "collectionId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "confirmExposure": {
      "type": "boolean",
      "default": false
    }
  },
  "required": [
    "expectedVersion",
    "collectionId"
  ],
  "additionalProperties": false
}
```

<a id="schema-notepage"></a>
### NotePage

```json
{
  "type": "object",
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/CollectionNoteSummary"
      }
    },
    "nextAfter": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "nextCursor": {
      "type": [
        "string",
        "null"
      ],
      "maxLength": 4096
    }
  },
  "required": [
    "items",
    "nextAfter",
    "nextCursor"
  ],
  "additionalProperties": false
}
```

<a id="schema-noterestore"></a>
### NoteRestore

```json
{
  "type": "object",
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    },
    "confirmExposure": {
      "type": "boolean",
      "default": false
    }
  },
  "required": [
    "expectedVersion"
  ],
  "additionalProperties": false
}
```

<a id="schema-notesearchresult"></a>
### NoteSearchResult

```json
{
  "type": "object",
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "ownerId": {
      "type": "string",
      "format": "uuid"
    },
    "createdBy": {
      "type": "string",
      "format": "uuid"
    },
    "parentId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "version": {
      "type": "integer",
      "minimum": 1
    },
    "archivedAt": {
      "type": [
        "string",
        "null"
      ],
      "format": "date-time"
    },
    "effectivelyArchived": {
      "type": "boolean"
    },
    "createdAt": {
      "type": "string",
      "format": "date-time"
    },
    "updatedAt": {
      "type": "string",
      "format": "date-time"
    },
    "permissions": {
      "type": "integer",
      "minimum": 1,
      "maximum": 1023,
      "description": "Effective permission bitmask; does not imply delegation authority."
    },
    "title": {
      "type": "string",
      "minLength": 1,
      "maxLength": 512
    },
    "contentFormat": {
      "type": "string",
      "enum": [
        "plain_text",
        "markdown",
        "rich_text"
      ]
    },
    "contentSchemaVersion": {
      "type": "integer",
      "minimum": 1
    },
    "kind": {
      "type": "string",
      "const": "note"
    },
    "score": {
      "type": "number",
      "minimum": 0
    }
  },
  "required": [
    "id",
    "ownerId",
    "createdBy",
    "parentId",
    "version",
    "archivedAt",
    "effectivelyArchived",
    "createdAt",
    "updatedAt",
    "permissions",
    "title",
    "contentFormat",
    "contentSchemaVersion",
    "kind",
    "score"
  ],
  "additionalProperties": false
}
```

<a id="schema-noteupdate"></a>
### NoteUpdate

```json
{
  "type": "object",
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    },
    "title": {
      "type": "string",
      "minLength": 1,
      "maxLength": 512
    },
    "contentFormat": {
      "type": "string",
      "enum": [
        "plain_text",
        "markdown",
        "rich_text"
      ]
    },
    "contentSchemaVersion": {
      "type": "integer",
      "const": 1
    },
    "content": {
      "type": "object",
      "description": "Format-specific JSONB document. See docs/NOTES.md for the restricted v1 schema and limits."
    }
  },
  "required": [
    "expectedVersion"
  ],
  "additionalProperties": false,
  "anyOf": [
    {
      "required": [
        "title"
      ],
      "not": {
        "anyOf": [
          {
            "required": [
              "content"
            ]
          },
          {
            "required": [
              "contentFormat"
            ]
          },
          {
            "required": [
              "contentSchemaVersion"
            ]
          }
        ]
      }
    },
    {
      "required": [
        "contentFormat",
        "contentSchemaVersion",
        "content"
      ]
    }
  ]
}
```

<a id="schema-ownershiptransfer"></a>
### OwnershipTransfer

```json
{
  "type": "object",
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    },
    "userId": {
      "type": "string",
      "format": "uuid"
    }
  },
  "required": [
    "expectedVersion",
    "userId"
  ],
  "additionalProperties": false
}
```

<a id="schema-profile"></a>
### Profile

```json
{
  "type": "object",
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "displayName": {
      "type": [
        "string",
        "null"
      ]
    },
    "preferences": {
      "type": "object"
    },
    "version": {
      "type": "integer",
      "minimum": 1
    },
    "verifiedEmail": {
      "type": [
        "string",
        "null"
      ]
    }
  },
  "required": [
    "id",
    "displayName",
    "preferences",
    "version",
    "verifiedEmail"
  ],
  "additionalProperties": false
}
```

<a id="schema-profileupdate"></a>
### ProfileUpdate

```json
{
  "type": "object",
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    },
    "displayName": {
      "type": "string",
      "maxLength": 512
    },
    "preferences": {
      "type": "object",
      "description": "Replacement object, max 16 KiB serialized"
    }
  },
  "required": [
    "expectedVersion"
  ],
  "additionalProperties": false,
  "anyOf": [
    {
      "required": [
        "displayName"
      ]
    },
    {
      "required": [
        "preferences"
      ]
    }
  ]
}
```

<a id="schema-resourcepreference"></a>
### ResourcePreference

```json
{
  "type": "object",
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "kind": {
      "type": "string",
      "enum": [
        "note",
        "collection"
      ]
    },
    "name": {
      "type": "string"
    },
    "favorite": {
      "type": "boolean"
    },
    "pinned": {
      "type": "boolean"
    },
    "version": {
      "type": "integer",
      "minimum": 1
    }
  },
  "required": [
    "id",
    "kind",
    "name",
    "favorite",
    "pinned",
    "version"
  ],
  "additionalProperties": false
}
```

<a id="schema-resourcepreferencepage"></a>
### ResourcePreferencePage

```json
{
  "type": "object",
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/ResourcePreference"
      }
    },
    "nextAfter": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    }
  },
  "required": [
    "items",
    "nextAfter"
  ],
  "additionalProperties": false
}
```

<a id="schema-revision"></a>
### Revision

```json
{
  "type": "object",
  "properties": {
    "noteId": {
      "type": "string",
      "format": "uuid"
    },
    "version": {
      "type": "integer",
      "minimum": 1
    },
    "title": {
      "type": "string",
      "minLength": 1,
      "maxLength": 512
    },
    "contentFormat": {
      "type": "string",
      "enum": [
        "plain_text",
        "markdown",
        "rich_text"
      ]
    },
    "contentSchemaVersion": {
      "type": "integer",
      "minimum": 1
    },
    "authorId": {
      "type": "string",
      "format": "uuid"
    },
    "createdAt": {
      "type": "string",
      "format": "date-time"
    },
    "restoredFromVersion": {
      "type": [
        "integer",
        "null"
      ],
      "minimum": 1
    },
    "content": {
      "type": "object"
    }
  },
  "required": [
    "noteId",
    "version",
    "title",
    "contentFormat",
    "contentSchemaVersion",
    "authorId",
    "createdAt",
    "restoredFromVersion",
    "content"
  ],
  "additionalProperties": false
}
```

<a id="schema-revisioncomparison"></a>
### RevisionComparison

```json
{
  "type": "object",
  "properties": {
    "from": {
      "$ref": "#/components/schemas/Revision"
    },
    "to": {
      "$ref": "#/components/schemas/Revision"
    },
    "changedFields": {
      "type": "array",
      "uniqueItems": true,
      "items": {
        "type": "string",
        "enum": [
          "title",
          "contentFormat",
          "contentSchemaVersion",
          "content"
        ]
      }
    }
  },
  "required": [
    "from",
    "to",
    "changedFields"
  ],
  "additionalProperties": false
}
```

<a id="schema-revisionpage"></a>
### RevisionPage

```json
{
  "type": "object",
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/RevisionSummary"
      }
    },
    "nextAfter": {
      "type": [
        "integer",
        "null"
      ],
      "minimum": 1
    },
    "currentVersion": {
      "type": "integer",
      "minimum": 1
    }
  },
  "required": [
    "items",
    "nextAfter",
    "currentVersion"
  ],
  "additionalProperties": false
}
```

<a id="schema-revisionsummary"></a>
### RevisionSummary

```json
{
  "type": "object",
  "properties": {
    "noteId": {
      "type": "string",
      "format": "uuid"
    },
    "version": {
      "type": "integer",
      "minimum": 1
    },
    "title": {
      "type": "string",
      "minLength": 1,
      "maxLength": 512
    },
    "contentFormat": {
      "type": "string",
      "enum": [
        "plain_text",
        "markdown",
        "rich_text"
      ]
    },
    "contentSchemaVersion": {
      "type": "integer",
      "minimum": 1
    },
    "authorId": {
      "type": "string",
      "format": "uuid"
    },
    "createdAt": {
      "type": "string",
      "format": "date-time"
    },
    "restoredFromVersion": {
      "type": [
        "integer",
        "null"
      ],
      "minimum": 1
    }
  },
  "required": [
    "noteId",
    "version",
    "title",
    "contentFormat",
    "contentSchemaVersion",
    "authorId",
    "createdAt",
    "restoredFromVersion"
  ],
  "additionalProperties": false
}
```

<a id="schema-roleupdate"></a>
### RoleUpdate

```json
{
  "type": "object",
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    },
    "role": {
      "type": "string",
      "enum": [
        "admin",
        "member"
      ]
    }
  },
  "required": [
    "expectedVersion",
    "role"
  ],
  "additionalProperties": false
}
```

<a id="schema-searchpage"></a>
### SearchPage

```json
{
  "type": "object",
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "oneOf": [
          {
            "$ref": "#/components/schemas/NoteSearchResult"
          },
          {
            "$ref": "#/components/schemas/CollectionSearchResult"
          }
        ]
      }
    },
    "nextAfter": {
      "type": "null"
    },
    "nextCursor": {
      "type": [
        "string",
        "null"
      ],
      "maxLength": 4096
    }
  },
  "required": [
    "items",
    "nextAfter",
    "nextCursor"
  ],
  "additionalProperties": false
}
```

<a id="schema-shareadd"></a>
### ShareAdd

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    },
    "recipients": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/ShareRecipientInput"
      },
      "minItems": 1,
      "maxItems": 100
    }
  },
  "required": [
    "expectedVersion",
    "recipients"
  ]
}
```

<a id="schema-shareauditevent"></a>
### ShareAuditEvent

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "actorId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "action": {
      "type": "string"
    },
    "metadata": {
      "type": "object"
    },
    "createdAt": {
      "type": "string",
      "format": "date-time"
    },
    "requestId": {
      "type": "string",
      "format": "uuid"
    }
  },
  "required": [
    "id",
    "actorId",
    "action",
    "metadata",
    "createdAt",
    "requestId"
  ]
}
```

<a id="schema-shareauditpage"></a>
### ShareAuditPage

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/ShareAuditEvent"
      },
      "minItems": 0,
      "maxItems": 100
    },
    "nextAfter": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    }
  },
  "required": [
    "items",
    "nextAfter"
  ]
}
```

<a id="schema-sharecreate"></a>
### ShareCreate

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "recipients": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/ShareRecipientInput"
      },
      "minItems": 1,
      "maxItems": 100
    }
  },
  "required": [
    "recipients"
  ]
}
```

<a id="schema-sharedetail"></a>
### ShareDetail

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "resourceId": {
      "type": "string",
      "format": "uuid"
    },
    "resourceType": {
      "type": "string",
      "enum": [
        "note",
        "collection"
      ]
    },
    "sharedBy": {
      "type": "string",
      "format": "uuid"
    },
    "version": {
      "type": "integer",
      "minimum": 1
    },
    "revokedAt": {
      "type": [
        "string",
        "null"
      ],
      "format": "date-time"
    },
    "createdAt": {
      "type": "string",
      "format": "date-time"
    },
    "updatedAt": {
      "type": "string",
      "format": "date-time"
    },
    "recipients": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/ShareRecipient"
      },
      "minItems": 0,
      "maxItems": 100
    }
  },
  "required": [
    "id",
    "resourceId",
    "resourceType",
    "sharedBy",
    "version",
    "revokedAt",
    "createdAt",
    "updatedAt",
    "recipients"
  ]
}
```

<a id="schema-shareedit"></a>
### ShareEdit

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    },
    "permissions": {
      "$ref": "#/components/schemas/SharePermissionsInput"
    }
  },
  "required": [
    "expectedVersion",
    "permissions"
  ]
}
```

<a id="schema-sharepage"></a>
### SharePage

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/ShareSummary"
      },
      "minItems": 0,
      "maxItems": 100
    },
    "nextAfter": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    }
  },
  "required": [
    "items",
    "nextAfter"
  ]
}
```

<a id="schema-sharepermissions"></a>
### SharePermissions

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "read": {
      "type": "boolean"
    },
    "edit": {
      "type": "boolean"
    },
    "readHistory": {
      "type": "boolean"
    },
    "share": {
      "type": "boolean"
    },
    "delegateSharing": {
      "type": "boolean"
    },
    "duplicate": {
      "type": "boolean"
    },
    "export": {
      "type": "boolean"
    },
    "createChildren": {
      "type": "boolean"
    },
    "deleteChildren": {
      "type": "boolean"
    },
    "moveChildren": {
      "type": "boolean"
    }
  },
  "required": [
    "read",
    "edit",
    "readHistory",
    "share",
    "delegateSharing",
    "duplicate",
    "export",
    "createChildren",
    "deleteChildren",
    "moveChildren"
  ]
}
```

<a id="schema-sharepermissionsinput"></a>
### SharePermissionsInput

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "read": {
      "type": "boolean",
      "default": true,
      "const": true
    },
    "edit": {
      "type": "boolean",
      "default": false
    },
    "readHistory": {
      "type": "boolean",
      "default": false
    },
    "share": {
      "type": "boolean",
      "default": false
    },
    "delegateSharing": {
      "type": "boolean",
      "default": false
    },
    "duplicate": {
      "type": "boolean",
      "default": false
    },
    "export": {
      "type": "boolean",
      "default": false
    },
    "createChildren": {
      "type": "boolean",
      "default": false
    },
    "deleteChildren": {
      "type": "boolean",
      "default": false
    },
    "moveChildren": {
      "type": "boolean",
      "default": false
    }
  },
  "required": [],
  "description": "Omitted read defaults true; other flags default false. delegateSharing requires share; child-operation flags only apply to collections."
}
```

<a id="schema-sharerecipient"></a>
### ShareRecipient

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "grantId": {
      "type": "string",
      "format": "uuid"
    },
    "userId": {
      "type": "string",
      "format": "uuid"
    },
    "sourceGrantId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "permissions": {
      "$ref": "#/components/schemas/SharePermissions"
    }
  },
  "required": [
    "grantId",
    "userId",
    "sourceGrantId",
    "permissions"
  ]
}
```

<a id="schema-sharerecipientinput"></a>
### ShareRecipientInput

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "userId": {
      "type": "string",
      "format": "uuid"
    },
    "sourceGrantId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "permissions": {
      "$ref": "#/components/schemas/SharePermissionsInput"
    }
  },
  "required": [
    "userId"
  ]
}
```

<a id="schema-sharerecipients"></a>
### ShareRecipients

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "version": {
      "type": "integer",
      "minimum": 1
    },
    "recipients": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/ShareRecipient"
      },
      "minItems": 0,
      "maxItems": 100
    }
  },
  "required": [
    "version",
    "recipients"
  ]
}
```

<a id="schema-sharereplace"></a>
### ShareReplace

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    },
    "recipients": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/ShareRecipientInput"
      },
      "minItems": 0,
      "maxItems": 100
    }
  },
  "required": [
    "expectedVersion",
    "recipients"
  ]
}
```

<a id="schema-sharesummary"></a>
### ShareSummary

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "resourceId": {
      "type": "string",
      "format": "uuid"
    },
    "resourceType": {
      "type": "string",
      "enum": [
        "note",
        "collection"
      ]
    },
    "sharedBy": {
      "type": "string",
      "format": "uuid"
    },
    "version": {
      "type": "integer",
      "minimum": 1
    },
    "revokedAt": {
      "type": [
        "string",
        "null"
      ],
      "format": "date-time"
    },
    "createdAt": {
      "type": "string",
      "format": "date-time"
    },
    "updatedAt": {
      "type": "string",
      "format": "date-time"
    }
  },
  "required": [
    "id",
    "resourceId",
    "resourceType",
    "sharedBy",
    "version",
    "revokedAt",
    "createdAt",
    "updatedAt"
  ]
}
```

<a id="schema-tag"></a>
### Tag

```json
{
  "type": "object",
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "label": {
      "type": "string",
      "minLength": 1,
      "maxLength": 128
    }
  },
  "required": [
    "id",
    "label"
  ],
  "additionalProperties": false
}
```

<a id="schema-tagassignment"></a>
### TagAssignment

```json
{
  "type": "object",
  "properties": {
    "tagId": {
      "type": "string",
      "format": "uuid"
    },
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    }
  },
  "required": [
    "tagId",
    "expectedVersion"
  ],
  "additionalProperties": false
}
```

<a id="schema-taglabel"></a>
### TagLabel

```json
{
  "type": "object",
  "properties": {
    "label": {
      "type": "string",
      "minLength": 1,
      "maxLength": 128
    }
  },
  "required": [
    "label"
  ],
  "additionalProperties": false
}
```

<a id="schema-tagpage"></a>
### TagPage

```json
{
  "type": "object",
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/Tag"
      }
    },
    "nextAfter": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    }
  },
  "required": [
    "items",
    "nextAfter"
  ],
  "additionalProperties": false
}
```

<a id="schema-team"></a>
### Team

```json
{
  "type": "object",
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "name": {
      "type": "string"
    },
    "description": {
      "type": "string"
    },
    "ownerId": {
      "type": "string",
      "format": "uuid"
    },
    "version": {
      "type": "integer",
      "minimum": 1
    },
    "role": {
      "type": "string",
      "enum": [
        "owner",
        "admin",
        "member"
      ]
    }
  },
  "required": [
    "id",
    "name",
    "description",
    "ownerId",
    "version",
    "role"
  ],
  "additionalProperties": false
}
```

<a id="schema-teamcreate"></a>
### TeamCreate

```json
{
  "type": "object",
  "properties": {
    "name": {
      "type": "string",
      "minLength": 1,
      "maxLength": 512
    },
    "description": {
      "type": "string",
      "maxLength": 8192
    }
  },
  "required": [
    "name"
  ],
  "additionalProperties": false
}
```

<a id="schema-teampage"></a>
### TeamPage

```json
{
  "type": "object",
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/Team"
      }
    },
    "nextAfter": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    }
  },
  "required": [
    "items",
    "nextAfter"
  ],
  "additionalProperties": false
}
```

<a id="schema-teamupdate"></a>
### TeamUpdate

```json
{
  "type": "object",
  "properties": {
    "expectedVersion": {
      "type": "integer",
      "minimum": 1
    },
    "name": {
      "type": "string",
      "minLength": 1,
      "maxLength": 512
    },
    "description": {
      "type": "string",
      "maxLength": 8192
    }
  },
  "required": [
    "expectedVersion"
  ],
  "additionalProperties": false,
  "anyOf": [
    {
      "required": [
        "name"
      ]
    },
    {
      "required": [
        "description"
      ]
    }
  ]
}
```

<a id="schema-trashresource"></a>
### TrashResource

```json
{
  "type": "object",
  "properties": {
    "id": {
      "type": "string",
      "format": "uuid"
    },
    "kind": {
      "type": "string",
      "enum": [
        "note",
        "collection"
      ]
    },
    "name": {
      "type": "string"
    },
    "parentId": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    },
    "version": {
      "type": "integer",
      "minimum": 1
    },
    "deletedAt": {
      "type": "string",
      "format": "date-time"
    },
    "deletionBatchId": {
      "type": "string",
      "format": "uuid"
    }
  },
  "required": [
    "id",
    "kind",
    "name",
    "parentId",
    "version",
    "deletedAt",
    "deletionBatchId"
  ],
  "additionalProperties": false
}
```

<a id="schema-trashresourcepage"></a>
### TrashResourcePage

```json
{
  "type": "object",
  "properties": {
    "items": {
      "type": "array",
      "items": {
        "$ref": "#/components/schemas/TrashResource"
      }
    },
    "nextAfter": {
      "type": [
        "string",
        "null"
      ],
      "format": "uuid"
    }
  },
  "required": [
    "items",
    "nextAfter"
  ],
  "additionalProperties": false
}
```
