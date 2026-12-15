-- The reserved attachment:UUID token is recognized literally in Markdown.
-- Rich text uses typed image/attachment nodes with an attrs.id UUID.
CREATE FUNCTION public.attachment_refs(format_arg text,body jsonb) RETURNS SETOF uuid
LANGUAGE sql IMMUTABLE SET search_path=pg_catalog,public,pg_temp AS $$
 WITH RECURSIVE nodes(node) AS (
   SELECT body WHERE format_arg='rich_text'
   UNION ALL SELECT child FROM nodes n CROSS JOIN LATERAL jsonb_array_elements(CASE WHEN jsonb_typeof(n.node->'content')='array' THEN n.node->'content' ELSE '[]'::jsonb END) c(child)
 ) SELECT DISTINCT key::uuid FROM (
  SELECT m[1] AS key FROM regexp_matches(CASE WHEN format_arg='markdown' THEN body->>'text' ELSE '' END,'attachment:([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})','g') AS m
  UNION ALL SELECT node->'attrs'->>'id' FROM nodes WHERE node->>'type' IN ('attachment','image')
 ) k
$$;
-- Fail closed on cross-note, pending or deleted attachment references. This
-- trigger covers every revision producer, including lifecycle and duplication.
CREATE FUNCTION public.attachment_snapshot_refs() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
BEGIN
 IF EXISTS(SELECT 1 FROM public.attachment_refs(NEW.content_format,NEW.content) x(id) WHERE NOT EXISTS(SELECT 1 FROM public.attachments a WHERE a.id=x.id AND a.note_id=NEW.note_id AND a.state='ready')) THEN RAISE SQLSTATE 'P0424'; END IF;
 INSERT INTO public.revision_attachments(note_id,version,attachment_id)
 SELECT NEW.note_id,NEW.version,x.id FROM public.attachment_refs(NEW.content_format,NEW.content) x(id);
 RETURN NEW;
END $$;
-- Prior versions predate managed references; do not infer references in them.
CREATE TRIGGER revision_attachment_refs AFTER INSERT ON public.note_revisions FOR EACH ROW EXECUTE FUNCTION public.attachment_snapshot_refs();
CREATE OR REPLACE FUNCTION public.collection_snapshot_notes(ids uuid[], actor uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
BEGIN
 INSERT INTO public.note_revisions(note_id,version,title,content_format,content,content_schema_version,author_id)
 SELECT r.id,r.version,n.title,n.content_format,n.content,n.content_schema_version,actor FROM public.resources r JOIN public.notes n ON n.resource_id=r.id WHERE r.id=ANY(ids);
END $$;
CREATE OR REPLACE FUNCTION public.note_restore_revision(target uuid, source_version bigint, expected bigint, search_arg text, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid:=public.collection_write_actor(); r public.resources; source public.note_revisions;
BEGIN
 r:=public.note_require(target,7,expected);
 IF source_version IS NULL OR source_version<1 OR source_version=r.version THEN RAISE SQLSTATE 'P0400'; END IF;
 SELECT * INTO source FROM public.note_revisions WHERE note_id=target AND version=source_version;
 IF NOT FOUND THEN RAISE SQLSTATE 'P0404'; END IF;
 IF EXISTS(SELECT 1 FROM public.attachment_refs(source.content_format,source.content) x(id) WHERE NOT EXISTS(SELECT 1 FROM public.revision_attachments v JOIN public.attachments a ON a.id=v.attachment_id WHERE v.note_id=target AND v.version=source_version AND v.attachment_id=x.id AND a.state IN ('ready','deleted'))) THEN RAISE SQLSTATE 'P0424'; END IF;
 UPDATE public.attachments SET state='ready',updated_at=now() WHERE note_id=target AND state='deleted' AND id IN (SELECT attachment_id FROM public.revision_attachments WHERE note_id=target AND version=source_version);
 PERFORM public.note_validate(source.title,source.content_format,source.content_schema_version,source.content,search_arg);
 UPDATE public.notes SET title=source.title,content_format=source.content_format,content_schema_version=source.content_schema_version,content=source.content,search_text=search_arg WHERE resource_id=target;
 UPDATE public.resources SET version=version+1,updated_at=now() WHERE id=target;
 INSERT INTO public.note_revisions(note_id,version,title,content_format,content,content_schema_version,author_id,restored_from_version) VALUES(target,r.version+1,source.title,source.content_format,source.content,source.content_schema_version,actor,source_version);
 PERFORM public.collection_audit('note.revision.restore',target,request_id,jsonb_build_object('restoredFromVersion',source_version,'version',r.version+1));
END $$;
REVOKE ALL ON FUNCTION public.attachment_refs(text,jsonb),public.attachment_snapshot_refs() FROM PUBLIC,notes_runtime;
