# API clients and interactive documentation (NOTE-13)

**Candidate only.** The complete static contract is [openapi.json](openapi.json), and [API_REFERENCE.md](API_REFERENCE.md) documents all 127 method/path pairs (85 existing primary operations, 34 existing HEAD operations, four new documentation GET operations and four matching HEAD operations). Rauthy account/admin endpoints are not Notes API endpoints. See [IDENTITY.md](IDENTITY.md) for real development account setup, recovery and PKCE. Module documents supply semantic authorization constraints that cannot be expressed by JSON Schema alone. All runtime claims still require live verification.

## Swagger UI

The Rust binary embeds the same OpenAPI file used by clients. Swagger UI assets are provided by pinned `utoipa-swagger-ui` with `vendored` assets at build time; no CDN or remote validator at runtime. The document uses the current origin (`servers: [{"url":"/"}]`), not a hard-coded host. Only allowlisted assets are served. The UI does not persist bearer authorization, disables query-string config overrides and uses a same-origin CSP. These controls do not replace authentication on API routes.

Both the spec and UI are **disabled by default in the binary**. The one-shot development startup enables them unless `--no-docs` is passed. Production always disables them. Enable only on a trusted development network.

```sh
# After normal prerequisites/initialization and lockfile bootstrap in README:
python3 scripts/stand-up.py
curl -fsS http://127.0.0.1:8080/openapi.json -o openapi-local.json
```

Windows PowerShell:

```powershell
python scripts/stand-up.py
curl.exe -fsS http://127.0.0.1:8080/openapi.json -o openapi-local.json
```

Native startup: set the same variable in the API process environment; restart. Browse to `http://127.0.0.1:8080/docs` (also `/docs/`). Click Authorize, paste a short-lived **access token**, not an ID or refresh token. Clear authorization and close the tab after use. Keep browser developer tools and API responses private. The browser UI is a manual tool; it has no automatic login or background token refresh. Mutating requests execute real mutations; use disposable data. Turn the flag off and recreate/restart the API to remove the routes. Test a disabled route returns 404. A healthy documentation page does not prove database/identity readiness.

## Selectable automated API tests

Use [API_TESTING.md](API_TESTING.md) for individual, series and full test-suite execution with failure continuation. The independent test runner is separate from the manual examples and dependent two-user workflow.

## Obtain a token

Run the existing browser/PKCE helper after configuring Rauthy as documented. Use disposable accounts only in HTTP development. Tokens last at most five minutes and may need reacquisition for longer test sessions. Don't paste token values into Git, shell history, client exports, synced environments, shared logs or screenshots. The helper prints the token to stdout; capture it directly:

```sh
export NOTES_ACCESS_TOKEN="$(python3 scripts/oidc-login.py)"
export NOTES_BASE_URL=http://127.0.0.1:8080
python3 scripts/api-example.py getProfile
```

PowerShell:

```powershell
$env:NOTES_ACCESS_TOKEN = python scripts/oidc-login.py
$env:NOTES_BASE_URL = 'http://127.0.0.1:8080'
python scripts/api-example.py getProfile
```

Unset/remove environment variables after the session. All example tokens and IDs in checked-in payloads are placeholders. Team invitations are secrets too. Do not include actual invitation tokens on command lines; provide a locally protected JSON file to the wrapper or use a local-only secret variable in a trusted client.

## cURL examples: every operation

`api-clients/curl/operations.json` contains operation examples; `api-clients/curl/payloads/` contains editable, valid JSON examples for JSON requests (sample UUIDs/token/version must be replaced). Every endpoint in [API_REFERENCE.md](API_REFERENCE.md) has an executable Python wrapper command. The wrapper invokes the installed cURL executable directly, not a shell, and passes the bearer header through standard input rather than command arguments. `--set` fills a required resource ID, numeric version or query variable. `--query NAME=VALUE` adds an optional documented query parameter. For bodies, use `--body-file` to supply your own UTF-8 JSON (PowerShell 7 `Set-Content -Encoding utf8NoBOM`). The wrapper checks status; it does not claim the response schema or business semantics have passed merely because the status matches. Writes require `--allow-write`. Use `--expect 401 --unauthenticated` for an explicit negative test. For binary or invitation responses use `--output` with a new private file (Unix creation mode 0600; verify Windows ACL). The upload wrapper copies the file to a temporary path and uses the fixed filename `upload.bin` to avoid arbitrary multipart path syntax; use the direct cURL/client request to preserve an actual filename.

```sh
python3 scripts/api-example.py getLiveness
python3 scripts/api-example.py getProfile --unauthenticated --expect 401
python3 scripts/api-example.py createNote --allow-write
python3 scripts/api-example.py updateNote --set noteId=REPLACE_ME --set expectedVersion=1 --allow-write
python3 scripts/api-example.py searchResources --set 'query=café & notes' --query type=note
```

PowerShell equivalents use `python` instead of `python3`. No shell interpolation of JSON is necessary. Direct cURL is also supported (fill IDs and edit payloads first):

```sh
curl -fsS -H "Authorization: Bearer $NOTES_ACCESS_TOKEN" "$NOTES_BASE_URL/api/v1/users/me"
curl -fsS -X POST "$NOTES_BASE_URL/api/v1/notes" \
  -H "Authorization: Bearer $NOTES_ACCESS_TOKEN" -H 'Content-Type: application/json' \
  --data-binary @api-clients/curl/payloads/createNote.json
```

