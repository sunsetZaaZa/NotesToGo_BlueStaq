-- Note writes follow the same exclusive ACL lock and private helper boundary
-- as collections. Full format validation is performed in the Rust API; these
-- guards additionally enforce the storage envelope and server-owned metadata.
CREATE FUNCTION public.note_require(target uuid, required integer, expected bigint) RETURNS public.resources
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE r public.resources; mask integer;
BEGIN
    mask := public.acl_mask(target);
    SELECT * INTO r FROM public.resources WHERE id=target AND kind='note';
    IF NOT FOUND OR (mask & 1)=0 THEN RAISE SQLSTATE 'P0404'; END IF;
    IF (mask & required)<>required THEN RAISE SQLSTATE 'P0403'; END IF;
    IF expected IS NULL OR expected<1 THEN RAISE SQLSTATE 'P0400'; END IF;
    IF r.version<>expected THEN RAISE SQLSTATE 'P0409'; END IF;
    RETURN r;
END $$;

CREATE FUNCTION public.note_validate(title_arg text, format_arg text, schema_arg integer, content_arg jsonb, search_arg text) RETURNS void
LANGUAGE plpgsql IMMUTABLE SET search_path=pg_catalog,public,pg_temp AS $$
BEGIN
    IF title_arg IS NULL OR length(btrim(title_arg))<1 OR length(title_arg)>512 OR schema_arg IS DISTINCT FROM 1
       OR public.valid_note_content(format_arg,content_arg) IS DISTINCT FROM true
       OR octet_length(content_arg::text)>3145728 OR search_arg IS NULL OR octet_length(search_arg)>131072
    THEN RAISE SQLSTATE 'P0400'; END IF;
END $$;

CREATE FUNCTION public.note_create(title_arg text, format_arg text, schema_arg integer, content_arg jsonb, search_arg text, parent_id uuid, accept_inherited boolean, request_id uuid) RETURNS uuid
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid := public.collection_write_actor(); owner_key uuid := actor; parent_row public.resources; result_id uuid;
BEGIN
    PERFORM public.note_validate(title_arg,format_arg,schema_arg,content_arg,search_arg);
    IF parent_id IS NOT NULL THEN
        parent_row := public.collection_require(parent_id,129);
        owner_key := parent_row.owner_id;
        IF public.collection_path_archived(parent_id) THEN RAISE SQLSTATE 'P0422'; END IF;
        IF public.collection_new_exposure(parent_id,NULL) AND accept_inherited IS DISTINCT FROM true THEN RAISE SQLSTATE 'P0412'; END IF;
    END IF;
    INSERT INTO public.resources(kind,owner_id,created_by,parent_collection_id) VALUES('note',owner_key,actor,parent_id) RETURNING id INTO result_id;
    INSERT INTO public.notes(resource_id,title,content_format,content_schema_version,content,search_text)
        VALUES(result_id,title_arg,format_arg,schema_arg,content_arg,search_arg);
    PERFORM public.collection_snapshot_notes(ARRAY[result_id],actor);
    PERFORM public.collection_audit('note.create',result_id,request_id);
    RETURN result_id;
END $$;

CREATE FUNCTION public.note_update(target uuid, expected bigint, title_arg text, format_arg text, schema_arg integer, content_arg jsonb, search_arg text, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid := public.collection_write_actor(); n public.notes;
BEGIN
    PERFORM public.note_require(target,3,expected);
    IF title_arg IS NULL AND content_arg IS NULL THEN RAISE SQLSTATE 'P0400'; END IF;
    IF content_arg IS NULL AND (format_arg IS NOT NULL OR schema_arg IS NOT NULL OR search_arg IS NOT NULL) THEN RAISE SQLSTATE 'P0400'; END IF;
    IF content_arg IS NOT NULL AND (format_arg IS NULL OR schema_arg IS NULL OR search_arg IS NULL) THEN RAISE SQLSTATE 'P0400'; END IF;
    SELECT * INTO STRICT n FROM public.notes WHERE resource_id=target;
    PERFORM public.note_validate(coalesce(title_arg,n.title),coalesce(format_arg,n.content_format),coalesce(schema_arg,n.content_schema_version),coalesce(content_arg,n.content),coalesce(search_arg,n.search_text));
    UPDATE public.notes SET title=coalesce(title_arg,title),content_format=coalesce(format_arg,content_format),content_schema_version=coalesce(schema_arg,content_schema_version),content=coalesce(content_arg,content),search_text=coalesce(search_arg,search_text) WHERE resource_id=target;
    UPDATE public.resources SET version=version+1,updated_at=now() WHERE id=target;
    PERFORM public.collection_snapshot_notes(ARRAY[target],actor);
    PERFORM public.collection_audit('note.update',target,request_id);
END $$;

REVOKE ALL ON FUNCTION public.note_require(uuid,integer,bigint),public.note_validate(text,text,integer,jsonb,text),public.note_create(text,text,integer,jsonb,text,uuid,boolean,uuid),public.note_update(uuid,bigint,text,text,integer,jsonb,text,uuid) FROM PUBLIC,notes_runtime;
GRANT EXECUTE ON FUNCTION public.note_create(text,text,integer,jsonb,text,uuid,boolean,uuid),public.note_update(uuid,bigint,text,text,integer,jsonb,text,uuid) TO notes_runtime;
