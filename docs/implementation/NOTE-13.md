# NOTE-13 implementation report

State: BLOCKED (implementation candidate prepared; no completion tag).
Baseline: NOTE-12 `8543a2c` (139 commits). Branch: `feature/NOTE-13-api-clients`.

## Delivered

- `docs/openapi.json` reconciles all existing literal routes, including implicit HEAD, and the optional documentation routes. 127 method/path pairs (89 primary, 38 HEAD). 119 existing route contracts retain the same request parameters, body, auth, operation IDs, statuses and response schemas; added summaries, request ID headers and relative same-origin server URL. All 28 existing migrations unchanged.
- The Rust server embeds the static OpenAPI spec and serves optional local Swagger UI assets (`utoipa-swagger-ui` 9.0.2 vendored). `NOTES_DOCS_ENABLED=false` by default. Fixed allowlist, same-origin CSP, no CDN/remote validator, no token persistence. Existing runtime still rejects production mode. Docker build copies the spec. Authentication middleware remains on application routes.
- Deterministic generator creates 127 Postman requests, 127 native Bruno request files, blank local environments, 127 cURL operation templates, editable JSON payloads and the complete API reference. All successful response status assertions present; Postman request-ID and no-body checks, Bruno request-ID assertions. Destructive examples are manual, not a run-all workflow. Write opt-in is a convenience only; server authorization is unchanged.
- Cross-platform Python wrapper invokes real cURL with bearer header via stdin config, proper URL encoding, numeric JSON versions, optional query fields and JSON files, multipart fixture support, explicit write opt-in and new-file output. Upload wrapper deliberately uses `upload.bin`; direct cURL and API clients can preserve filenames. Protected output mode 0600 on Unix; Windows ACL must be verified. Invitation response withheld from stdout; no actual tokens committed.
- Real two-user cURL workflow prepared for a disposable Compose stack: profiles, team/invitation/replay, nested collections, all note formats, access denial, share/edit/conflict/restore/search/attachments/downgrade/revoke/cleanup. No pre-existing resource IDs accepted for deletion. If it fails, fixture resources may remain. Login and account setup use existing real Rauthy PKCE helper. No new login protocol or application feature.
- README links the full reference and setup instructions; personal notes block preserved exactly. Cross-platform static/client test CI job independent of missing Cargo.lock. Rust router and docs tests added, not executed.

## Executed verification

| Check | Result |
|---|---|
| Literal route inventory vs OpenAPI and unique operation IDs | PASS (127) |
| JSON Schema definitions, local references, generated JSON request examples | PASS (jsonschema 4.26.0) |
| Generated files exact regeneration, Postman/Bruno request inventory, blank secret values | PASS |
| Python static and cURL loopback stub tests | PASS (7 tests; not a real Notes server) |
| Real cURL Unicode query, numeric JSON, unauthorized stub, HEAD and multipart with spaces in source path | PASS (local Linux container) |
| Postman JavaScript syntax with Node | PASS (178 script blocks; not client execution) |
| Python 3.10 grammar, YAML and TOML parsing | PASS |
| README guard tests and exact baseline block | PASS (2 tests plus baseline check) |
| Previous 119 route request/status/response schemas and all migrations | PASS unchanged |
| Git ancestry, whitespace and fsck | PASS |

## Required qualification not performed

Rust/Cargo, PostgreSQL, Docker, PowerShell, Postman/Newman and Bruno CLI are unavailable in this environment. Cargo.lock remains missing; exact transitive versions and dependency/license/security review outstanding. No compilation, actual provider login, Swagger browser rendering, live endpoint tests, Postman/Bruno import/parser or runner verification, cross-platform execution, full OpenAPI meta-schema validator, or real two-user workflow has been performed. Client assertions have not run in their actual clients. The generated contract validates schemas and static route parity, not all status/response semantics against a running server. No release tag or production claim.

## Decisions and limitations

Opt-in docs with embedded same-origin assets selected rather than remote scripts or a separate documentation container. Retained static JSON OpenAPI as single source of truth rather than introducing a second code-generated schema. Manual example collections rather than a destructive collection-wide runner. The cURL wrapper tests the transport against a local stub, not the service. The browser/client guards cannot substitute for server permission checks. No application behavior, schema migration or previously established API contract was rewritten. Full runtime and security qualification remains in NOTE-14 and NOTE-15, with NOTE-13 acceptance gates tracked until actually passed.

Next: NOTE-14 integration/security/backup qualification. Prioritize real build and lockfile resolution, database migration execution, Rauthy compatibility and end-to-end adversarial tests; fix concrete defects rather than adding auxiliary features.
