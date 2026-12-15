# Attachments and local durable storage (NOTE-12 candidate)

All routes use `/api/v1` and Rauthy Bearer authentication. The single-server API process is the only writer to its dedicated private volume. `NOTES_STORAGE_ROOT` defaults to `data/attachments` for native execution; Compose uses `/var/lib/notes/attachments` on `attachment_data`. Set a dedicated directory, never a shared home or system directory. Unix sets root mode 0700 and file mode 0600; Windows requires a private NTFS directory ACL. Use local filesystems that support hard links and exclusive file locks. Do not share the database across multiple API processes with separate storage roots. S3, network filesystems, public URLs, byte ranges, inline serving and malware scanning are not implemented.

| Method | Path | Inputs | Permission / success |
|---|---|---|---|
| POST | `/notes/{id}/attachments` | `expectedVersion` positive integer query; multipart field `file` with filename, one file only | edit; 201 metadata plus `noteVersion` |
| GET | `/notes/{id}/attachments` | `after` UUID optional, `limit` 1–100 default 50 | read; 200 `{items,nextAfter}` ready attachments |
| GET | `/attachments/{id}` | attachment UUID | read current or readHistory for removed referenced attachment; 200 metadata |
| GET | `/attachments/{id}/content` | attachment UUID | same; 200 binary, attachment disposition, no-store, nosniff |
| DELETE | `/attachments/{id}` | `expectedVersion` positive note version query | edit; 204; rejected if current content references file |

HEAD is supported on GET routes. Metadata includes `id`, `noteId`, `name`, `bytes`, `sha256` (64 lowercase hex characters), `contentType` (always `application/octet-stream`), `createdAt`. Upload returns `noteVersion`; deletion increments note version, so refresh the note before its next edit. IDs are UUIDs. Upload and deletion create versioned content snapshots; attachment inventory is not a full historical snapshot of unreferenced uploads. A removed file is retained only if referenced by a revision. A current reader cannot obtain history-only files without `readHistory`; a historical reader also needs current read access. No client MIME is trusted; even images are downloads and clients must safely decode content locally. File name is display metadata, never a path. Unsafe path characters, control characters and empty names are rejected. Download integrity is checked before streaming (size and SHA-256); a corrupt or missing file fails closed with 503.

Limits: 25 MiB/file, 26 MiB multipart body, 120-second upload deadline, four simultaneous staging uploads per API process, 1 GiB logical attachment bytes per note owner (includes staged reservations and retained historical files). The owner quota is enforced under the existing exclusive ACL transaction lock; duplicated logical attachments are counted even if bytes are physically shared. A temporary staging upload may consume disk space before reservation; reserve extra disk capacity, monitor disk usage and cleanup. Fixed limits can be revised in later releases. Invalid input 400; missing/invalid identity 401; denied 403; hidden/missing 404; stale note version 409; upload deadline 408; body/quota 413; referenced or invalid cross-note attachment 422 (`ATTACHMENT_REFERENCE_INVALID`); simultaneous staging limit 429; DB/storage unavailable 503. Error responses use the standard envelope.

## References

First create a note, then upload files to it. Reference only the note's own ready attachment IDs in a subsequent versioned PATCH. Markdown uses literal canonical lowercase `attachment:<uuid>` destinations (links or images). The token is reserved anywhere in Markdown source, including literal text/code, to make database reference tracking conservative; escape/entity-encoded destinations without the canonical literal are rejected. Plain text is never interpreted as references. Existing pre-NOTE-12 Markdown with literal reserved tokens must be edited to remove those tokens before creating new revisions; no preexisting attachment records are invented. Rich text supports `{"type":"attachment","attrs":{"id":"<uuid>","alt":"optional label"}}` and `image` with the same attrs; both may be blocks or paragraph/heading inline nodes. The id must be canonical lowercase. Neither is an arbitrary URL or executable markup. Resolve through authenticated `/attachments/{id}/content`; do not render `attachment:` as a browser URL. No remote fetching.