```powershell
curl.exe -fsS -H "Authorization: Bearer $env:NOTES_ACCESS_TOKEN" "$env:NOTES_BASE_URL/api/v1/users/me"
curl.exe -fsS -X POST "$env:NOTES_BASE_URL/api/v1/notes" `
  -H "Authorization: Bearer $env:NOTES_ACCESS_TOKEN" -H 'Content-Type: application/json' `
  --data-binary '@api-clients/curl/payloads/createNote.json'
```

Direct cURL with `-H` exposes tokens to local process inspection; prefer the wrapper on shared machines. Do not run curl verbose/trace with credentials. Requests with `--allow-write`, especially purge, must target resources you own in a disposable instance.

## Postman

1. Import `api-clients/postman/Notes-Service.postman_collection.json` and `Local.postman_environment.json` as files. Select the Local environment; for remote testing use an HTTPS origin.
2. Set `accessToken` as a local secret/current value, not a shared value. Keep `allowWrites=false` until intentionally testing a mutation in a disposable instance.
3. Start with health and `getProfile`. Use returned IDs and versions to fill `noteId`, `collectionId`, `teamId`, `shareId`, etc.; update `expectedVersion` before each mutation. Set `allowWrites=true` only for the intended mutation, then reset it. Requests are independent examples, not an ordered suite; never Run All. The pre-request write guard uses `pm.execution.skipRequest()` in supported clients. Do not rely on a client guard as a security boundary.
4. For upload select a local file in the form-data field `file` (no manually specified multipart boundary). For download use Send and Download. Review status and correlation-ID assertions. Clear secrets and disable sync/export of populated environments. The included environment has no actual tokens or resource IDs.

## Bruno

Open `api-clients/bruno/` as a collection and select `Local`. The request files are native `.bru`, not converted Postman exports. Set `accessToken` and any invitation token as secrets locally. The `filePath` variable points to a local file for the upload request; if your Bruno version doesn't interpolate the file path, select the file manually. Fill the same resource variables as Postman; set `allowWrites=true` only for a deliberate mutation and reset it. Requests include status and request-ID tests. Run single requests only; the write guard is an additional convenience, not a security boundary. Do not commit local populated secrets or sync them. Bruno version/CLI import and actual execution remain to be verified; the generated format uses common `.bru` request blocks and `@file()`.

## Two-user acceptance workflow

Use a fresh disposable Compose stack and two different real Rauthy users, provisioned via the account/admin UI. Sign in as Alice and Bob separately (log out/change browser profile between the two PKCE acquisitions). Acquire both tokens immediately before running; if they expire, start a fresh disposable run. Bash:

```sh
export NOTES_ACCESS_TOKEN_A="$(python3 scripts/oidc-login.py)"
# Switch browser user to Bob before acquiring the second token.
export NOTES_ACCESS_TOKEN_B="$(python3 scripts/oidc-login.py)"
python3 scripts/api-workflow.py --disposable
unset NOTES_ACCESS_TOKEN_A NOTES_ACCESS_TOKEN_B NOTES_ACCESS_TOKEN
```

PowerShell:

```powershell
$env:NOTES_ACCESS_TOKEN_A = python scripts/oidc-login.py
# Switch browser user to Bob before acquiring the second token.
$env:NOTES_ACCESS_TOKEN_B = python scripts/oidc-login.py
python scripts/api-workflow.py --disposable
Remove-Item Env:NOTES_ACCESS_TOKEN_A, Env:NOTES_ACCESS_TOKEN_B -ErrorAction SilentlyContinue
```

The workflow checks readiness, unauthenticated denial, separate profiles, team and ID-targeted invitation with replay denial, nested collections, all three note formats, private access denial, inherited sharing, unauthorized sharing, stale editing, revision restoration and comparison, search, attachment upload/download and digest, editable sharing permissions, write denial after downgrade, access denial after revoke, and deletion/purge of resources created by that run. It does not accept pre-existing resource IDs for deletion. On failure it intentionally stops and may leave disposable resources; do not point it at a production instance. This workflow is prepared but has not run against real Rauthy/PostgreSQL. Existing integration tests are separately required for grant-lineage and race cases.

## Generation and qualification

```sh
python3 scripts/generate-api-clients.py
python3 scripts/generate-api-clients.py --check
python3 -m pip install -r scripts/api-client-test-requirements.txt
python3 scripts/test-api-clients.py
```

The tests check literal router inventory, method/operation ID parity, all local schema references, JSON Schema validity, request payload schema validity, exact generated artifacts and blank exported secrets. Loopback stub tests execute real cURL with status, HEAD, JSON, Unicode query and multipart assertions. Stub results **do not qualify the backend or Postman/Bruno**. The CI job runs independently of the missing Cargo lockfile on Windows, Ubuntu and macOS. A live build, actual Swagger render, API-client import/runner tests, all endpoint positive/negative examples and the real two-user workflow remain required by NOTE-13. Record OS, tool versions, operation, expected and observed status, and sanitized evidence; don't store bearer tokens or invitation tokens. The existing shared-editing service, all earlier migrations and production deployment scope are unchanged.
