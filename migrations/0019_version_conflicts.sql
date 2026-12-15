-- Preserve existing authorization checks; include only authorized version numbers in conflict errors.


CREATE OR REPLACE FUNCTION public.collection_require(target uuid, required integer, expected bigint DEFAULT NULL) RETURNS public.resources
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE r public.resources; mask integer;
BEGIN
    mask := public.acl_mask(target);
    SELECT * INTO r FROM public.resources WHERE id=target AND kind='collection';
    IF NOT FOUND OR (mask & 1)=0 THEN RAISE SQLSTATE 'P0404'; END IF;
    IF (mask & required)<>required THEN RAISE SQLSTATE 'P0403'; END IF;
    IF expected IS NOT NULL THEN
        IF expected<1 THEN RAISE SQLSTATE 'P0400'; END IF;
        IF r.version<>expected THEN RAISE SQLSTATE 'P0409' USING MESSAGE=format('%s:%s',expected,r.version); END IF;
    END IF;
    RETURN r;
END $$;

CREATE OR REPLACE FUNCTION public.collection_move(target uuid, expected bigint, destination uuid, confirm_exposure boolean, request_id uuid) RETURNS void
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
    IF r.version<>expected THEN RAISE SQLSTATE 'P0409' USING MESSAGE=format('%s:%s',expected,r.version); END IF;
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

