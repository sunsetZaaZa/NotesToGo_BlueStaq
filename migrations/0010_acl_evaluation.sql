-- Private ACL evaluator. The migration owner is the trusted policy reader;
-- no runtime caller can supply an actor ID or execute the private helpers.
CREATE FUNCTION public.acl_active_path(target uuid) RETURNS uuid[]
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path = pg_catalog, public, pg_temp AS $$
DECLARE cursor_id uuid := target; path uuid[] := ARRAY[]::uuid[]; r record;
BEGIN
    WHILE cursor_id IS NOT NULL LOOP
        IF cursor_id = ANY(path) OR cardinality(path) >= 33 THEN RETURN NULL; END IF;
        SELECT id, kind, parent_collection_id, owner_id, deleted_at INTO r
          FROM public.resources WHERE id = cursor_id;
        IF NOT FOUND OR r.deleted_at IS NOT NULL OR
           (cardinality(path) > 0 AND r.kind <> 'collection')
        THEN RETURN NULL; END IF;
        -- A collection can be at most 32 levels deep; a note may be its child.
        path := array_append(path, cursor_id);
        cursor_id := r.parent_collection_id;
    END LOOP;
    IF cardinality(path) = 33 AND EXISTS (SELECT 1 FROM public.resources WHERE id=target AND kind='collection') THEN RETURN NULL; END IF;
    IF cardinality(path) = 0 THEN RETURN NULL; END IF;
    RETURN path;
END $$;

CREATE FUNCTION public.acl_actor() RETURNS uuid
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path = pg_catalog, public, pg_temp AS $$
DECLARE actor uuid;
BEGIN
    BEGIN
        actor := nullif(current_setting('notes.actor_id', true), '')::uuid;
    EXCEPTION WHEN invalid_text_representation THEN RETURN NULL;
    END;
    IF EXISTS (SELECT 1 FROM public.users WHERE id=actor AND enabled) THEN RETURN actor; END IF;
    RETURN NULL;
END $$;

-- Validate one complete grant path, not a union of unrelated capabilities.
-- Any invalid edge fails closed. NOTE-09 must materialize revocation/downgrade
-- before updating a source or moving its scope; no share mutations are granted yet.
CREATE FUNCTION public.acl_grant_mask(grant_key uuid, principal uuid, target uuid, forbidden_recipient uuid DEFAULT NULL) RETURNS integer
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path = pg_catalog, public, pg_temp AS $$
DECLARE
    cursor_id uuid := grant_key;
    expected_recipient uuid := principal;
    seen_grants uuid[] := ARRAY[]::uuid[];
    seen_users uuid[] := ARRAY[principal];
    target_path uuid[] := public.acl_active_path(target);
    child_scope uuid;
    child_permissions integer;
    result_mask integer;
    target_owner uuid;
    g record;
BEGIN
    IF target_path IS NULL OR principal IS NULL OR grant_key IS NULL OR principal = forbidden_recipient THEN RETURN 0; END IF;
    SELECT owner_id INTO target_owner FROM public.resources WHERE id=target;
    WHILE cursor_id IS NOT NULL LOOP
        IF cursor_id = ANY(seen_grants) OR cardinality(seen_grants) >= 16 THEN RETURN 0; END IF;
        SELECT r.id,r.recipient_id,r.grantor_id,r.owner_id,r.source_grant_id,r.permissions,
               r.revoked_at AS recipient_revoked,s.revoked_at AS share_revoked,s.resource_id,s.resource_kind
          INTO g FROM public.share_recipients r JOIN public.shares s ON s.id=r.share_id WHERE r.id=cursor_id;
        IF NOT FOUND THEN RETURN 0; END IF;
        IF g.recipient_id <> expected_recipient OR g.owner_id <> target_owner OR
           g.recipient_revoked IS NOT NULL OR g.share_revoked IS NOT NULL OR
           NOT (g.resource_id = ANY(target_path)) OR g.grantor_id = ANY(seen_users) OR
           g.grantor_id = forbidden_recipient OR
           NOT EXISTS (SELECT 1 FROM public.users WHERE id=g.recipient_id AND enabled) OR
           NOT EXISTS (SELECT 1 FROM public.users WHERE id=g.grantor_id AND enabled)
        THEN RETURN 0; END IF;
        IF child_scope IS NOT NULL THEN
            IF NOT coalesce(g.resource_id = ANY(public.acl_active_path(child_scope)), false) OR
               (g.permissions & 8) = 0 OR (g.permissions & child_permissions) <> child_permissions OR
               ((child_permissions & 24) <> 0 AND (g.permissions & 16) = 0)
            THEN RETURN 0; END IF;
        ELSE
            result_mask := g.permissions;
        END IF;
        seen_grants := array_append(seen_grants,cursor_id);
        seen_users := array_append(seen_users,g.grantor_id);
        IF g.source_grant_id IS NULL THEN
            IF g.grantor_id <> target_owner THEN RETURN 0; END IF;
            RETURN coalesce(result_mask,0);
        END IF;
        IF g.grantor_id = target_owner THEN RETURN 0; END IF;
        child_scope := g.resource_id;
        child_permissions := g.permissions;
        expected_recipient := g.grantor_id;
        cursor_id := g.source_grant_id;
    END LOOP;
    RETURN 0;
