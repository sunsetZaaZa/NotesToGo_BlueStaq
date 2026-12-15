CREATE FUNCTION public.note_move(target uuid, expected bigint, destination uuid, confirm_exposure boolean, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid := public.collection_write_actor(); r public.resources; dest public.resources; exposure boolean;
BEGIN
    r := public.note_require(target,3,expected);
    IF actor<>r.owner_id AND (r.parent_collection_id IS NULL OR destination IS NULL OR (public.acl_mask(r.parent_collection_id)&513)<>513) THEN RAISE SQLSTATE 'P0403'; END IF;
    IF destination IS NOT NULL THEN
        dest := public.collection_require(destination,513);
        IF dest.owner_id<>r.owner_id OR public.collection_path_archived(destination) THEN RAISE SQLSTATE 'P0422'; END IF;
    END IF;
    IF destination IS NOT DISTINCT FROM r.parent_collection_id THEN RETURN; END IF;
    exposure := public.collection_new_exposure(destination,public.acl_active_path(target));
    IF exposure AND actor<>r.owner_id THEN RAISE SQLSTATE 'P0403'; END IF;
    IF exposure AND confirm_exposure IS DISTINCT FROM true THEN RAISE SQLSTATE 'P0412'; END IF;
    PERFORM public.collection_revoke_grants(ARRAY[target],false,request_id);
    UPDATE public.resources SET parent_collection_id=destination,version=version+1,updated_at=now() WHERE id=target;
    PERFORM public.collection_revoke_grants(ARRAY[target],false,request_id);
    PERFORM public.collection_snapshot_notes(ARRAY[target],actor);
    PERFORM public.collection_audit('note.move',target,request_id,jsonb_build_object('confirmedExposure',exposure));
END $$;

CREATE FUNCTION public.note_delete(target uuid, expected bigint, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid := public.collection_write_actor(); r public.resources;
BEGIN
    r := public.note_require(target,1,expected);
    IF actor<>r.owner_id AND (r.parent_collection_id IS NULL OR (public.acl_mask(r.parent_collection_id)&257)<>257) THEN RAISE SQLSTATE 'P0403'; END IF;
    PERFORM public.collection_revoke_grants(ARRAY[target],false,request_id);
    UPDATE public.resources SET deleted_at=now(),deletion_batch_id=gen_random_uuid(),version=version+1,updated_at=now() WHERE id=target;
    PERFORM public.collection_snapshot_notes(ARRAY[target],actor);
    PERFORM public.collection_audit('note.delete',target,request_id);
END $$;

CREATE FUNCTION public.note_restore(target uuid, expected bigint, confirm_exposure boolean, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid := public.collection_write_actor(); r public.resources; exposure boolean;
BEGIN
    SELECT * INTO r FROM public.resources WHERE id=target AND kind='note' AND owner_id=actor AND deleted_at IS NOT NULL;
    IF NOT FOUND THEN RAISE SQLSTATE 'P0404'; END IF;
    IF expected IS NULL OR expected<1 THEN RAISE SQLSTATE 'P0400'; END IF;
    IF r.version<>expected THEN RAISE SQLSTATE 'P0409'; END IF;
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
REVOKE ALL ON FUNCTION public.note_move(uuid,bigint,uuid,boolean,uuid),public.note_delete(uuid,bigint,uuid),public.note_restore(uuid,bigint,boolean,uuid) FROM PUBLIC,notes_runtime;
GRANT EXECUTE ON FUNCTION public.note_move(uuid,bigint,uuid,boolean,uuid),public.note_delete(uuid,bigint,uuid),public.note_restore(uuid,bigint,boolean,uuid) TO notes_runtime;
