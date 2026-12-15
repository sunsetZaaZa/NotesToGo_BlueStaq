\set ON_ERROR_STOP on
-- Explicit NOTE-14 allowlist of 38 runtime-callable functions. Do not auto-update
-- from the migrations; new grants require a security review of their necessity.
BEGIN;
SET LOCAL search_path=pg_catalog,public;
DO $$
DECLARE expected text[] := ARRAY[
  'public.acl_mask(uuid)',
  'public.acl_can_delegate(uuid,uuid,uuid,integer)',
  'public.acl_visible_parent(uuid)',
  'public.collection_effectively_archived(uuid)',
  'public.collection_create(text,text,uuid,boolean,uuid)',
  'public.collection_update(uuid,bigint,text,text,uuid)',
  'public.collection_move(uuid,bigint,uuid,boolean,uuid)',
  'public.collection_archive(uuid,bigint,boolean,uuid)',
  'public.collection_delete(uuid,bigint,uuid)',
  'public.collection_restore(uuid,bigint,boolean,uuid)',
  'public.note_create(text,text,integer,jsonb,text,uuid,boolean,uuid)',
  'public.note_update(uuid,bigint,text,text,integer,jsonb,text,uuid)',
  'public.note_move(uuid,bigint,uuid,boolean,uuid)',
  'public.note_delete(uuid,bigint,uuid)',
  'public.note_restore(uuid,bigint,boolean,uuid)',
  'public.note_restore_revision(uuid,bigint,bigint,text,uuid)',
  'public.share_get(uuid)',
  'public.share_list(text,uuid,text,uuid,integer)',
  'public.share_history(uuid,uuid,integer)',
  'public.share_mutate(text,uuid,text,bigint,jsonb,uuid,uuid)',
  'public.tag_list(uuid,uuid,integer)',
  'public.tag_mutate(text,uuid,text,uuid)',
  'public.note_tag_mutate(uuid,uuid,bigint,boolean,uuid)',
  'public.preference_set(uuid,text,text,boolean,uuid)',
  'public.preference_list(text,uuid,integer)',
  'public.note_archive(uuid,bigint,boolean,uuid)',
  'public.resource_duplicate(uuid,text,bigint,uuid,boolean,uuid)',
  'public.trash_list(text,uuid,integer)',
  'public.trash_purge(uuid,bigint,boolean,uuid)',
  'public.resource_search_page(text,text,uuid,text,uuid,boolean,boolean,boolean,text,uuid,boolean,integer,boolean)',
  'public.attachment_preflight(uuid,bigint)',
  'public.attachment_stage(uuid,bigint,uuid,text,bigint,bytea)',
  'public.attachment_publish(uuid,bigint,uuid,uuid)',
  'public.attachment_read(uuid)',
  'public.attachment_list(uuid,uuid,integer)',
  'public.attachment_remove(uuid,bigint,uuid)',
  'public.storage_cleanup_due()',
  'public.storage_cleanup_result(uuid,boolean)'];
actual oid[]; wanted oid[];
BEGIN
 IF EXISTS(SELECT 1 FROM pg_roles WHERE rolname IN ('notes_runtime','notes_migrator','rauthy_service') AND (rolsuper OR rolbypassrls OR rolcreaterole OR rolcreatedb OR rolreplication OR rolinherit OR NOT rolcanlogin)) OR
    (SELECT count(*) FROM pg_roles WHERE rolname IN ('notes_runtime','notes_migrator','rauthy_service'))<>3 OR
    EXISTS(SELECT 1 FROM pg_auth_members m JOIN pg_roles r ON r.oid=m.member WHERE r.rolname IN ('notes_runtime','notes_migrator','rauthy_service')) THEN
   RAISE EXCEPTION 'unexpected role capabilities or membership'; END IF;
 IF has_schema_privilege('notes_runtime','public','CREATE') OR has_schema_privilege('rauthy_service','public','USAGE') OR
    has_database_privilege('notes_runtime','notes_service','TEMP') OR has_database_privilege('notes_runtime','rauthy','CONNECT') OR
    has_database_privilege('notes_migrator','rauthy','CONNECT') OR has_database_privilege('rauthy_service','notes_service','CONNECT') THEN
   RAISE EXCEPTION 'unexpected schema or database privilege'; END IF;
 SELECT array_agg(p.oid ORDER BY p.oid) INTO actual FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname='public' AND has_function_privilege('notes_runtime',p.oid,'EXECUTE');
 SELECT array_agg(to_regprocedure(f)::oid ORDER BY to_regprocedure(f)::oid) INTO wanted FROM unnest(expected) f;
 IF array_position(wanted,NULL::oid) IS NOT NULL OR actual IS DISTINCT FROM wanted THEN RAISE EXCEPTION 'runtime function privilege allowlist drift'; END IF;
 IF EXISTS(SELECT 1 FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname='public' AND p.prosecdef AND
   (p.proowner<>'notes_migrator'::regrole OR NOT EXISTS(SELECT 1 FROM unnest(p.proconfig) config WHERE replace(config,' ','')='search_path=pg_catalog,public,pg_temp') OR
    EXISTS(SELECT 1 FROM aclexplode(coalesce(p.proacl,acldefault('f',p.proowner))) a WHERE a.grantee=0 AND a.privilege_type='EXECUTE'))) THEN
   RAISE EXCEPTION 'unsafe SECURITY DEFINER owner, path or public execution'; END IF;
 IF EXISTS(SELECT 1 FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND c.relname IN ('resources','collections','notes','note_revisions','shares','share_recipients','attachments','revision_attachments','storage_jobs','tags','note_tags','user_resource_preferences') AND
   (NOT c.relrowsecurity OR c.relowner<>'notes_migrator'::regrole OR has_table_privilege('notes_runtime',c.oid,'INSERT,UPDATE,DELETE,TRUNCATE,TRIGGER,REFERENCES') OR has_any_column_privilege('notes_runtime',c.oid,'INSERT,UPDATE,REFERENCES') OR
    (c.relname IN ('notes','collections','note_revisions') AND NOT c.relforcerowsecurity))) THEN
   RAISE EXCEPTION 'resource table write boundary or RLS drift'; END IF;
 IF EXISTS(SELECT 1 FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND c.relname IN ('shares','share_recipients','attachments','revision_attachments','storage_jobs','tags','note_tags','user_resource_preferences') AND (has_table_privilege('notes_runtime',c.oid,'SELECT') OR has_any_column_privilege('notes_runtime',c.oid,'SELECT'))) THEN RAISE EXCEPTION 'private table read privilege drift'; END IF;
END $$;
ROLLBACK;
\echo PASS role capabilities, function allowlist, definer settings and RLS boundaries
