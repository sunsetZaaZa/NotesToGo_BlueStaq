#!/usr/bin/env bash
# Run in the one-shot bootstrap container with --entrypoint bash; no credentials printed.
set -euo pipefail
runtime=$(cat /run/secrets/notes_runtime_password)
migrator=$(cat /run/secrets/notes_migrator_password)
identity=$(cat /run/secrets/rauthy_db_password)
run() { local password=$1 user=$2 db=$3; shift 3; PGPASSWORD="$password" psql -X -q -v ON_ERROR_STOP=1 -h postgres -U "$user" -d "$db" "$@"; }
run "$migrator" notes_migrator notes_service -f /tests/constraints.sql
# NOTE-11 grants filtered reads and narrowly scoped collection and note functions only; raw DML denied.
[[ $(run "$runtime" notes_runtime notes_service -Atc 'SELECT count(*) FROM public._sqlx_migrations WHERE success') == 28 ]]
[[ $(run "$runtime" notes_runtime notes_service -Atc "SELECT NOT has_schema_privilege(current_user,'public','CREATE') AND NOT has_database_privilege(current_user,current_database(),'TEMP') AND has_table_privilege(current_user,'public.users','SELECT') AND NOT has_column_privilege(current_user,'public.users','enabled','UPDATE') AND NOT has_column_privilege(current_user,'public.users','subject','UPDATE') AND NOT has_table_privilege(current_user,'public.audit_events','SELECT,UPDATE,DELETE,TRUNCATE') AND NOT has_table_privilege(current_user,'public.resources','INSERT,UPDATE,DELETE,TRUNCATE')") == t ]]
[[ $(run "$runtime" notes_runtime notes_service -Atc "SELECT NOT has_function_privilege(current_user,'public.valid_note_content(text,jsonb)','EXECUTE')") == t ]]
expect_denied() { if run "$@" >/dev/null 2>&1; then echo 'Unexpected database access' >&2; exit 1; fi; }
expect_denied "$runtime" notes_runtime notes_service -c 'CREATE TABLE public.forbidden(id int)'
expect_denied "$runtime" notes_runtime notes_service -c 'UPDATE public.notes SET title=title WHERE false'
expect_denied "$runtime" notes_runtime notes_service -c 'UPDATE public.users SET enabled=true WHERE false'
expect_denied "$runtime" notes_runtime notes_service -c 'UPDATE public.users SET subject=subject WHERE false'
expect_denied "$runtime" notes_runtime notes_service -c 'DELETE FROM public.audit_events WHERE false'
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT * FROM public.share_recipients'
expect_denied "$runtime" notes_runtime notes_service -c 'DELETE FROM public._sqlx_migrations'
expect_denied "$runtime" notes_runtime rauthy -c 'SELECT 1'
expect_denied "$migrator" notes_migrator rauthy -c 'SELECT 1'
expect_denied "$identity" rauthy_service notes_service -c 'SELECT 1'
run "$identity" rauthy_service rauthy -c 'SELECT 1'
[[ $(run "$runtime" notes_runtime notes_service -Atc "SELECT count(*) FROM public.notes") == 0 ]]
[[ $(run "$runtime" notes_runtime notes_service -Atc "SELECT NOT has_column_privilege(current_user,'public.resources','parent_collection_id','SELECT') AND NOT has_function_privilege(current_user,'public.acl_grant_mask(uuid,uuid,uuid,uuid)','EXECUTE')") == t ]]
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT parent_collection_id FROM public.resources'
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT public.acl_grant_mask(NULL,NULL,NULL,NULL)'
expect_denied "$runtime" notes_runtime notes_service -c 'UPDATE public.collections SET name=name WHERE false'
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT public.collection_subtree(NULL)'
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT public.collection_snapshot_notes(NULL,NULL)'
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT public.collection_revoke_grants(NULL,true,NULL)'
expect_denied "$runtime" notes_runtime notes_service -c "SELECT public.collection_create('no actor','',NULL,false,gen_random_uuid())"
[[ $(run "$runtime" notes_runtime notes_service -Atc "SELECT has_function_privilege(current_user,'public.collection_create(text,text,uuid,boolean,uuid)','EXECUTE') AND NOT has_table_privilege(current_user,'public.collections','INSERT,UPDATE,DELETE,TRUNCATE')") == t ]]
bootstrap=$(cat /run/secrets/postgres_bootstrap_password)
run "$bootstrap" postgres notes_service -f /tests/authorization.sql
echo 'PASS: PostgreSQL constraints, runtime restrictions and identity database isolation'
expect_denied "$runtime" notes_runtime notes_service -c "SELECT public.note_create('no actor','plain_text',1,'{\"text\":\"x\"}', 'x',NULL,false,gen_random_uuid())"
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT public.note_require(NULL,1,1)'
[[ $(run "$runtime" notes_runtime notes_service -Atc "SELECT has_function_privilege(current_user,'public.note_create(text,text,integer,jsonb,text,uuid,boolean,uuid)','EXECUTE') AND NOT has_table_privilege(current_user,'public.notes','INSERT,UPDATE,DELETE,TRUNCATE') AND NOT has_table_privilege(current_user,'public.note_revisions','INSERT,UPDATE,DELETE,TRUNCATE')") == t ]]

