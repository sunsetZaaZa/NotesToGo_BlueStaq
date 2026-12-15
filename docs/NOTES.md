# Notes REST API (NOTE-07 candidate)

NOTE-07 is the basic note-taking implementation milestone, not a qualified release. All endpoints require a Rauthy bearer access token and an enabled application user. `/api/v1` prefix. All IDs are UUIDs, expected versions positive integers. Content lives in PostgreSQL JSONB; string values, Unicode and whitespace are retained, but JSON object key order/serialization is not promised. No frontend or HTML renderer is provided.

## Routes

| Method/path | Input | Permission and response |
|---|---|---|
| GET /notes | collectionId?, rootOnly? (false), archived? (false), after?, limit? (50, 1–100) | Read, 200 `{items,nextAfter}` metadata only; all visible notes by default. |
| GET /notes/{id} | id | Read, 200 full note |
| POST /notes | title, contentFormat, contentSchemaVersion, content, collectionId?, acceptInheritedAccess? (false) | Root owner or parent createChildren; 201 full note |
| PATCH /notes/{id} | expectedVersion, title and/or complete contentFormat + contentSchemaVersion + content | Edit; 200 full note |
| DELETE /notes/{id} | expectedVersion query | Owner or parent deleteChildren with read; 204 no body |
| POST /notes/{id}/move | expectedVersion, collectionId (UUID or explicit null), confirmExposure? (false) | Edit, same-owner destination and required moveChildren; 200 full note |
| POST /notes/{id}/restore | expectedVersion, confirmExposure? (false) | Owner, 200 full note |

HEAD is supported on GET routes with empty response body. Collection child note lists already exist; they return the same metadata. `collectionId` selects a visible collection's direct notes, `rootOnly=true` selects visible root/virtual-root notes (including notes with hidden parent IDs); do not combine these. UUID cursor is exclusive, not a frozen snapshot. `archived=true` includes archived notes and notes under archived ancestors, not just archived notes. Archived destinations reject creation/movement. Direct reads of archived notes remain allowed. No note body is returned in list responses. `parentId` is the response property, redacted to null for hidden ancestors. Response metadata: `id`, `ownerId`, `createdBy`, `parentId`, `title`, `contentFormat`, `contentSchemaVersion`, `version`, `archivedAt`, `effectivelyArchived`, `createdAt`, `updatedAt`, `permissions` (effective ACL bitmask, not delegation authority). Detail responses additionally include `content`. Search, tag and preference filters are available through NOTE-11; see [SEARCH.md](SEARCH.md).

## Content contract (schema version 1)

All content formats require the complete format/schema/body triple on replacement; format conversion is not automatic. No client-provided author, owner, permission mask, search text or version is accepted. PATCH must contain a title or the complete triple; explicit null title/format/schema is invalid. Titles are 1–512 Unicode scalar values, not whitespace-only. Content JSON compact encoded maximum 2 MiB, note create/update HTTP body maximum 3 MiB. PostgreSQL has a secondary 3 MiB limit on its JSONB text representation. Rich text maximum depth 32 (document counts as 1), 20,000 nodes. Null bytes and duplicate object keys are invalid. Size limits are fixed v1 limits pending configurable policy review. Content is untrusted; clients must escape text, disable raw HTML, sanitize any rendering and never execute code blocks or fetch URLs on behalf of this service. The service never renders HTML or fetches links.

* `plain_text`: exactly `{"text":"  Unicode 世界\n"}`; no formatting interpreted.
* `markdown`: exactly `{"text":"# Meeting\n\n- [ ] Review"}`. CommonMark with tables, task lists and strikethrough parsed by pulldown-cmark. Original Markdown retained. Raw HTML remains inert source; do not render it. Parsed links/images must satisfy URL policy. External images can be represented as Markdown links, not uploaded attachments.
* `rich_text`: restricted ProseMirror-compatible JSON, not arbitrary editor-extension JSON. Example `{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"Hello","marks":[{"type":"bold"}]}]}]}`.

### Rich text v1 vocabulary

| Node | Children/attributes |
|---|---|
| doc | required content array, zero or more blocks |
| paragraph | text/hardBreak, optional textAlign |
| heading | text/hardBreak, required level 1–6, optional textAlign |
| text | nonempty text and optional marks (no marks inside codeBlock) |
| hardBreak, horizontalRule | leaf, no content |
| bulletList, orderedList | one or more listItem; optional orderedList start 1–1,000,000 |
| taskList | one or more taskItem |
| listItem, taskItem | first child paragraph, remaining blocks; taskItem requires checked boolean |
| blockquote | nonempty blocks |
| codeBlock | text children; optional language identifier, <=64 ASCII letters/digits/_+-.# |
| table | rectangular logical grid, 1–128 rows/columns; rowspan/colspan 1–128, no holes or overlap |
| tableRow | tableCell/tableHeader; empty only if covered by previous row spans |
| tableCell, tableHeader | nonempty blocks; optional rowspan/colspan, colwidth null or per-column integers 1–4096 |

