-- Share tables remain private. Only actor-bound, bounded projections are public.
CREATE FUNCTION public.share_permission_json(mask integer) RETURNS jsonb
LANGUAGE sql IMMUTABLE SET search_path=pg_catalog,public,pg_temp AS $$
 SELECT jsonb_build_object('read',(mask&1)<>0,'edit',(mask&2)<>0,'readHistory',(mask&4)<>0,
 'share',(mask&8)<>0,'delegateSharing',(mask&16)<>0,'duplicate',(mask&32)<>0,'export',(mask&64)<>0,
 'createChildren',(mask&128)<>0,'deleteChildren',(mask&256)<>0,'moveChildren',(mask&512)<>0)
$$;
CREATE FUNCTION public.share_can_inspect(s public.shares) RETURNS boolean
LANGUAGE sql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
 SELECT coalesce(public.acl_actor()=($1).owner_id OR
 (public.acl_actor()=($1).grantor_id AND (public.acl_mask(($1).resource_id)&9)=9),false)
$$;
CREATE FUNCTION public.share_summary(s public.shares) RETURNS jsonb
LANGUAGE sql STABLE SET search_path=pg_catalog,public,pg_temp AS $$
 SELECT jsonb_build_object('id',($1).id,'resourceId',($1).resource_id,'resourceType',($1).resource_kind,
 'sharedBy',($1).grantor_id,'version',($1).version,'revokedAt',($1).revoked_at,'createdAt',($1).created_at,'updatedAt',($1).updated_at)
$$;
CREATE FUNCTION public.share_get(target uuid) RETURNS jsonb
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE s public.shares;
BEGIN
 SELECT * INTO s FROM public.shares WHERE id=target;
 IF NOT FOUND OR NOT public.share_can_inspect(s) THEN RAISE SQLSTATE 'P0404'; END IF;
 RETURN public.share_summary(s)||jsonb_build_object('recipients',coalesce((SELECT jsonb_agg(
 jsonb_build_object('grantId',g.id,'userId',g.recipient_id,'sourceGrantId',g.source_grant_id,
 'permissions',public.share_permission_json(g.permissions)) ORDER BY g.recipient_id)
 FROM public.share_recipients g WHERE g.share_id=s.id AND g.revoked_at IS NULL AND s.revoked_at IS NULL),'[]'::jsonb));
END $$;
CREATE FUNCTION public.share_list(mode text,target uuid,target_kind text,after_id uuid,page_size integer) RETURNS SETOF jsonb
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid:=public.acl_actor();
BEGIN
 IF actor IS NULL THEN RAISE SQLSTATE 'P0403'; END IF;
 IF page_size IS NULL OR page_size NOT BETWEEN 1 AND 101 THEN RAISE SQLSTATE 'P0400'; END IF;
 IF mode='incoming' THEN
  RETURN QUERY SELECT public.share_summary(s)||jsonb_build_object('id',g.id,'shareId',s.id,'grantId',g.id,
   'permissions',public.share_permission_json(g.permissions),'effectivePermissions',public.share_permission_json(public.acl_mask(s.resource_id)))
   FROM public.share_recipients g JOIN public.shares s ON s.id=g.share_id
   WHERE g.recipient_id=actor AND (after_id IS NULL OR g.id>after_id)
    AND public.acl_grant_mask(g.id,actor,s.resource_id)>0 ORDER BY g.id LIMIT page_size;
 ELSIF mode='outgoing' THEN
  RETURN QUERY SELECT public.share_summary(s) FROM public.shares s WHERE s.grantor_id=actor
   AND public.share_can_inspect(s) AND (after_id IS NULL OR s.id>after_id) ORDER BY s.id LIMIT page_size;
 ELSIF mode='resource' THEN
  IF NOT EXISTS(SELECT 1 FROM public.resources r WHERE r.id=target AND r.kind=target_kind AND (r.owner_id=actor OR (public.acl_mask(r.id)&1)=1)) THEN RAISE SQLSTATE 'P0404'; END IF;
  IF NOT EXISTS(SELECT 1 FROM public.resources r WHERE r.id=target AND (r.owner_id=actor OR (public.acl_mask(r.id)&8)=8)) THEN RAISE SQLSTATE 'P0403'; END IF;
  RETURN QUERY SELECT public.share_summary(s) FROM public.shares s WHERE s.resource_id=target
   AND public.share_can_inspect(s) AND (after_id IS NULL OR s.id>after_id) ORDER BY s.id LIMIT page_size;
 ELSE RAISE SQLSTATE 'P0400'; END IF;
END $$;
CREATE FUNCTION public.share_history(target uuid,after_id uuid,page_size integer) RETURNS SETOF jsonb
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE s public.shares;
BEGIN
 IF page_size IS NULL OR page_size NOT BETWEEN 1 AND 101 THEN RAISE SQLSTATE 'P0400'; END IF;
 SELECT * INTO s FROM public.shares WHERE id=target;
 IF NOT FOUND OR NOT public.share_can_inspect(s) THEN RAISE SQLSTATE 'P0404'; END IF;
 RETURN QUERY SELECT jsonb_build_object('id',a.id,'actorId',a.actor_id,'action',a.action,'metadata',a.metadata,'createdAt',a.created_at,'requestId',a.correlation_id)
 FROM public.audit_events a WHERE a.share_id=target AND (after_id IS NULL OR a.id>after_id) ORDER BY a.id LIMIT page_size;
END $$;
REVOKE ALL ON FUNCTION public.share_permission_json(integer),public.share_can_inspect(public.shares),public.share_summary(public.shares),public.share_get(uuid),public.share_list(text,uuid,text,uuid,integer),public.share_history(uuid,uuid,integer) FROM PUBLIC,notes_runtime;
GRANT EXECUTE ON FUNCTION public.share_get(uuid),public.share_list(text,uuid,text,uuid,integer),public.share_history(uuid,uuid,integer) TO notes_runtime;
