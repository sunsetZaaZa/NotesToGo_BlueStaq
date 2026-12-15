-- No direct runtime access to organization tables. Use current actor and ACL.
CREATE FUNCTION public.tag_projection(t public.tags) RETURNS jsonb LANGUAGE sql STABLE SET search_path=pg_catalog,public,pg_temp AS $$
 SELECT jsonb_build_object('id',t.id,'label',t.label)
$$;
CREATE FUNCTION public.tag_list(note_key uuid, after_id uuid, page_size integer) RETURNS SETOF jsonb
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
BEGIN
 IF public.acl_actor() IS NULL THEN RAISE SQLSTATE 'P0403'; END IF;
 IF page_size IS NULL OR page_size NOT BETWEEN 1 AND 101 THEN RAISE SQLSTATE 'P0400'; END IF;
 IF note_key IS NOT NULL AND ((public.acl_mask(note_key)&1)=0 OR NOT EXISTS(SELECT 1 FROM public.notes WHERE resource_id=note_key)) THEN RAISE SQLSTATE 'P0404'; END IF;
 RETURN QUERY SELECT public.tag_projection(t) FROM public.tags t
 WHERE (after_id IS NULL OR t.id>after_id) AND ((note_key IS NULL AND t.owner_id=public.acl_actor()) OR
 (note_key IS NOT NULL AND EXISTS(SELECT 1 FROM public.note_tags nt WHERE nt.note_id=note_key AND nt.tag_id=t.id))) ORDER BY t.id LIMIT page_size;
END $$;
CREATE FUNCTION public.tag_mutate(op text, target uuid, label_arg text, request_id uuid) RETURNS jsonb
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid:=public.collection_write_actor(); t public.tags; ids uuid[];
BEGIN
 IF op IN ('create','update') AND (label_arg IS NULL OR length(btrim(label_arg)) NOT BETWEEN 1 AND 128 OR length(lower(btrim(label_arg)))>512) THEN RAISE SQLSTATE 'P0400'; END IF;
 IF op='create' THEN
   INSERT INTO public.tags(owner_id,label,normalized_label) VALUES(actor,btrim(label_arg),lower(btrim(label_arg))) RETURNING * INTO t;
 ELSE
   SELECT * INTO t FROM public.tags WHERE id=target AND owner_id=actor;
   IF NOT FOUND THEN RAISE SQLSTATE 'P0404'; END IF;
   IF op='update' THEN UPDATE public.tags SET label=btrim(label_arg),normalized_label=lower(btrim(label_arg)) WHERE id=target RETURNING * INTO t;
   ELSIF op='delete' THEN
     SELECT array_agg(note_id) INTO ids FROM public.note_tags WHERE tag_id=target;
     DELETE FROM public.note_tags WHERE tag_id=target;
     UPDATE public.resources SET version=version+1,updated_at=now() WHERE id=ANY(ids);
     PERFORM public.collection_snapshot_notes(ids,actor);
     DELETE FROM public.tags WHERE id=target;
   ELSE RAISE SQLSTATE 'P0400'; END IF;
 END IF;
 PERFORM public.collection_audit('tag.'||op,t.id,request_id);
 RETURN public.tag_projection(t);
