# Selectable web API tests

Start the disposable local deployment with `python3 scripts/stand-up.py`. Python 3.10+ and cURL are required; use `python` on Windows. No Postman or Bruno installation is necessary. The checked-in API inventory covers all 127 Notes operations, including HEAD. Rauthy's own endpoints are not Notes API operations.

## Select and run tests

```sh
python3 scripts/api-tests.py --list
python3 scripts/api-tests.py --test getLiveness
python3 scripts/api-tests.py --test createNote --test getNote
python3 scripts/api-tests.py --collection Notes
python3 scripts/api-tests.py --series Sharing --series Revisions
python3 scripts/api-tests.py --all --report contract-results.json
```

Collection and series are aliases for the same named group in Postman. Selectors can be combined and repeated; duplicate operations execute once per selected mode. Unknown selectors are usage errors before execution. The default origin is `http://127.0.0.1:8080`; use `NOTES_BASE_URL` to override. `--timeout` sets a 1–150 second timeout for each HTTP request. Add `--docs-disabled` when documentation routes are disabled, so their expected status is 404.

| Mode | Behavior | Needs credentials |
|---|---|---|
| `contract` (default) | Public routes and anonymous denial for every authenticated operation | No |
| `success` | Public routes and authenticated success cases with independent fixtures | Yes for protected routes |
| `both` | Both modes, public routes once | Yes for protected success cases |

All operations are actually requested over HTTP. Anonymous checks use syntactically valid placeholder IDs, no token; success cases create independent disposable data, assert expected status, request ID, response shape and selected semantic checks (note round-trip, search, binary download). This is operation-level coverage, not exhaustive adversarial or schema coverage. Use the SQL/Rust security regressions and two-user `api-workflow.py` separately for deeper behavioral checks.

## Authenticated test setup

Register three separate ordinary accounts using Rauthy's login page, e.g. `alice@notes.invalid`, `bob@notes.invalid`, `charlie@notes.invalid`. No email confirmation is required in the supplied configuration. Obtain each access token through the PKCE helper. Use separate browser profiles or sign out between logins; the helper does not override Rauthy's active browser session. In Bash:

```sh
export NOTES_ACCESS_TOKEN_A="$(python3 scripts/oidc-login.py)"
export NOTES_ACCESS_TOKEN_B="$(python3 scripts/oidc-login.py)"
export NOTES_ACCESS_TOKEN_C="$(python3 scripts/oidc-login.py)"
python3 scripts/api-tests.py --test createNote --mode success --disposable
python3 scripts/api-tests.py --collection Notes --mode both --disposable
python3 scripts/api-tests.py --all --mode both --disposable --report full-results.json
```

PowerShell:

```powershell
$env:NOTES_ACCESS_TOKEN_A = python scripts/oidc-login.py
$env:NOTES_ACCESS_TOKEN_B = python scripts/oidc-login.py
$env:NOTES_ACCESS_TOKEN_C = python scripts/oidc-login.py
python scripts/api-tests.py --all --mode both --disposable --report full-results.json
```

The runner verifies distinct application user UUIDs when additional actors are needed. A is required for authenticated tests, B for team/share cases, C for adding a new recipient to an existing share. A can also be supplied as `NOTES_ACCESS_TOKEN`. Tokens last at most 300 seconds; reacquire before long runs or rerun groups with fresh tokens. Expired tokens are failures, not passes. No automatic credential refresh, password collection or token persistence is performed. Unset the environment variables after testing.

Authenticated fixtures are restricted to a loopback origin and require explicit `--disposable`. They create uniquely named resources and may update the test profile, change team roles, delete/purge test resources or upload test attachments. Never use real accounts or important data. Successful or failed fixtures are left for diagnosis, except those deleted by their own tests; stop and deliberately reset the disposable deployment if needed. No user-supplied note or collection IDs are purged by this runner. Do not run it against a loopback tunnel to production.

## Results and non-fail-fast behavior

Each selected case produces PASS, FAIL or BLOCKED with duration; missing prerequisites are BLOCKED. Failures, including unexpected request/fixture exceptions, are isolated and the next case still runs. The summary and optional **new** JSON report record all case results without tokens or full response bodies. Exit status is 0 only if every selected case passes; 1 for any failure/block; 2 for invalid CLI usage. Manually interrupting the process stops execution. An unavailable database or expired token can cause multiple failures but does not stop the suite. Reports do not establish a production release gate by themselves.

`python3 scripts/test-api-tests.py` runs the host-side regression tests against a local HTTP stub, including a deliberate failure followed by the remaining cases. This is not proof of a working Rust API. The actual service and authenticated fixture flows require runtime qualification.
