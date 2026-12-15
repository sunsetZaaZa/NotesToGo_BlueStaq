-- Local immutable object storage; logical attachment IDs are note-scoped.
-- Copies may reference the same immutable bytes; cleanup checks every reference.
ALTER TABLE public.attachments DROP CONSTRAINT attachments_object_key_key;
CREATE INDEX attachments_object_reference ON public.attachments(object_key);
CREATE INDEX attachments_staging_age ON public.attachments(updated_at) WHERE state='staged';
CREATE FUNCTION public.attachment_quota(owner_key uuid, additional bigint) RETURNS void
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
BEGIN
 IF additional<0 OR additional + (SELECT coalesce(sum(a.bytes),0) FROM public.attachments a JOIN public.resources r ON r.id=a.note_id WHERE r.owner_id=owner_key)>1073741824
 THEN RAISE SQLSTATE 'P0429'; END IF;
END $$;
CREATE FUNCTION public.attachment_enqueue(key uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM public.attachments WHERE object_key=key) THEN
  INSERT INTO public.storage_jobs(operation,object_key) VALUES('delete',key) ON CONFLICT DO NOTHING;
 END IF;
END $$;
CREATE FUNCTION public.attachment_preflight(target uuid,expected bigint) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
BEGIN
 PERFORM public.collection_write_actor(); PERFORM public.note_require(target,3,expected);
END $$;
CREATE FUNCTION public.attachment_stage(target uuid,expected bigint,key uuid,name_arg text,size_arg bigint,hash_arg bytea) RETURNS uuid
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid:=public.collection_write_actor(); r public.resources; result_id uuid;
BEGIN
 r:=public.note_require(target,3,expected);
 IF key IS NULL OR name_arg IS NULL OR length(name_arg) NOT BETWEEN 1 AND 255 OR (name_arg ~ '[[:cntrl:]/]' OR position(chr(92) in name_arg)>0) OR name_arg IN ('.','..') OR size_arg IS NULL OR size_arg NOT BETWEEN 0 AND 26214400 OR hash_arg IS NULL OR octet_length(hash_arg)<>32 THEN RAISE SQLSTATE 'P0400'; END IF;
 IF EXISTS(SELECT 1 FROM public.attachments WHERE object_key=key) OR EXISTS(SELECT 1 FROM public.storage_jobs WHERE object_key=key) THEN RAISE SQLSTATE 'P0409'; END IF;
 PERFORM public.attachment_quota(r.owner_id,size_arg);
 INSERT INTO public.attachments(note_id,object_key,display_name,bytes,sha256,content_type,uploader_id,state)
 VALUES(target,key,name_arg,size_arg,hash_arg,'application/octet-stream',actor,'staged') RETURNING id INTO result_id;
 RETURN result_id;
END $$;
CREATE FUNCTION public.attachment_projection(a public.attachments) RETURNS jsonb
LANGUAGE sql STABLE SET search_path=pg_catalog,public,pg_temp AS $$
 SELECT jsonb_build_object('id',a.id,'noteId',a.note_id,'name',a.display_name,'bytes',a.bytes,'sha256',encode(a.sha256,'hex'),'contentType',a.content_type,'createdAt',a.created_at)
$$;
CREATE FUNCTION public.attachment_publish(target uuid,expected bigint,attachment_key uuid,request_id uuid) RETURNS jsonb
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid:=public.collection_write_actor(); a public.attachments;
BEGIN
 PERFORM public.note_require(target,3,expected);
 UPDATE public.attachments SET state='ready',updated_at=now() WHERE id=attachment_key AND note_id=target AND uploader_id=actor AND state='staged' RETURNING * INTO a;
 IF NOT FOUND THEN RAISE SQLSTATE 'P0404'; END IF;
 UPDATE public.resources SET version=version+1,updated_at=now() WHERE id=target;
 PERFORM public.collection_snapshot_notes(ARRAY[target],actor);
 PERFORM public.collection_audit('attachment.publish',target,request_id,jsonb_build_object('attachmentId',a.id));
 RETURN public.attachment_projection(a)||jsonb_build_object('noteVersion',expected+1);
END $$;
CREATE FUNCTION public.attachment_read(target uuid) RETURNS TABLE(metadata jsonb,object_key uuid,bytes bigint,sha256 bytea)
LANGUAGE sql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
 SELECT public.attachment_projection(a),a.object_key,a.bytes,a.sha256 FROM public.attachments a
 WHERE a.id=target AND (public.acl_mask(a.note_id)&1)=1 AND (a.state='ready' OR (a.state='deleted' AND (public.acl_mask(a.note_id)&4)=4 AND EXISTS(SELECT 1 FROM public.revision_attachments v WHERE v.attachment_id=a.id)))
