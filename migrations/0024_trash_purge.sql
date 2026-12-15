CREATE FUNCTION public.trash_list(target_kind text,after_id uuid,page_size integer) RETURNS SETOF jsonb
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
BEGIN
 IF public.acl_actor() IS NULL THEN RAISE SQLSTATE 'P0403'; END IF;
 IF (target_kind IS NOT NULL AND target_kind NOT IN ('note','collection')) OR page_size IS NULL OR page_size NOT BETWEEN 1 AND 101 THEN RAISE SQLSTATE 'P0400'; END IF;
 RETURN QUERY SELECT jsonb_build_object('id',r.id,'kind',r.kind,'name',coalesce(n.title,c.name),'parentId',r.parent_collection_id,'version',r.version,'deletedAt',r.deleted_at,'deletionBatchId',r.deletion_batch_id)
 FROM public.resources r LEFT JOIN public.notes n ON n.resource_id=r.id LEFT JOIN public.collections c ON c.resource_id=r.id
 WHERE r.owner_id=public.acl_actor() AND r.deleted_at IS NOT NULL AND (target_kind IS NULL OR r.kind=target_kind) AND (after_id IS NULL OR r.id>after_id) ORDER BY r.id LIMIT page_size;
END $$;
CREATE FUNCTION public.trash_purge(target uuid,expected bigint,confirmed boolean,request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid:=public.collection_write_actor(); r public.resources; ids uuid[]; grants uuid[]; external_shares uuid[];
BEGIN
 SELECT * INTO r FROM public.resources WHERE id=target AND owner_id=actor AND deleted_at IS NOT NULL;
 IF NOT FOUND THEN RAISE SQLSTATE 'P0404'; END IF;
 IF expected IS NULL OR expected<1 OR confirmed IS DISTINCT FROM true THEN RAISE SQLSTATE 'P0400'; END IF;
 IF r.version<>expected THEN RAISE SQLSTATE 'P0409' USING MESSAGE=format('%s:%s',expected,r.version); END IF;
 ids:=public.collection_subtree(target);
 -- Confirmation covers the entire physical subtree, including older trash batches.
 IF EXISTS(SELECT 1 FROM public.resources WHERE id=ANY(ids) AND (owner_id<>actor OR deleted_at IS NULL)) THEN RAISE SQLSTATE 'P0422'; END IF;
 -- NOTE-12 will durably enqueue physical attachment deletion. Never orphan files.
 IF EXISTS(SELECT 1 FROM public.attachments WHERE note_id=ANY(ids)) THEN RAISE SQLSTATE 'P0423'; END IF;
 PERFORM public.collection_revoke_grants(ids,true,request_id);
 WITH RECURSIVE lineage(id) AS (
   SELECT g.id FROM public.share_recipients g JOIN public.shares s ON s.id=g.share_id WHERE s.resource_id=ANY(ids)
   UNION SELECT g.id FROM public.share_recipients g JOIN lineage l ON g.source_grant_id=l.id
 ) SELECT array_agg(id) INTO grants FROM lineage;
 -- Out-of-scope historical descendants cannot retain a dangling source FK.
 -- Remove only these lineage edges, never independent grants on surviving resources.
 IF EXISTS(SELECT 1 FROM public.share_recipients WHERE id=ANY(grants) AND revoked_at IS NULL) THEN RAISE SQLSTATE 'P0422'; END IF;
 SELECT array_agg(DISTINCT s.id) INTO external_shares FROM public.share_recipients g JOIN public.shares s ON s.id=g.share_id WHERE g.id=ANY(grants) AND NOT s.resource_id=ANY(ids);
 INSERT INTO public.audit_events(actor_id,action,resource_id,share_id,metadata,correlation_id)
 SELECT actor,'share.purge_lineage',s.resource_id,s.id,jsonb_build_object('grantId',g.id,'sourceGrantId',g.source_grant_id),request_id FROM public.share_recipients g JOIN public.shares s ON s.id=g.share_id WHERE g.id=ANY(grants);
 DELETE FROM public.share_recipients WHERE id=ANY(grants);
 UPDATE public.shares SET version=version+1,updated_at=now() WHERE id=ANY(external_shares);
 DELETE FROM public.shares WHERE resource_id=ANY(ids);
 DELETE FROM public.user_resource_preferences WHERE resource_id=ANY(ids);
 DELETE FROM public.note_tags WHERE note_id=ANY(ids);
 DELETE FROM public.note_revisions WHERE note_id=ANY(ids);
 DELETE FROM public.notes WHERE resource_id=ANY(ids);
 DELETE FROM public.collections WHERE resource_id=ANY(ids);
 DELETE FROM public.resources WHERE id=ANY(ids);
 PERFORM public.collection_audit('resource.purge',target,request_id,jsonb_build_object('count',cardinality(ids)));
END $$;
REVOKE ALL ON FUNCTION public.trash_list(text,uuid,integer),public.trash_purge(uuid,bigint,boolean,uuid) FROM PUBLIC,notes_runtime;
GRANT EXECUTE ON FUNCTION public.trash_list(text,uuid,integer),public.trash_purge(uuid,bigint,boolean,uuid) TO notes_runtime;