Every new revision derives its immutable attachment links from the actual document; the database rejects cross-note, pending or deleted references. Remove current document references before deleting a file. Historical restore requires read+edit+readHistory, reactivates only retained attachments linked to the selected revision, and does not restore old permissions. Unreferenced uploads are listed as current attachments but are not copied or restored as historical content. Duplication copies current referenced files logically into new attachment IDs and rewrites document references. Physical bytes are shared immutably; the copy has independent permissions and is counted separately toward owner quota. Unreferenced uploads, old revisions and shares are not copied. Purge removes all logical references in the deleted subtree and enqueues physical cleanup only for unreferenced object keys.

## Examples (Bash)

```bash
# Set BASE_URL, ACCESS_TOKEN, NOTE_ID, and current note version V.
curl -fsS -X POST "$BASE_URL/api/v1/notes/$NOTE_ID/attachments?expectedVersion=$V" \
  -H "Authorization: Bearer $ACCESS_TOKEN" -F 'file=@sample.txt'
# Copy returned id into ATTACHMENT_ID and noteVersion into V.
curl -fsS "$BASE_URL/api/v1/notes/$NOTE_ID/attachments" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS "$BASE_URL/api/v1/attachments/$ATTACHMENT_ID" -H "Authorization: Bearer $ACCESS_TOKEN"
curl -fsS "$BASE_URL/api/v1/attachments/$ATTACHMENT_ID/content" -H "Authorization: Bearer $ACCESS_TOKEN" -o downloaded.txt
curl -fsS -X PATCH "$BASE_URL/api/v1/notes/$NOTE_ID" -H "Authorization: Bearer $ACCESS_TOKEN" -H 'Content-Type: application/json' \
  -d "{\"expectedVersion\":$V,\"contentFormat\":\"markdown\",\"contentSchemaVersion\":1,\"content\":{\"text\":\"[File](attachment:$ATTACHMENT_ID)\"}}"
# Remove the reference with a versioned PATCH first; use latest V.
curl -fsS -X DELETE "$BASE_URL/api/v1/attachments/$ATTACHMENT_ID?expectedVersion=$V" -H "Authorization: Bearer $ACCESS_TOKEN"
```

PowerShell: use `curl.exe` and the same `-F 'file=@sample.txt'`; JSON can be supplied via UTF-8 files with `--data-binary '@payload.json'`. Postman and Bruno: import `docs/openapi.json`, set base URL and bearer token, select multipart form field `file` of file type and set `expectedVersion` in query. Save the binary response to a local file. Dedicated client collections are NOTE-13.

## Crash recovery and operations

1. Preflight verifies edit and expected version. Stream bounded chunks to an opaque UUID `.part` file outside any database transaction; hash bytes as written.
2. Under ACL lock, reserve owner quota and commit a hidden `staged` attachment row. Sync the file, publish via a same-volume no-clobber hard link, sync directory on Unix, remove staging name. Do not overwrite a prior object.
3. Reauthorize the user and expected note version; commit `ready` and the new note revision atomically. No file is exposed before this commit. If a request fails after reservation, it is abandoned rather than automatically published later. Failed/expired stages are hidden.
4. Exclusive filesystem lock prevents a second local process from serving the same volume. Startup removes abandoned `.part` names; the service worker checks for staged rows older than 15 minutes and queues their object deletion, then checks for unreferenced delete jobs in batches of 100 every 30 seconds. It retries failures with bounded backoff and idempotent missing-file success. Final object keys are never reused; committed delete jobs are retained as tombstones. A shutdown during cleanup is safe to retry. The worker does not publish abandoned files or resurrect revoked grants.
5. Downloads authorize at transaction boundary before opening/hash verification, and release the DB lock before file transfer. Already authorized transfers may continue after revocation; subsequent requests fail. The local storage gate serializes publication, verified opens and cleanup, not network upload or download streaming.

Power-loss durability depends on the filesystem and host: Unix file and directory fsync calls are present; Windows file sync is present but directory sync is not implemented. Host tampering, volume loss or filesystem corruption cannot be repaired automatically; restore a consistent backup. Storage readiness checks directory/lock presence, not full media scrubbing or available disk capacity. Backup PostgreSQL, attachment volume and Rauthy data together while writers are stopped; never use `docker compose down -v` on data to retain. No claim of secure physical erasure, malware scanning, distributed storage, or proven cross-platform crash durability. Actual kill/restart and live filesystem/database tests are pending execution.