Blocks are paragraphs, headings, lists, blockquote, codeBlock, horizontalRule, table. Marks: bold, italic, underline, strike, code, subscript, superscript, link (required href), textStyle (color/fontFamily/fontSize), highlight (color/backgroundColor). At most 16 unique marks; subscript and superscript are mutually exclusive. Colors are #RRGGBB, fontFamily one of serif/sans-serif/monospace/system-ui, fontSize integer 8–96, textAlign one of left/center/right/justify. No arbitrary CSS, HTML nodes, unknown attrs or external rich-text images/attachments. Optional attrs, if supplied, must be an object. NOTE-12 supports typed image/attachment nodes and canonical Markdown attachment references; see [ATTACHMENTS.md](ATTACHMENTS.md). URL policy allows HTTP/HTTPS with host and no credentials, mailto with address, fragments and `/notes/{uuid}`; rejects whitespace/control/backslash, relative links otherwise, javascript/data/file and arbitrary attachment schemes except the reserved Markdown syntax documented there. No auto-fetch and no authority to read linked notes. Client must independently apply URL policy when rendering raw Markdown.

Search text is derived server-side: plain text verbatim, Markdown text/code events, rich-text text nodes and block separators. Indexed prefix is bounded to 128 KiB UTF-8 to stay safely within PostgreSQL tsvector limits; full source is stored, not truncated. NOTE-11 retains this explicit search-coverage limit to bound PostgreSQL tsvector size; text beyond this prefix may not match. No HTML source is indexed from Markdown HTML events.

## Versions and sharing

Create writes version 1 and its immutable content snapshot. Every successful title/body change, move, delete or restore creates the next snapshot in the same transaction as the resource mutation and audit event; no-op move does not increment. A stale version returns 409. Collection subtree delete/restore continues to snapshot affected notes. Revision read/compare/content restore endpoints are available in the NOTE-08 candidate; see [REVISIONS.md](REVISIONS.md). Authorized stale note and collection writes return expectedVersion and currentVersion in the error. Note delete is soft delete, no physical purge; trash listing, duplication and note archive endpoints arrive in NOTE-10. Restore requires the exact deleted version (normally old version+1 for direct deletion); if parent is deleted/archived it must be restored/unarchived first. A recipient who can edit cannot automatically delete or redistribute. Moves cannot cross owners. New grant scopes require owner confirmation; non-owner exposure-expanding moves are denied. A non-owner move that would make the result unreadable rolls back instead of returning inaccessible content. Valid existing grants become dormant during trash; restoring requires confirmation if access resumes, and invalid grants are permanently revoked. Shares cannot be created through public routes until NOTE-09. All write functions use the existing ACL lock and transaction-local actor, with no raw runtime note or revision DML.

## cURL examples (Bash)

```bash
BASE_URL=http://127.0.0.1:8080
# Acquire ACCESS_TOKEN using scripts/oidc-login.py (see IDENTITY.md).
curl -fsS -X POST "$BASE_URL/api/v1/notes" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d '{"title":"Plain","contentFormat":"plain_text","contentSchemaVersion":1,"content":{"text":"Capture a thought."}}'
curl -fsS -X POST "$BASE_URL/api/v1/notes" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d '{"title":"Planning","contentFormat":"markdown","contentSchemaVersion":1,"content":{"text":"# Planning\n- [ ] Review"}}'
curl -fsS -X POST "$BASE_URL/api/v1/notes" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d '{"title":"Rich","contentFormat":"rich_text","contentSchemaVersion":1,"content":{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"Hello","marks":[{"type":"bold"}]}]}]}}'
# Set NOTE_ID to the first created note ID and COLLECTION_ID to a visible owned collection.
curl -fsS "$BASE_URL/api/v1/notes?rootOnly=true&limit=50" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS "$BASE_URL/api/v1/notes/$NOTE_ID" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS -X PATCH "$BASE_URL/api/v1/notes/$NOTE_ID" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d '{"expectedVersion":1,"title":"Updated"}'
curl -fsS -X POST "$BASE_URL/api/v1/notes/$NOTE_ID/move" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d "{\"expectedVersion\":2,\"collectionId\":\"$COLLECTION_ID\",\"confirmExposure\":false}"
curl -fsS -X DELETE "$BASE_URL/api/v1/notes/$NOTE_ID?expectedVersion=3" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS -X POST "$BASE_URL/api/v1/notes/$NOTE_ID/restore" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' -d '{"expectedVersion":4}'
```

In PowerShell, use `curl.exe` with a JSON file via `--data-binary '@payload.json'` to avoid shell quote differences, and `$env:ACCESS_TOKEN` if set as an environment variable. Postman/Bruno: create request with method and URL above, Bearer Auth `{{accessToken}}`, application/json body from examples; or import `docs/openapi.json` (complete curated collections remain NOTE-13). A successful create returns a note with `version:1`; use returned ID and version for subsequent operations.

Errors use existing envelope: `400 INVALID_INPUT` malformed/partial fields, `401` invalid auth, `403 FORBIDDEN` insufficient visible access, `404 NOT_FOUND` absent or hidden, `409 VERSION_CONFLICT` stale write, `412 EXPOSURE_CONFIRMATION_REQUIRED`, `413 NOTE_TOO_LARGE`/`REQUEST_TOO_LARGE`, `422 INVALID_NOTE_CONTENT`/`INVALID_HIERARCHY`, `503 DATABASE_NOT_READY` dependency or unexpected database failure. No note content is exposed by conflict responses. Retry after retrieving current version; full current-version conflict metadata is NOTE-08. Examples and runtime tests remain unexecuted in the preparation environment.
