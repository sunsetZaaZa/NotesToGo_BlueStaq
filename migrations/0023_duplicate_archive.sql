CREATE FUNCTION public.note_archive(target uuid, expected bigint, archive_state boolean, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid:=public.collection_write_actor(); r public.resources;
BEGIN
 r:=public.note_require(target,3,expected);
 IF archive_state IS NULL THEN RAISE SQLSTATE 'P0400'; END IF;
 IF (r.archived_at IS NOT NULL)=archive_state THEN RETURN; END IF;
 UPDATE public.resources SET archived_at=CASE WHEN archive_state THEN now() ELSE NULL END,version=version+1,updated_at=now() WHERE id=target;
 PERFORM public.collection_snapshot_notes(ARRAY[target],actor);
 PERFORM public.collection_audit(CASE WHEN archive_state THEN 'note.archive' ELSE 'note.unarchive' END,target,request_id);
END $$;
CREATE FUNCTION public.resource_duplicate(target uuid,target_kind text,expected bigint,destination uuid,confirm_exposure boolean,request_id uuid) RETURNS uuid
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid:=public.collection_write_actor(); r public.resources; dest public.resources; ids uuid[]; mapping jsonb:='{}'; item record; new_id uuid; new_parent uuid; result_id uuid; dest_depth integer:=0; tree_depth integer; exposure boolean;
BEGIN
 IF target_kind='note' THEN r:=public.note_require(target,33,expected);
 ELSIF target_kind='collection' THEN
   IF expected IS NULL THEN RAISE SQLSTATE 'P0400'; END IF;
   r:=public.collection_require(target,33,expected);
 ELSE RAISE SQLSTATE 'P0400'; END IF;
 -- Walk only live descendants; a deleted subtree is not copied. Fail closed
 -- if even one included resource is not readable and duplicable.
 WITH RECURSIVE tree(id,depth,kind) AS (SELECT r.id,1,r.kind UNION ALL SELECT x.id,t.depth+1,x.kind FROM public.resources x JOIN tree t ON x.parent_collection_id=t.id WHERE x.deleted_at IS NULL AND t.depth<34)
 SELECT array_agg(id ORDER BY depth,id),coalesce(max(depth) FILTER(WHERE kind='collection'),0) INTO ids,tree_depth FROM tree;
 IF cardinality(ids)>10000 OR tree_depth>32 THEN RAISE SQLSTATE 'P0422'; END IF;
 IF EXISTS(SELECT 1 FROM unnest(ids) AS x(id) WHERE (public.acl_mask(x.id)&33)<>33) THEN RAISE SQLSTATE 'P0403'; END IF;
 IF EXISTS(SELECT 1 FROM public.attachments WHERE note_id=ANY(ids)) THEN RAISE SQLSTATE 'P0423'; END IF;
 IF destination IS NOT NULL THEN
   dest:=public.collection_require(destination,129);
   IF dest.owner_id<>actor OR public.collection_path_archived(destination) OR destination=ANY(ids) THEN RAISE SQLSTATE 'P0422'; END IF;
   dest_depth:=cardinality(public.acl_active_path(destination));
 END IF;
 IF dest_depth+tree_depth>32 THEN RAISE SQLSTATE 'P0422'; END IF;
 exposure:=public.collection_new_exposure(destination,NULL);
 IF exposure AND r.owner_id<>actor THEN RAISE SQLSTATE 'P0403'; END IF;
 IF exposure AND confirm_exposure IS DISTINCT FROM true THEN RAISE SQLSTATE 'P0412'; END IF;
 -- New identities belong to the caller. Never clone ACLs, tags, preferences,
 -- deletion batches, or old revisions. A fresh snapshot begins at version 1.
 FOR item IN SELECT x.* FROM unnest(ids) WITH ORDINALITY AS u(id,ord) JOIN public.resources x ON x.id=u.id ORDER BY u.ord LOOP
   new_parent:=CASE WHEN item.id=target THEN destination ELSE (mapping->>item.parent_collection_id::text)::uuid END;
   INSERT INTO public.resources(kind,owner_id,created_by,parent_collection_id,archived_at) VALUES(item.kind,actor,actor,new_parent,item.archived_at) RETURNING id INTO new_id;
   mapping:=mapping||jsonb_build_object(item.id::text,new_id);
   IF item.id=target THEN result_id:=new_id; END IF;
   IF item.kind='note' THEN
     INSERT INTO public.notes(resource_id,title,content_format,content,content_schema_version,search_text) SELECT new_id,title,content_format,content,content_schema_version,search_text FROM public.notes WHERE resource_id=item.id;
     PERFORM public.collection_snapshot_notes(ARRAY[new_id],actor);
   ELSE
     INSERT INTO public.collections(resource_id,name,description) SELECT new_id,name,description FROM public.collections WHERE resource_id=item.id;
   END IF;
 END LOOP;
 PERFORM public.collection_audit('resource.duplicate',result_id,request_id,jsonb_build_object('sourceId',target,'count',cardinality(ids),'confirmedExposure',exposure));
 RETURN result_id;
END $$;
REVOKE ALL ON FUNCTION public.note_archive(uuid,bigint,boolean,uuid),public.resource_duplicate(uuid,text,bigint,uuid,boolean,uuid) FROM PUBLIC,notes_runtime;
GRANT EXECUTE ON FUNCTION public.note_archive(uuid,bigint,boolean,uuid),public.resource_duplicate(uuid,text,bigint,uuid,boolean,uuid) TO notes_runtime;