CREATE OR REPLACE FUNCTION public.collection_delete(target uuid, expected bigint, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid := public.collection_write_actor(); r public.resources; ids uuid[]; batch uuid:=gen_random_uuid();
BEGIN
    r := public.collection_require(target,1);
    IF actor<>r.owner_id AND (r.parent_collection_id IS NULL OR (public.acl_mask(r.parent_collection_id)&257)<>257) THEN RAISE SQLSTATE 'P0403'; END IF;
    IF expected IS NULL OR expected<1 THEN RAISE SQLSTATE 'P0400'; END IF;
    IF r.version<>expected THEN RAISE SQLSTATE 'P0409' USING MESSAGE=format('%s:%s',expected,r.version); END IF;
    -- Only live descendants. Previously trashed subtrees keep their own batch.
    WITH RECURSIVE tree(id) AS (SELECT target UNION SELECT c.id FROM public.resources c JOIN tree t ON c.parent_collection_id=t.id WHERE c.deleted_at IS NULL)
        SELECT array_agg(id) INTO ids FROM tree;
    -- Invalid grants must not become valid after restoration; valid grants go dormant.
    PERFORM public.collection_revoke_grants(ids,false,request_id);
    UPDATE public.resources SET deleted_at=now(),deletion_batch_id=batch,version=version+1,updated_at=now() WHERE id=ANY(ids);
    PERFORM public.collection_snapshot_notes(ids,actor);
    PERFORM public.collection_audit('collection.delete',target,request_id,jsonb_build_object('batchId',batch,'count',cardinality(ids)));
END $$;

CREATE OR REPLACE FUNCTION public.collection_restore(target uuid, expected bigint, confirm_exposure boolean, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid := public.collection_write_actor(); r public.resources; ids uuid[]; exposure boolean;
BEGIN
    SELECT * INTO r FROM public.resources WHERE id=target AND kind='collection' AND owner_id=actor AND deleted_at IS NOT NULL;
    IF NOT FOUND THEN RAISE SQLSTATE 'P0404'; END IF;
    IF expected IS NULL OR expected<1 THEN RAISE SQLSTATE 'P0400'; END IF;
    IF r.version<>expected THEN RAISE SQLSTATE 'P0409' USING MESSAGE=format('%s:%s',expected,r.version); END IF;
    IF r.parent_collection_id IS NOT NULL AND (public.acl_active_path(r.parent_collection_id) IS NULL OR public.collection_path_archived(r.parent_collection_id)) THEN RAISE SQLSTATE 'P0422'; END IF;
    exposure := public.collection_new_exposure(r.parent_collection_id,NULL);
    IF exposure AND confirm_exposure IS DISTINCT FROM true THEN RAISE SQLSTATE 'P0412'; END IF;
    WITH RECURSIVE tree(id) AS (SELECT target UNION SELECT c.id FROM public.resources c JOIN tree t ON c.parent_collection_id=t.id WHERE c.deletion_batch_id=r.deletion_batch_id)
        SELECT array_agg(id) INTO ids FROM tree;
    -- Restore tentatively in this transaction; revalidate dormant grant chains.
    -- Any missing confirmation rolls back both visibility and grant changes.
    UPDATE public.resources SET deleted_at=NULL,deletion_batch_id=NULL,version=version+1,updated_at=now() WHERE id=ANY(ids);
    PERFORM public.collection_revoke_grants(ids,false,request_id);
    exposure := exposure OR EXISTS (SELECT 1 FROM public.shares s JOIN public.share_recipients g ON g.share_id=s.id
        WHERE s.resource_id=ANY(ids) AND public.acl_grant_mask(g.id,g.recipient_id,s.resource_id)>0);
    IF exposure AND confirm_exposure IS DISTINCT FROM true THEN RAISE SQLSTATE 'P0412'; END IF;
    PERFORM public.collection_snapshot_notes(ids,actor);
    PERFORM public.collection_audit('collection.restore',target,request_id,jsonb_build_object('count',cardinality(ids),'confirmedExposure',exposure));
END $$;

CREATE OR REPLACE FUNCTION public.note_require(target uuid, required integer, expected bigint) RETURNS public.resources
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE r public.resources; mask integer;
BEGIN
    mask := public.acl_mask(target);
    SELECT * INTO r FROM public.resources WHERE id=target AND kind='note';
    IF NOT FOUND OR (mask & 1)=0 THEN RAISE SQLSTATE 'P0404'; END IF;
    IF (mask & required)<>required THEN RAISE SQLSTATE 'P0403'; END IF;
    IF expected IS NULL OR expected<1 THEN RAISE SQLSTATE 'P0400'; END IF;
    IF r.version<>expected THEN RAISE SQLSTATE 'P0409' USING MESSAGE=format('%s:%s',expected,r.version); END IF;
    RETURN r;
END $$;

CREATE OR REPLACE FUNCTION public.note_restore(target uuid, expected bigint, confirm_exposure boolean, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid := public.collection_write_actor(); r public.resources; exposure boolean;
BEGIN
    SELECT * INTO r FROM public.resources WHERE id=target AND kind='note' AND owner_id=actor AND deleted_at IS NOT NULL;
    IF NOT FOUND THEN RAISE SQLSTATE 'P0404'; END IF;
    IF expected IS NULL OR expected<1 THEN RAISE SQLSTATE 'P0400'; END IF;
    IF r.version<>expected THEN RAISE SQLSTATE 'P0409' USING MESSAGE=format('%s:%s',expected,r.version); END IF;
    IF r.parent_collection_id IS NOT NULL AND (public.acl_active_path(r.parent_collection_id) IS NULL OR public.collection_path_archived(r.parent_collection_id)) THEN RAISE SQLSTATE 'P0422'; END IF;
    exposure := public.collection_new_exposure(r.parent_collection_id,NULL);
    UPDATE public.resources SET deleted_at=NULL,deletion_batch_id=NULL,version=version+1,updated_at=now() WHERE id=target;
    PERFORM public.collection_revoke_grants(ARRAY[target],false,request_id);
    exposure := exposure OR EXISTS (SELECT 1 FROM public.shares s JOIN public.share_recipients g ON g.share_id=s.id
        WHERE s.resource_id=target AND public.acl_grant_mask(g.id,g.recipient_id,target)>0);
    IF exposure AND confirm_exposure IS DISTINCT FROM true THEN RAISE SQLSTATE 'P0412'; END IF;
    PERFORM public.collection_snapshot_notes(ARRAY[target],actor);
    PERFORM public.collection_audit('note.restore',target,request_id,jsonb_build_object('confirmedExposure',exposure));
END $$;
