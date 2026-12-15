-- Monotonic propagation uses stored source lineage, even when a scope is in trash.
-- A later upgrade never restores removed rights or revoked edges.
CREATE FUNCTION public.share_cascade(root_id uuid,root_mask integer,request_id uuid) RETURNS uuid[]
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE affected uuid[];
BEGIN
 WITH RECURSIVE chain(id,mask,visited) AS (
  SELECT root_id,root_mask,ARRAY[root_id]
  UNION ALL
  SELECT g.id,CASE WHEN (c.mask&8)=0 THEN 0 ELSE
    g.permissions & c.mask & CASE WHEN (c.mask&16)=0 THEN 999 ELSE 1023 END END,
    array_append(c.visited,g.id)
  FROM chain c JOIN public.share_recipients g ON g.source_grant_id=c.id
  WHERE g.revoked_at IS NULL AND NOT g.id=ANY(c.visited) AND cardinality(c.visited)<16
 ), changes AS (
  SELECT g.id,g.share_id,g.permissions AS old_mask,c.mask AS new_mask
  FROM chain c JOIN public.share_recipients g ON g.id=c.id
  WHERE c.id<>root_id AND g.revoked_at IS NULL AND c.mask<>g.permissions
 ), updated AS (
  UPDATE public.share_recipients g SET permissions=CASE WHEN c.new_mask=0 THEN g.permissions ELSE c.new_mask END,
   revoked_at=CASE WHEN c.new_mask=0 THEN now() ELSE NULL END,updated_at=now()
  FROM changes c WHERE g.id=c.id RETURNING g.id,g.share_id,c.old_mask,c.new_mask
 ), logged AS (
  INSERT INTO public.audit_events(actor_id,action,resource_id,share_id,metadata,correlation_id)
  SELECT public.acl_actor(),CASE WHEN u.new_mask=0 THEN 'share.cascade_revoke' ELSE 'share.cascade_downgrade' END,
   s.resource_id,s.id,jsonb_build_object('grantId',u.id,'oldPermissions',public.share_permission_json(u.old_mask),
    'newPermissions',public.share_permission_json(u.new_mask)),request_id
  FROM updated u JOIN public.shares s ON s.id=u.share_id RETURNING share_id
 ) SELECT coalesce(array_agg(DISTINCT share_id),ARRAY[]::uuid[]) INTO affected FROM logged;
 RETURN affected;
END $$;

-- All operations run under the same exclusive lock as content writes. The
-- runtime can never write share tables directly. Request entries are normalized
-- by Rust to {userId,mask,sourceGrantId}; repeat authority checks here.
CREATE FUNCTION public.share_mutate(op text,target uuid,target_kind text,expected bigint,entries jsonb,member_key uuid,request_id uuid) RETURNS uuid
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid:=public.collection_write_actor(); s public.shares; r public.resources;
 g public.share_recipients; item record; old_mask integer; source_id uuid; ids uuid[]:=ARRAY[]::uuid[];
 affected uuid[]:=ARRAY[]::uuid[]; changed uuid; n integer; share_key uuid; remove_id uuid;