END $$;

-- Public-to-runtime decision, bounded to the current transaction's actor.
CREATE FUNCTION public.acl_mask(target uuid) RETURNS integer
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path = pg_catalog, public, pg_temp AS $$
DECLARE actor uuid := public.acl_actor(); path uuid[]; r record; edge record; mask integer := 0; applicable integer;
BEGIN
    IF actor IS NULL THEN RETURN 0; END IF;
    path := public.acl_active_path(target);
    IF path IS NULL THEN RETURN 0; END IF;
    SELECT owner_id,kind INTO r FROM public.resources WHERE id=target;
    IF NOT EXISTS (SELECT 1 FROM public.users WHERE id=r.owner_id AND enabled) THEN RETURN 0; END IF;
    applicable := CASE WHEN r.kind='collection' THEN 1023 ELSE 127 END;
    IF r.owner_id=actor THEN RETURN applicable; END IF;
    FOR edge IN SELECT g.id FROM public.share_recipients g JOIN public.shares s ON s.id=g.share_id
        WHERE g.recipient_id=actor AND g.revoked_at IS NULL AND s.revoked_at IS NULL AND s.resource_id=ANY(path)
    LOOP
        mask := mask | public.acl_grant_mask(edge.id,actor,target);
    END LOOP;
    RETURN mask & applicable;
END $$;

-- A prospective share needs one named source; ordinary effective rights cannot
-- manufacture authority. The prospective recipient must not repeat in the chain.
CREATE FUNCTION public.acl_can_delegate(target uuid, source_grant uuid, recipient uuid, requested integer) RETURNS boolean
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path = pg_catalog, public, pg_temp AS $$
DECLARE actor uuid := public.acl_actor(); r record; ceiling integer; applicable integer; depth integer;
BEGIN
    IF actor IS NULL OR recipient IS NULL OR requested IS NULL OR requested < 1 OR requested > 1023 OR
       (requested & 1)=0 OR ((requested & 16)<>0 AND (requested & 8)=0) OR
       actor=recipient OR public.acl_active_path(target) IS NULL THEN RETURN false; END IF;
    SELECT owner_id,kind INTO r FROM public.resources WHERE id=target;
    applicable := CASE WHEN r.kind='collection' THEN 1023 ELSE 127 END;
    IF (requested & applicable)<>requested OR recipient=r.owner_id OR
       NOT EXISTS (SELECT 1 FROM public.users WHERE id=recipient AND enabled) OR
       NOT EXISTS (SELECT 1 FROM public.users WHERE id=r.owner_id AND enabled) THEN RETURN false; END IF;
    IF actor=r.owner_id THEN RETURN source_grant IS NULL; END IF;
    IF source_grant IS NULL THEN RETURN false; END IF;
    ceiling := public.acl_grant_mask(source_grant,actor,target,recipient);
    IF (ceiling & 8)=0 OR (ceiling & requested)<>requested OR
       ((requested & 24)<>0 AND (ceiling & 16)=0) THEN RETURN false; END IF;
    -- acl_grant_mask has already checked cycles; prevent extending a max-depth path.
    WITH RECURSIVE chain(id,source_grant_id,level) AS (
        SELECT id,source_grant_id,1 FROM public.share_recipients WHERE id=source_grant
        UNION ALL SELECT g.id,g.source_grant_id,c.level+1 FROM chain c
          JOIN public.share_recipients g ON g.id=c.source_grant_id WHERE c.level<16
    ) SELECT max(level) INTO depth FROM chain;
    RETURN coalesce(depth<16,false);
END $$;

CREATE FUNCTION public.acl_visible_parent(target uuid) RETURNS uuid
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path = pg_catalog, public, pg_temp AS $$
DECLARE parent_id uuid;
BEGIN
    IF (public.acl_mask(target) & 1)=0 THEN RETURN NULL; END IF;
    SELECT parent_collection_id INTO parent_id FROM public.resources WHERE id=target;
    IF (public.acl_mask(parent_id) & 1)=1 THEN RETURN parent_id; END IF;
    RETURN NULL;
END $$;

REVOKE ALL ON FUNCTION public.acl_active_path(uuid), public.acl_actor(),
 public.acl_grant_mask(uuid,uuid,uuid,uuid), public.acl_mask(uuid),
 public.acl_can_delegate(uuid,uuid,uuid,integer), public.acl_visible_parent(uuid) FROM PUBLIC, notes_runtime;
GRANT EXECUTE ON FUNCTION public.acl_mask(uuid), public.acl_can_delegate(uuid,uuid,uuid,integer),
 public.acl_visible_parent(uuid) TO notes_runtime;