$$;
CREATE FUNCTION public.attachment_list(target uuid,after_id uuid,page_size integer) RETURNS SETOF jsonb
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
BEGIN
 IF (public.acl_mask(target)&1)=0 OR NOT EXISTS(SELECT 1 FROM public.notes WHERE resource_id=target) THEN RAISE SQLSTATE 'P0404'; END IF;
 IF page_size IS NULL OR page_size NOT BETWEEN 1 AND 101 THEN RAISE SQLSTATE 'P0400'; END IF;
 RETURN QUERY SELECT public.attachment_projection(a) FROM public.attachments a WHERE a.note_id=target AND a.state='ready' AND (after_id IS NULL OR a.id>after_id) ORDER BY a.id LIMIT page_size;
END $$;
CREATE FUNCTION public.attachment_remove(target uuid,expected bigint,request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid:=public.collection_write_actor(); a public.attachments; r public.resources;
BEGIN
 SELECT * INTO a FROM public.attachments WHERE id=target AND state='ready';
 IF NOT FOUND THEN RAISE SQLSTATE 'P0404'; END IF;
 r:=public.note_require(a.note_id,3,expected);
 IF EXISTS(SELECT 1 FROM public.revision_attachments WHERE attachment_id=a.id AND version=r.version) THEN RAISE SQLSTATE 'P0424'; END IF;
 IF EXISTS(SELECT 1 FROM public.revision_attachments WHERE attachment_id=a.id) THEN
  UPDATE public.attachments SET state='deleted',updated_at=now() WHERE id=a.id;
 ELSE
  DELETE FROM public.attachments WHERE id=a.id; PERFORM public.attachment_enqueue(a.object_key);
 END IF;
 UPDATE public.resources SET version=version+1,updated_at=now() WHERE id=a.note_id;
 PERFORM public.collection_snapshot_notes(ARRAY[a.note_id],actor);
 PERFORM public.collection_audit('attachment.remove',a.note_id,request_id,jsonb_build_object('attachmentId',a.id));
END $$;
-- Worker can only abandon expired staging records or process queued unreferenced keys.
-- The filesystem root is exclusively locked by the single API process.
CREATE FUNCTION public.storage_cleanup_due() RETURNS TABLE(job_id uuid,object_key uuid)
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE key uuid;
BEGIN
 PERFORM pg_advisory_xact_lock(5642821514846749008::bigint);
 FOR key IN DELETE FROM public.attachments a WHERE a.id IN (SELECT x.id FROM public.attachments x WHERE x.state='staged' AND x.updated_at<now()-interval '15 minutes' ORDER BY x.updated_at,x.id LIMIT 100) RETURNING a.object_key LOOP
  PERFORM public.attachment_enqueue(key);
 END LOOP;
 RETURN QUERY SELECT j.id,j.object_key FROM public.storage_jobs j WHERE j.operation='delete' AND j.status IN ('pending','running') AND j.next_attempt<=now() AND NOT EXISTS(SELECT 1 FROM public.attachments a WHERE a.object_key=j.object_key) ORDER BY j.next_attempt,j.id LIMIT 100;
END $$;
CREATE FUNCTION public.storage_cleanup_result(job uuid,succeeded boolean) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
BEGIN
 PERFORM pg_advisory_xact_lock(5642821514846749008::bigint);
 UPDATE public.storage_jobs j SET status=CASE WHEN succeeded THEN 'done' ELSE 'pending' END,attempt_count=least(j.attempt_count::bigint+1,2147483647)::integer,next_attempt=now()+interval '1 minute'*least(60,1+j.attempt_count::bigint),updated_at=now()
 WHERE j.id=job AND j.operation='delete' AND j.status IN ('pending','running') AND NOT EXISTS(SELECT 1 FROM public.attachments a WHERE a.object_key=j.object_key);
END $$;
REVOKE ALL ON FUNCTION public.attachment_quota(uuid,bigint),public.attachment_enqueue(uuid),public.attachment_preflight(uuid,bigint),public.attachment_stage(uuid,bigint,uuid,text,bigint,bytea),public.attachment_projection(public.attachments),public.attachment_publish(uuid,bigint,uuid,uuid),public.attachment_read(uuid),public.attachment_list(uuid,uuid,integer),public.attachment_remove(uuid,bigint,uuid),public.storage_cleanup_due(),public.storage_cleanup_result(uuid,boolean) FROM PUBLIC,notes_runtime;
GRANT EXECUTE ON FUNCTION public.attachment_preflight(uuid,bigint),public.attachment_stage(uuid,bigint,uuid,text,bigint,bytea),public.attachment_publish(uuid,bigint,uuid,uuid),public.attachment_read(uuid),public.attachment_list(uuid,uuid,integer),public.attachment_remove(uuid,bigint,uuid),public.storage_cleanup_due(),public.storage_cleanup_result(uuid,boolean) TO notes_runtime;