BEGIN
 IF op IS NULL OR op NOT IN ('create','replace','add','edit','remove','revoke','leave') THEN RAISE SQLSTATE 'P0400'; END IF;
 IF op='create' THEN
  SELECT * INTO r FROM public.resources WHERE id=target AND resources.kind=target_kind;
  IF NOT FOUND OR (public.acl_mask(target)&1)=0 THEN RAISE SQLSTATE 'P0404'; END IF;
  IF (public.acl_mask(target)&8)=0 THEN RAISE SQLSTATE 'P0403'; END IF;
  s.id:=gen_random_uuid();s.resource_id:=r.id;s.owner_id:=r.owner_id;s.resource_kind:=r.kind;s.grantor_id:=actor;
 ELSE
  IF op='leave' THEN
   SELECT * INTO g FROM public.share_recipients WHERE id=member_key AND recipient_id=actor AND revoked_at IS NULL;
   IF NOT FOUND THEN RAISE SQLSTATE 'P0404'; END IF;
   SELECT * INTO s FROM public.shares WHERE id=g.share_id AND id=target;
   remove_id:=g.id;
  ELSE
   SELECT * INTO s FROM public.shares WHERE id=target AND (grantor_id=actor OR owner_id=actor);
  END IF;
  IF NOT FOUND OR s.revoked_at IS NOT NULL THEN RAISE SQLSTATE 'P0404'; END IF;
  IF op IN ('replace','add','edit') AND (actor<>s.grantor_id OR (public.acl_mask(s.resource_id)&9)<>9) THEN RAISE SQLSTATE 'P0403'; END IF;
  IF expected IS NULL OR expected<1 THEN RAISE SQLSTATE 'P0400'; END IF;
  IF s.version<>expected THEN RAISE SQLSTATE 'P0409' USING MESSAGE=expected::text||':'||s.version::text; END IF;
 END IF;
 share_key:=s.id;
 IF op IN ('create','replace','add','edit') THEN
  IF entries IS NULL OR jsonb_typeof(entries)<>'array' THEN RAISE SQLSTATE 'P0400'; END IF;
  IF jsonb_array_length(entries)>100 THEN RAISE SQLSTATE 'P0400'; END IF;
  IF (op IN ('create','add','edit') AND jsonb_array_length(entries)=0) OR (op='edit' AND jsonb_array_length(entries)<>1) THEN RAISE SQLSTATE 'P0400'; END IF;
  -- Validate complete request before applying any change. No mutable grant identity.
  FOR item IN SELECT * FROM jsonb_to_recordset(entries) AS x("userId" uuid,mask integer,"sourceGrantId" uuid) LOOP
   IF item."userId" IS NULL OR item.mask IS NULL OR item."userId"=ANY(ids) THEN RAISE SQLSTATE 'P0400'; END IF;
   ids:=array_append(ids,item."userId");
   SELECT * INTO g FROM public.share_recipients WHERE share_id=share_key AND recipient_id=item."userId" AND revoked_at IS NULL;
   IF op='add' AND FOUND THEN RAISE SQLSTATE 'P0409'; END IF;
   IF op='edit' AND NOT FOUND THEN RAISE SQLSTATE 'P0404'; END IF;
   IF FOUND THEN
    IF item."sourceGrantId" IS NOT NULL AND item."sourceGrantId" IS DISTINCT FROM g.source_grant_id THEN RAISE SQLSTATE 'P0400'; END IF;
    source_id:=g.source_grant_id;
   ELSE source_id:=item."sourceGrantId"; END IF;
   IF NOT public.acl_can_delegate(s.resource_id,source_id,item."userId",item.mask) THEN RAISE SQLSTATE 'P0403'; END IF;
  END LOOP;
  IF op='add' THEN
   SELECT count(*) INTO n FROM public.share_recipients WHERE share_id=share_key AND revoked_at IS NULL;
   IF n+cardinality(ids)>100 THEN RAISE SQLSTATE 'P0400'; END IF;
  END IF;
 END IF;
 IF op='create' THEN
  INSERT INTO public.shares(id,resource_id,owner_id,resource_kind,grantor_id) VALUES(s.id,s.resource_id,s.owner_id,s.resource_kind,s.grantor_id);
 END IF;
 IF op='remove' THEN
  SELECT id INTO remove_id FROM public.share_recipients WHERE share_id=share_key AND recipient_id=member_key AND revoked_at IS NULL;
  IF NOT FOUND THEN RAISE SQLSTATE 'P0404'; END IF;
 END IF;
 -- Remove omitted, individually removed, or all recipients. Persist revocation
 -- even when source or destination is currently dormant.
 FOR g IN SELECT * FROM public.share_recipients WHERE share_id=share_key AND revoked_at IS NULL AND
  (op='revoke' OR (op='replace' AND NOT recipient_id=ANY(ids)) OR (op IN ('remove','leave') AND id=remove_id)) LOOP
  UPDATE public.share_recipients SET revoked_at=now(),updated_at=now() WHERE id=g.id;
  affected:=affected||public.share_cascade(g.id,0,request_id);
  INSERT INTO public.audit_events(actor_id,action,resource_id,share_id,metadata,correlation_id)
   VALUES(actor,'share.recipient_revoked',s.resource_id,share_key,jsonb_build_object('grantId',g.id,'userId',g.recipient_id,'oldPermissions',public.share_permission_json(g.permissions)),request_id);
 END LOOP;
 IF op IN ('create','replace','add','edit') THEN
  FOR item IN SELECT * FROM jsonb_to_recordset(entries) AS x("userId" uuid,mask integer,"sourceGrantId" uuid) LOOP
   SELECT * INTO g FROM public.share_recipients WHERE share_id=share_key AND recipient_id=item."userId" AND revoked_at IS NULL;
   IF FOUND THEN
    old_mask:=g.permissions;changed:=g.id;
    IF old_mask=item.mask THEN CONTINUE; END IF;
    UPDATE public.share_recipients SET permissions=item.mask,updated_at=now() WHERE id=g.id;
    affected:=affected||public.share_cascade(g.id,item.mask,request_id);
   ELSE
    old_mask:=0;
    INSERT INTO public.share_recipients(share_id,grantor_id,owner_id,resource_kind,recipient_id,source_grant_id,permissions)
     VALUES(share_key,s.grantor_id,s.owner_id,s.resource_kind,item."userId",item."sourceGrantId",item.mask) RETURNING id INTO changed;
   END IF;
   INSERT INTO public.audit_events(actor_id,action,resource_id,share_id,metadata,correlation_id)
    VALUES(actor,CASE WHEN old_mask=0 THEN 'share.recipient_added' ELSE 'share.recipient_updated' END,s.resource_id,share_key,
    jsonb_build_object('grantId',changed,'userId',item."userId",'sourceGrantId',CASE WHEN old_mask=0 THEN item."sourceGrantId" ELSE g.source_grant_id END,'oldPermissions',public.share_permission_json(old_mask),'newPermissions',public.share_permission_json(item.mask)),request_id);
  END LOOP;
 END IF;
 IF op='revoke' THEN UPDATE public.shares SET revoked_at=now() WHERE id=share_key; END IF;
 -- Version each affected configuration once per mutation, not once per edge.
 WITH bumped AS (
  UPDATE public.shares SET version=version+1,updated_at=now()
  WHERE id=ANY(affected||CASE WHEN op='create' THEN ARRAY[]::uuid[] ELSE ARRAY[share_key] END) RETURNING id,resource_id,version
 ) INSERT INTO public.audit_events(actor_id,action,resource_id,share_id,metadata,correlation_id)
   SELECT actor,CASE WHEN id=share_key THEN 'share.'||op ELSE 'share.cascade' END,resource_id,id,jsonb_build_object('version',version),request_id FROM bumped;
 IF op='create' THEN
  INSERT INTO public.audit_events(actor_id,action,resource_id,share_id,metadata,correlation_id)
   VALUES(actor,'share.create',s.resource_id,share_key,'{"version":1}',request_id);
 END IF;
 RETURN share_key;
END $$;
REVOKE ALL ON FUNCTION public.share_cascade(uuid,integer,uuid),public.share_mutate(text,uuid,text,bigint,jsonb,uuid,uuid) FROM PUBLIC,notes_runtime;
GRANT EXECUTE ON FUNCTION public.share_mutate(text,uuid,text,bigint,jsonb,uuid,uuid) TO notes_runtime;
