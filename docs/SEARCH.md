# Search and resource discovery (NOTE-11 candidate)

All routes below use `/api/v1`, a valid Rauthy bearer access token and an enabled local actor. This is the implementation contract, not verified runtime evidence. Search is PostgreSQL-native; no external service or new dependencies.

| Method/path | Scope |
|---|---|
| GET, HEAD `/search` | All readable current notes and collections, including virtual roots |
| GET, HEAD `/notes` | All readable notes by default; optional direct collection or virtual root |
| GET, HEAD `/collections` | Visible roots by default; optional direct parent |
| GET, HEAD `/collections/{id}/children` | Direct visible child collections |
| GET, HEAD `/collections/{id}/notes` | Direct visible child notes |

## Query parameters

| Parameter | Type/default | Semantics |
|---|---|---|
| `q` | string, required on `/search`, otherwise optional | 1–256 Unicode scalar values, nonblank, at least one parsed lexeme; URL encode. PostgreSQL `plainto_tsquery('simple', q)` literal terms ANDed. No raw tsquery syntax, stemming, fuzzy/substring matching or phrase operator. |
| `type` | `all` (default), `note`, `collection` | `/search` only |
| `collectionId` | UUID, optional | `/search` or `/notes`: direct children only; invisible or missing collection returns 404 |
| `rootOnly` | bool, default false | `/notes` only; cannot combine true with `collectionId`; virtual roots include notes whose parent is hidden |
| `parentId` | UUID, optional | `/collections` only; omitted selects virtual roots |
| `tagId` | UUID, optional | `/search`, `/notes`, collection note list; only matching readable notes, never reveals inaccessible tag existence; invalid with `type=collection` |
| `favorite` | bool, optional | Current actor's favorite flag; false matches absent or false, omission matches either |
| `pinned` | bool, optional | Current actor's pin flag, same semantics |
| `archived` | bool, default false | true includes both archived and active; archived ancestors count, deleted resources always excluded |
| `sort` | `id`, `name`, `updated`, `relevance` | default `relevance` on search, `id` on listings. Name uses bytewise C collation, updated and relevance descending, UUID ascending tie-breaker. Relevance requires q. |
| `limit` | integer 1–100, default 50 | Bound response; one extra row for next page |
| `cursor` | opaque string ≤4096 chars | Use `nextCursor` from prior response, same actor, route, scope, filters and sort; page size may change |
| `after` | UUID, optional | Legacy list-only id-order exclusive cursor; cannot use with `cursor` or a non-id sort |

Unknown or duplicate scalar parameters are rejected. A hidden parent is represented by null, not its UUID or name. Scope is direct, not recursive. Use global search to find authorized descendants regardless of hierarchy.

## Results and pagination

`GET /search` returns `{"items":[...],"nextAfter":null,"nextCursor":null}` for a final page. Each item uses existing note summary or collection metadata, plus `kind` (`note` or `collection`) and PostgreSQL `score` (nonnegative relevance, not a probability). The four list endpoints preserve existing metadata and `nextAfter`, and add `nextCursor`; only id-order lists return non-null `nextAfter`. Content bodies, historical revisions, hidden ancestor names, total counts and snippets are not returned. Get the resource detail endpoint to read the body. HEAD has same status, no body.

Cursor is a versioned URL-safe base64 JSON navigation hint, not a signed credential. It binds the actor, route, scope, normalized request filters and sort, and carries the last returned UUID. It is not encrypted; do not include secrets in search terms. A tampered token cannot bypass the current ACL; malformed, oversize, wrong actor or different filter tokens return 400. A valid cursor whose anchor is now missing, revoked or no longer matches returns an empty terminal page; restart search. Sorting uses the anchor's current sort key. Stable on an unchanged dataset, not a frozen snapshot: updates, archive, deletion, new resources or grant changes may cause skips or repeats. Legacy UUID list cursors remain unbound navigation hints and are always reauthorized. Administrative/audit and revision list routes retain their existing bounded UUID or version cursors rather than changing their contracts.

## Index and security design

