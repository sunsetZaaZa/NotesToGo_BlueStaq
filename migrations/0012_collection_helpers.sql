-- Narrow privileged helpers. Only public collection entry points are executable
-- by runtime. All writes use the same transaction lock as the authorization layer.
CREATE FUNCTION public.collection_write_actor() RETURNS uuid
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid;
BEGIN
    PERFORM pg_advisory_xact_lock(5642821514846749008::bigint);
    actor := public.acl_actor();
    IF actor IS NULL THEN RAISE SQLSTATE 'P0403'; END IF;
    RETURN actor;
END $$;

CREATE FUNCTION public.collection_require(target uuid, required integer, expected bigint DEFAULT NULL) RETURNS public.resources
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE r public.resources; mask integer;
BEGIN
    mask := public.acl_mask(target);
    SELECT * INTO r FROM public.resources WHERE id=target AND kind='collection';
    IF NOT FOUND OR (mask & 1)=0 THEN RAISE SQLSTATE 'P0404'; END IF;
    IF (mask & required)<>required THEN RAISE SQLSTATE 'P0403'; END IF;
    IF expected IS NOT NULL THEN
        IF expected<1 THEN RAISE SQLSTATE 'P0400'; END IF;
        IF r.version<>expected THEN RAISE SQLSTATE 'P0409'; END IF;
    END IF;
    RETURN r;
END $$;

CREATE FUNCTION public.collection_path_archived(target uuid) RETURNS boolean
LANGUAGE sql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
    SELECT EXISTS (SELECT 1 FROM public.resources WHERE id=ANY(public.acl_active_path(target)) AND archived_at IS NOT NULL)
$$;
CREATE FUNCTION public.collection_effectively_archived(target uuid) RETURNS boolean
LANGUAGE sql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
    SELECT CASE WHEN (public.acl_mask(target)&1)=1 THEN public.collection_path_archived(target) ELSE NULL END
$$;

-- UNION (not UNION ALL) makes even a corrupt cycle terminate. Includes trashed
-- descendants for hierarchy validation, but not as part of a new delete batch.
CREATE FUNCTION public.collection_subtree(target uuid) RETURNS uuid[]
LANGUAGE sql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
    WITH RECURSIVE tree(id) AS (SELECT target UNION SELECT r.id FROM public.resources r JOIN tree t ON r.parent_collection_id=t.id)
    SELECT array_agg(id) FROM tree
$$;

-- Detect newly introduced grant scopes, even if another independent grant
-- already grants an equivalent audience. Conservative false positives are safe.
CREATE FUNCTION public.collection_new_exposure(destination uuid, old_path uuid[]) RETURNS boolean
LANGUAGE sql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
    SELECT EXISTS (SELECT 1 FROM public.shares s JOIN public.share_recipients g ON g.share_id=s.id
        WHERE s.resource_id=ANY(public.acl_active_path(destination))
          AND NOT (s.resource_id=ANY(coalesce(old_path,ARRAY[]::uuid[])))
          AND public.acl_grant_mask(g.id,g.recipient_id,destination)>0)
$$;

CREATE FUNCTION public.collection_audit(action_name text, target uuid, request_id uuid, details jsonb DEFAULT '{}'::jsonb) RETURNS void
LANGUAGE sql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
    INSERT INTO public.audit_events(actor_id,action,resource_id,metadata,correlation_id)
    VALUES(public.acl_actor(),action_name,target,details,request_id)
$$;

-- Revoke invalid grants durably, including dependent edges; never reactivate on
-- moving back. Ordinary trash suspends valid grants; restoration revalidates them.
CREATE FUNCTION public.collection_revoke_grants(scope_ids uuid[], revoke_all boolean, request_id uuid) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
BEGIN
    WITH RECURSIVE affected(id) AS (
      SELECT g.id FROM public.share_recipients g JOIN public.shares s ON s.id=g.share_id
      WHERE s.resource_id=ANY(scope_ids) AND g.revoked_at IS NULL
        AND (revoke_all OR public.acl_grant_mask(g.id,g.recipient_id,s.resource_id)=0)
      UNION SELECT g.id FROM public.share_recipients g JOIN affected a ON g.source_grant_id=a.id WHERE g.revoked_at IS NULL
    ), changed AS (
      UPDATE public.share_recipients g SET revoked_at=now(),updated_at=now() WHERE g.id IN (SELECT id FROM affected) AND g.revoked_at IS NULL RETURNING g.share_id
    ), bumped AS (
      UPDATE public.shares s SET version=version+1,updated_at=now() WHERE s.id IN (SELECT share_id FROM changed) RETURNING s.id,s.resource_id
    ) INSERT INTO public.audit_events(actor_id,action,resource_id,share_id,metadata,correlation_id)
      SELECT public.acl_actor(),'share.scope_revoked',resource_id,id,'{}'::jsonb,request_id FROM bumped;
END $$;

REVOKE ALL ON FUNCTION public.collection_write_actor(),public.collection_require(uuid,integer,bigint),public.collection_path_archived(uuid),public.collection_effectively_archived(uuid),public.collection_subtree(uuid),public.collection_new_exposure(uuid,uuid[]),public.collection_audit(text,uuid,uuid,jsonb),public.collection_revoke_grants(uuid[],boolean,uuid) FROM PUBLIC,notes_runtime;
GRANT EXECUTE ON FUNCTION public.collection_effectively_archived(uuid) TO notes_runtime;
