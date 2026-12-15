-- Preserve contiguous note snapshots for subtree lifecycle changes. Attachment
-- references are carried forward, never copied to a new note identity.
CREATE FUNCTION public.collection_snapshot_notes(ids uuid[], actor uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
BEGIN
    INSERT INTO public.note_revisions(note_id,version,title,content_format,content,content_schema_version,author_id)
    SELECT r.id,r.version,n.title,n.content_format,n.content,n.content_schema_version,actor
      FROM public.resources r JOIN public.notes n ON n.resource_id=r.id WHERE r.id=ANY(ids);
    INSERT INTO public.revision_attachments(note_id,version,attachment_id)
    SELECT r.id,r.version,a.attachment_id FROM public.resources r JOIN public.revision_attachments a ON a.note_id=r.id AND a.version=r.version-1
      WHERE r.id=ANY(ids);
END $$;

CREATE FUNCTION public.collection_delete(target uuid, expected bigint, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid := public.collection_write_actor(); r public.resources; ids uuid[]; batch uuid:=gen_random_uuid();
BEGIN
    r := public.collection_require(target,1);
    IF actor<>r.owner_id AND (r.parent_collection_id IS NULL OR (public.acl_mask(r.parent_collection_id)&257)<>257) THEN RAISE SQLSTATE 'P0403'; END IF;
    IF expected IS NULL OR expected<1 THEN RAISE SQLSTATE 'P0400'; END IF;
    IF r.version<>expected THEN RAISE SQLSTATE 'P0409'; END IF;
    -- Only live descendants. Previously trashed subtrees keep their own batch.
    WITH RECURSIVE tree(id) AS (SELECT target UNION SELECT c.id FROM public.resources c JOIN tree t ON c.parent_collection_id=t.id WHERE c.deleted_at IS NULL)
        SELECT array_agg(id) INTO ids FROM tree;
    -- Invalid grants must not become valid after restoration; valid grants go dormant.
    PERFORM public.collection_revoke_grants(ids,false,request_id);
    UPDATE public.resources SET deleted_at=now(),deletion_batch_id=batch,version=version+1,updated_at=now() WHERE id=ANY(ids);
    PERFORM public.collection_snapshot_notes(ids,actor);
    PERFORM public.collection_audit('collection.delete',target,request_id,jsonb_build_object('batchId',batch,'count',cardinality(ids)));
END $$;

CREATE FUNCTION public.collection_restore(target uuid, expected bigint, confirm_exposure boolean, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid := public.collection_write_actor(); r public.resources; ids uuid[]; exposure boolean;
BEGIN
    SELECT * INTO r FROM public.resources WHERE id=target AND kind='collection' AND owner_id=actor AND deleted_at IS NOT NULL;
    IF NOT FOUND THEN RAISE SQLSTATE 'P0404'; END IF;
    IF expected IS NULL OR expected<1 THEN RAISE SQLSTATE 'P0400'; END IF;
    IF r.version<>expected THEN RAISE SQLSTATE 'P0409'; END IF;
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
REVOKE ALL ON FUNCTION public.collection_snapshot_notes(uuid[],uuid),public.collection_delete(uuid,bigint,uuid),public.collection_restore(uuid,bigint,boolean,uuid) FROM PUBLIC,notes_runtime;
GRANT EXECUTE ON FUNCTION public.collection_delete(uuid,bigint,uuid),public.collection_restore(uuid,bigint,boolean,uuid) TO notes_runtime;
