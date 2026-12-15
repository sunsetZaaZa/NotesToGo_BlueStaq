-- Restore is content-only. Do not reconstruct ACL, ownership, placement or lifecycle.
CREATE FUNCTION public.note_restore_revision(target uuid, source_version bigint, expected bigint, search_arg text, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid:=public.collection_write_actor(); r public.resources; source public.note_revisions;
BEGIN
    r:=public.note_require(target,7,expected);
    IF source_version IS NULL OR source_version<1 OR source_version>=r.version THEN RAISE SQLSTATE 'P0400'; END IF;
    SELECT * INTO source FROM public.note_revisions WHERE note_id=target AND version=source_version;
    IF NOT FOUND THEN RAISE SQLSTATE 'P0404'; END IF;
    -- Attachment restoration requires NOTE-12's storage qualification. Fail closed
    -- rather than silently dropping historical references or reviving deleted files.
    IF EXISTS(SELECT 1 FROM public.revision_attachments WHERE note_id=target AND version IN (source_version,r.version))
    THEN RAISE SQLSTATE 'P0422' USING MESSAGE='Revision attachment restoration not supported'; END IF;
    PERFORM public.note_validate(source.title,source.content_format,source.content_schema_version,source.content,search_arg);
    UPDATE public.notes SET title=source.title,content_format=source.content_format,content_schema_version=source.content_schema_version,content=source.content,search_text=search_arg WHERE resource_id=target;
    UPDATE public.resources SET version=version+1,updated_at=now() WHERE id=target;
    INSERT INTO public.note_revisions(note_id,version,title,content_format,content,content_schema_version,author_id,restored_from_version)
        VALUES(target,r.version+1,source.title,source.content_format,source.content,source.content_schema_version,actor,source_version);
    PERFORM public.collection_audit('note.revision.restore',target,request_id,jsonb_build_object('restoredFromVersion',source_version,'version',r.version+1));
END $$;
REVOKE ALL ON FUNCTION public.note_restore_revision(uuid,bigint,bigint,text,uuid) FROM PUBLIC,notes_runtime;
GRANT EXECUTE ON FUNCTION public.note_restore_revision(uuid,bigint,bigint,text,uuid) TO notes_runtime;
