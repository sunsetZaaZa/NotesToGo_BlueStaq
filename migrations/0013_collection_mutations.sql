CREATE FUNCTION public.collection_create(title text, details text, parent_id uuid, accept_inherited boolean, request_id uuid) RETURNS uuid
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid := public.collection_write_actor(); owner_key uuid := actor; parent_row public.resources; result_id uuid;
BEGIN
    IF title IS NULL OR length(btrim(title)) NOT BETWEEN 1 AND 512 OR length(title)>512 OR details IS NULL OR length(details)>8192 THEN RAISE SQLSTATE 'P0400'; END IF;
    IF parent_id IS NOT NULL THEN
        parent_row := public.collection_require(parent_id,129);
        owner_key := parent_row.owner_id;
        IF cardinality(public.acl_active_path(parent_id))>=32 OR public.collection_path_archived(parent_id) THEN RAISE SQLSTATE 'P0422'; END IF;
        IF public.collection_new_exposure(parent_id,NULL) AND accept_inherited IS DISTINCT FROM true THEN RAISE SQLSTATE 'P0412'; END IF;
    END IF;
    INSERT INTO public.resources(kind,owner_id,created_by,parent_collection_id) VALUES('collection',owner_key,actor,parent_id) RETURNING id INTO result_id;
    INSERT INTO public.collections(resource_id,name,description) VALUES(result_id,title,details);
    PERFORM public.collection_audit('collection.create',result_id,request_id);
    RETURN result_id;
END $$;

CREATE FUNCTION public.collection_update(target uuid, expected bigint, title text, details text, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid := public.collection_write_actor();
BEGIN
    IF expected IS NULL OR (title IS NULL AND details IS NULL) OR (title IS NOT NULL AND (length(btrim(title))<1 OR length(title)>512)) OR length(details)>8192 THEN RAISE SQLSTATE 'P0400'; END IF;
    PERFORM public.collection_require(target,3,expected);
    UPDATE public.collections SET name=coalesce(title,name),description=coalesce(details,description) WHERE resource_id=target;
    UPDATE public.resources SET version=version+1,updated_at=now() WHERE id=target;
    PERFORM public.collection_audit('collection.update',target,request_id);
END $$;

CREATE FUNCTION public.collection_move(target uuid, expected bigint, destination uuid, confirm_exposure boolean, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid := public.collection_write_actor(); r public.resources; dest public.resources; ids uuid[]; old_path uuid[]; dest_depth integer:=0; tree_depth integer; exposure boolean;
BEGIN
    r := public.collection_require(target,3);
    IF actor<>r.owner_id THEN
        IF r.parent_collection_id IS NULL OR destination IS NULL OR (public.acl_mask(r.parent_collection_id)&513)<>513 THEN RAISE SQLSTATE 'P0403'; END IF;
    END IF;
    IF destination IS NOT NULL THEN
        dest := public.collection_require(destination,513);
        IF dest.owner_id<>r.owner_id OR public.collection_path_archived(destination) THEN RAISE SQLSTATE 'P0422'; END IF;
        dest_depth := cardinality(public.acl_active_path(destination));
    END IF;
    IF expected IS NULL OR expected<1 THEN RAISE SQLSTATE 'P0400'; END IF;
    IF r.version<>expected THEN RAISE SQLSTATE 'P0409'; END IF;
    IF destination IS NOT DISTINCT FROM r.parent_collection_id THEN RETURN; END IF;
    ids := public.collection_subtree(target);
    IF destination=ANY(ids) THEN RAISE SQLSTATE 'P0422'; END IF;
    WITH RECURSIVE tree(id,depth,path) AS (
        SELECT target,1,ARRAY[target] UNION ALL
        SELECT child.id,t.depth+1,array_append(t.path,child.id) FROM tree t JOIN public.resources child ON child.parent_collection_id=t.id
         WHERE child.kind='collection' AND NOT child.id=ANY(t.path) AND t.depth<=32
    ) SELECT max(depth) INTO tree_depth FROM tree;
    IF dest_depth+tree_depth>32 THEN RAISE SQLSTATE 'P0422'; END IF;
    old_path := public.acl_active_path(target);
    exposure := public.collection_new_exposure(destination,old_path);
    IF exposure AND actor<>r.owner_id THEN RAISE SQLSTATE 'P0403'; END IF;
    IF exposure AND confirm_exposure IS DISTINCT FROM true THEN RAISE SQLSTATE 'P0412'; END IF;
    -- Seal invalid old paths before changing ancestry, then seal newly invalid paths.
    PERFORM public.collection_revoke_grants(ids,false,request_id);
    UPDATE public.resources SET parent_collection_id=destination,version=version+1,updated_at=now() WHERE id=target;
    PERFORM public.collection_revoke_grants(ids,false,request_id);
    PERFORM public.collection_audit('collection.move',target,request_id,jsonb_build_object('confirmedExposure',exposure));
END $$;

CREATE FUNCTION public.collection_archive(target uuid, expected bigint, archive_state boolean, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid := public.collection_write_actor(); r public.resources;
BEGIN
    IF expected IS NULL OR archive_state IS NULL THEN RAISE SQLSTATE 'P0400'; END IF;
    r := public.collection_require(target,3,expected);
    IF (r.archived_at IS NOT NULL)=archive_state THEN RETURN; END IF;
    UPDATE public.resources SET archived_at=CASE WHEN archive_state THEN now() ELSE NULL END,version=version+1,updated_at=now() WHERE id=target;
    PERFORM public.collection_audit(CASE WHEN archive_state THEN 'collection.archive' ELSE 'collection.unarchive' END,target,request_id);
END $$;
REVOKE ALL ON FUNCTION public.collection_create(text,text,uuid,boolean,uuid),public.collection_update(uuid,bigint,text,text,uuid),public.collection_move(uuid,bigint,uuid,boolean,uuid),public.collection_archive(uuid,bigint,boolean,uuid) FROM PUBLIC,notes_runtime;
GRANT EXECUTE ON FUNCTION public.collection_create(text,text,uuid,boolean,uuid),public.collection_update(uuid,bigint,text,text,uuid),public.collection_move(uuid,bigint,uuid,boolean,uuid),public.collection_archive(uuid,bigint,boolean,uuid) TO notes_runtime;