expect_denied "$runtime" notes_runtime notes_service -c 'UPDATE public.note_revisions SET title=title WHERE false'
expect_denied "$runtime" notes_runtime notes_service -c 'DELETE FROM public.note_revisions WHERE false'
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT public.note_restore_revision(NULL,1,2,NULL,gen_random_uuid())'

expect_denied "$runtime" notes_runtime notes_service -c 'SELECT * FROM public.shares'
expect_denied "$runtime" notes_runtime notes_service -c 'UPDATE public.share_recipients SET permissions=1 WHERE false'
expect_denied "$runtime" notes_runtime notes_service -c 'DELETE FROM public.shares WHERE false'
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT public.share_cascade(NULL,0,NULL)'
expect_denied "$runtime" notes_runtime notes_service -c "SELECT public.share_mutate('create',NULL,'note',NULL,'[]',NULL,gen_random_uuid())"
[[ $(run "$runtime" notes_runtime notes_service -Atc "SELECT has_function_privilege(current_user,'public.share_mutate(text,uuid,text,bigint,jsonb,uuid,uuid)','EXECUTE') AND NOT has_table_privilege(current_user,'public.share_recipients','INSERT,UPDATE,DELETE,TRUNCATE') AND NOT has_table_privilege(current_user,'public.shares','INSERT,UPDATE,DELETE,TRUNCATE')") == t ]]
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT * FROM public.tags'
expect_denied "$runtime" notes_runtime notes_service -c 'DELETE FROM public.note_tags WHERE false'
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT * FROM public.user_resource_preferences'
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT public.trash_purge(NULL,1,true,gen_random_uuid())'
expect_denied "$runtime" notes_runtime notes_service -c "SELECT public.resource_duplicate(NULL,'note',1,NULL,false,gen_random_uuid())"

expect_denied "$runtime" notes_runtime notes_service -c "SELECT public.resource_search_page('all','all',NULL,'x',NULL,NULL,NULL,false,'relevance',NULL,false,51,true)"
[[ $(run "$runtime" notes_runtime notes_service -Atc "SELECT has_function_privilege(current_user,'public.resource_search_page(text,text,uuid,text,uuid,boolean,boolean,boolean,text,uuid,boolean,integer,boolean)','EXECUTE') AND NOT has_table_privilege(current_user,'public.note_tags','SELECT') AND NOT has_table_privilege(current_user,'public.user_resource_preferences','SELECT')") == t ]]
run "$migrator" notes_migrator notes_service -f /tests/search-plan.sql
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT * FROM public.attachments'
expect_denied "$runtime" notes_runtime notes_service -c 'DELETE FROM public.revision_attachments WHERE false'
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT public.attachment_enqueue(NULL)'
expect_denied "$runtime" notes_runtime notes_service -c 'SELECT public.attachment_preflight(NULL,1)'

run "$migrator" notes_migrator notes_service -f /tests/security-audit.sql