`notes.search_vector` (GIN `notes_search_gin`) contains the current title and the server-derived indexed text. Markdown indexes parser text/code events, rich text indexes text nodes and block separators; raw HTML is not rendered or indexed as HTML events. PostgreSQL simple dictionary performs its locale-dependent tokenization/case normalization, with no stemming and no special CJK segmentation. Collection names have a GIN expression index. Search intentionally retains the 128 KiB UTF-8 extracted-text prefix from NOTE-07. Full note source (up to 2 MiB) is intact; text after the indexed prefix may not be found. This avoids exceeding PostgreSQL's per-vector size limits and avoids a lossy reindex of existing Markdown/rich text. Full-length indexing and advanced language segmentation are not implemented. Title updates, content edits, restores and copies use existing transactional generated-vector maintenance; no asynchronous stale index. Attachment bodies and historical revisions are excluded.

The function `resource_search_page` uses fixed SQL and bound values. Index-match candidates are intersected with the current ACL under the existing application transaction lock. The authorized materialized relation precedes ranking, result pagination and result projection. Tag and preference filtering occurs only on authorized resources, and preferences are actor-scoped. No raw tag or preference access is added to runtime. The narrowly scoped SECURITY DEFINER entry point checks actor and parent, uses a fixed search_path, and returns only the same safe metadata as resource listings; it is not a new authorization engine. RLS still protects direct content queries. No client-controlled actor argument. No global totals or snippet generation. Timing side channels are not guaranteed absent. Existing five-second runtime statement timeout applies; timeouts return 503 without SQL details. No permission cache.

## cURL / PowerShell / API clients

```bash
curl -fsS -G "$BASE_URL/api/v1/search" \
  -H "Authorization: Bearer $ACCESS_TOKEN" \
  --data-urlencode 'q=database requirements' --data-urlencode 'type=note' \
  --data-urlencode 'sort=relevance' --data-urlencode 'limit=10'

curl -fsS -G "$BASE_URL/api/v1/notes" \
  -H "Authorization: Bearer $ACCESS_TOKEN" \
  --data-urlencode "tagId=$TAG_ID" --data-urlencode 'favorite=true' \
  --data-urlencode 'pinned=true' --data-urlencode 'sort=updated'

curl -fsS -G "$BASE_URL/api/v1/search" \
  -H "Authorization: Bearer $ACCESS_TOKEN" \
  --data-urlencode 'q=database requirements' --data-urlencode 'type=note' \
  --data-urlencode 'sort=relevance' --data-urlencode 'limit=10' \
  --data-urlencode "cursor=$NEXT_CURSOR"
```

```powershell
curl.exe -fsS -G "$BASE_URL/api/v1/search" `
  -H "Authorization: Bearer $ACCESS_TOKEN" `
  --data-urlencode 'q=database requirements' --data-urlencode 'type=note'
```

Postman or Bruno: GET `{{baseUrl}}/api/v1/search`, bearer `{{accessToken}}`, Params `q`, optional `type`, `sort`, `limit`, and subsequent `cursor`. Import `docs/openapi.json` for the current contract. Full client collections and execution are NOTE-13.

HTTP 200 on success, 400 invalid parameters/cursor/empty query, 401 invalid/missing token, 403 disabled account or insufficient scope, 404 invisible/missing collection, 503 dependency/timeout. An unauthorized matching resource never appears in results. An inaccessible tag returns no matching resources rather than existence metadata.

## Qualification and performance

On disposable Compose deployment, `docker compose run --rm --no-deps --entrypoint bash db-bootstrap /tests/check.sh` runs the existing database role and integrity checks and `tests/postgres/search-plan.sql`. The plan fixture loads 10,000 notes and 1,000 collections into a transaction, includes 20 rare matches, runs ANALYZE and EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON) for index predicates and the actual function, checks the result count, then rolls back. It must never run against a production database. Save console output to record actual plans, hardware, elapsed time and chosen paths. Function Scan reports total function execution rather than internal plan details; the separate index predicate plans show possible index access. No measured EXPLAIN results or latency claims are available in this environment. Generic plans, broad matches, ACL graph depth and the current serialized actor provisioning may impact latency; measure before tuning. Full workload and release qualification remain NOTE-14/15.

`cargo test --locked --test identity search_filters_pagination_and_revocation -- --ignored` requires the disposable migrated database and existing test environment variables. Synthetic OIDC does not qualify real Rauthy integration.
