-- Duplicate only current referenced immutable objects, with fresh logical IDs.
-- The shared physical object is retained until every logical reference is gone.
CREATE FUNCTION public.attachment_rewrite(node jsonb,mapping jsonb) RETURNS jsonb
LANGUAGE plpgsql IMMUTABLE SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE children jsonb; k text;
BEGIN
 IF node->>'type' IN ('attachment','image') THEN
  k:=node->'attrs'->>'id';
  IF mapping ? k THEN node:=jsonb_set(node,'{attrs,id}',mapping->k); END IF;
 END IF;
 IF jsonb_typeof(node->'content')='array' THEN
  SELECT coalesce(jsonb_agg(public.attachment_rewrite(c.child,mapping) ORDER BY c.ord),'[]'::jsonb) INTO children FROM jsonb_array_elements(node->'content') WITH ORDINALITY c(child,ord);
  node:=jsonb_set(node,'{content}',children);
 END IF;
 RETURN node;
END $$;
CREATE FUNCTION public.attachment_duplicate_content(source_id uuid,new_id uuid,actor uuid,format_arg text,body jsonb) RETURNS jsonb
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE a public.attachments; new_attachment uuid; mapping jsonb:='{}'; markdown text; total bigint;
BEGIN
 SELECT coalesce(sum(x.bytes),0) INTO total FROM public.attachments x WHERE x.note_id=source_id AND x.state='ready' AND x.id IN (SELECT public.attachment_refs(format_arg,body));
 PERFORM public.attachment_quota(actor,total);
 markdown:=body->>'text';
 FOR a IN SELECT * FROM public.attachments x WHERE x.note_id=source_id AND x.state='ready' AND x.id IN (SELECT public.attachment_refs(format_arg,body)) LOOP
  INSERT INTO public.attachments(note_id,object_key,display_name,bytes,sha256,content_type,uploader_id,state) VALUES(new_id,a.object_key,a.display_name,a.bytes,a.sha256,a.content_type,actor,'ready') RETURNING id INTO new_attachment;
  mapping:=mapping||jsonb_build_object(a.id::text,new_attachment);
  IF format_arg='markdown' THEN markdown:=replace(markdown,'attachment:'||a.id::text,'attachment:'||new_attachment::text); END IF;
 END LOOP;
 IF format_arg='markdown' THEN RETURN jsonb_build_object('text',markdown); ELSIF format_arg='rich_text' THEN RETURN public.attachment_rewrite(body,mapping); END IF;
 RETURN body;
END $$;
REVOKE ALL ON FUNCTION public.attachment_rewrite(jsonb,jsonb),public.attachment_duplicate_content(uuid,uuid,uuid,text,jsonb) FROM PUBLIC,notes_runtime;
CREATE OR REPLACE FUNCTION public.resource_duplicate(target uuid,target_kind text,expected bigint,destination uuid,confirm_exposure boolean,request_id uuid) RETURNS uuid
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
     UPDATE public.notes SET content=public.attachment_duplicate_content(item.id,new_id,actor,content_format,content) WHERE resource_id=new_id;
     PERFORM public.collection_snapshot_notes(ARRAY[new_id],actor);
   ELSE
     INSERT INTO public.collections(resource_id,name,description) SELECT new_id,name,description FROM public.collections WHERE resource_id=item.id;
   END IF;
 END LOOP;
 PERFORM public.collection_audit('resource.duplicate',result_id,request_id,jsonb_build_object('sourceId',target,'count',cardinality(ids),'confirmedExposure',exposure));
 RETURN result_id;
END $$;
CREATE OR REPLACE FUNCTION public.trash_purge(target uuid,expected bigint,confirmed boolean,request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid:=public.collection_write_actor(); r public.resources; ids uuid[]; grants uuid[]; external_shares uuid[]; key uuid; keys uuid[];
BEGIN
 SELECT * INTO r FROM public.resources WHERE id=target AND owner_id=actor AND deleted_at IS NOT NULL;
 IF NOT FOUND THEN RAISE SQLSTATE 'P0404'; END IF;
 IF expected IS NULL OR expected<1 OR confirmed IS DISTINCT FROM true THEN RAISE SQLSTATE 'P0400'; END IF;
 IF r.version<>expected THEN RAISE SQLSTATE 'P0409' USING MESSAGE=format('%s:%s',expected,r.version); END IF;
 ids:=public.collection_subtree(target);
 -- Confirmation covers the entire physical subtree, including older trash batches.
 IF EXISTS(SELECT 1 FROM public.resources WHERE id=ANY(ids) AND (owner_id<>actor OR deleted_at IS NULL)) THEN RAISE SQLSTATE 'P0422'; END IF;
 SELECT array_agg(DISTINCT object_key) INTO keys FROM public.attachments WHERE note_id=ANY(ids);
 DELETE FROM public.revision_attachments WHERE note_id=ANY(ids);
 DELETE FROM public.attachments WHERE note_id=ANY(ids);
 FOREACH key IN ARRAY coalesce(keys,ARRAY[]::uuid[]) LOOP PERFORM public.attachment_enqueue(key); END LOOP;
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