EXCEPTION WHEN unique_violation THEN RAISE SQLSTATE 'P0410';
END $$;
CREATE FUNCTION public.note_tag_mutate(target uuid, tag_key uuid, expected bigint, attach boolean, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid:=public.collection_write_actor(); r public.resources; changed bigint;
BEGIN
 r:=public.note_require(target,3,expected);
 IF attach IS NULL THEN RAISE SQLSTATE 'P0400'; END IF;
 -- Editors may use only tags already visible on a readable note of this owner.
 IF NOT EXISTS(SELECT 1 FROM public.tags t WHERE t.id=tag_key AND t.owner_id=r.owner_id AND
 (actor=r.owner_id OR EXISTS(SELECT 1 FROM public.note_tags nt WHERE nt.tag_id=t.id AND (public.acl_mask(nt.note_id)&1)=1))) THEN RAISE SQLSTATE 'P0404'; END IF;
 IF attach THEN INSERT INTO public.note_tags(note_id,tag_id,owner_id) VALUES(target,tag_key,r.owner_id) ON CONFLICT DO NOTHING;
 ELSE DELETE FROM public.note_tags WHERE note_id=target AND tag_id=tag_key; END IF;
 GET DIAGNOSTICS changed=ROW_COUNT;
 IF changed=0 THEN RETURN; END IF;
 UPDATE public.resources SET version=version+1,updated_at=now() WHERE id=target;
 PERFORM public.collection_snapshot_notes(ARRAY[target],actor);
 PERFORM public.collection_audit(CASE WHEN attach THEN 'note.tag.add' ELSE 'note.tag.remove' END,target,request_id,jsonb_build_object('tagId',tag_key));
END $$;
CREATE FUNCTION public.preference_set(target uuid, target_kind text, flag text, enabled boolean, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid:=public.collection_write_actor();
BEGIN
 IF enabled IS NULL OR flag IS NULL OR flag NOT IN ('favorite','pin') THEN RAISE SQLSTATE 'P0400'; END IF;
 IF (public.acl_mask(target)&1)=0 OR NOT EXISTS(SELECT 1 FROM public.resources WHERE id=target AND kind=target_kind) THEN RAISE SQLSTATE 'P0404'; END IF;
 INSERT INTO public.user_resource_preferences(user_id,resource_id,favorite,pinned) VALUES(actor,target,flag='favorite' AND enabled,flag='pin' AND enabled)
 ON CONFLICT(user_id,resource_id) DO UPDATE SET favorite=CASE WHEN flag='favorite' THEN enabled ELSE user_resource_preferences.favorite END,pinned=CASE WHEN flag='pin' THEN enabled ELSE user_resource_preferences.pinned END;
 DELETE FROM public.user_resource_preferences WHERE user_id=actor AND resource_id=target AND NOT favorite AND NOT pinned;
 PERFORM public.collection_audit('preference.'||flag,target,request_id,jsonb_build_object('enabled',enabled));
END $$;
CREATE FUNCTION public.preference_list(flag text, after_id uuid, page_size integer) RETURNS SETOF jsonb
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
BEGIN
 IF public.acl_actor() IS NULL THEN RAISE SQLSTATE 'P0403'; END IF;
 IF flag IS NULL OR flag NOT IN ('favorite','pin') OR page_size IS NULL OR page_size NOT BETWEEN 1 AND 101 THEN RAISE SQLSTATE 'P0400'; END IF;
 RETURN QUERY SELECT jsonb_build_object('id',r.id,'kind',r.kind,'name',coalesce(n.title,c.name),'favorite',p.favorite,'pinned',p.pinned,'version',r.version)
 FROM public.user_resource_preferences p JOIN public.resources r ON r.id=p.resource_id LEFT JOIN public.notes n ON n.resource_id=r.id LEFT JOIN public.collections c ON c.resource_id=r.id
 WHERE p.user_id=public.acl_actor() AND (CASE WHEN flag='favorite' THEN p.favorite ELSE p.pinned END) AND (public.acl_mask(r.id)&1)=1 AND NOT public.collection_path_archived(r.id) AND (after_id IS NULL OR r.id>after_id) ORDER BY r.id LIMIT page_size;
END $$;
REVOKE ALL ON FUNCTION public.tag_projection(public.tags),public.tag_list(uuid,uuid,integer),public.tag_mutate(text,uuid,text,uuid),public.note_tag_mutate(uuid,uuid,bigint,boolean,uuid),public.preference_set(uuid,text,text,boolean,uuid),public.preference_list(text,uuid,integer) FROM PUBLIC,notes_runtime;
GRANT EXECUTE ON FUNCTION public.tag_list(uuid,uuid,integer),public.tag_mutate(text,uuid,text,uuid),public.note_tag_mutate(uuid,uuid,bigint,boolean,uuid),public.preference_set(uuid,text,text,boolean,uuid),public.preference_list(text,uuid,integer) TO notes_runtime;
