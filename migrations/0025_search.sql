-- Search uses current ACL, never trusts a cursor as authorization, and does
-- not expose unrestricted tag/preference tables or hidden parent identifiers.
CREATE INDEX collections_name_search_gin ON public.collections USING gin
    (to_tsvector('simple'::regconfig,name));

CREATE FUNCTION public.resource_search_page(
    kind_arg text, scope_arg text, parent_arg uuid, query_arg text,
    tag_arg uuid, favorite_arg boolean, pinned_arg boolean, archived_arg boolean,
    sort_arg text, after_arg uuid, legacy_after boolean, page_size integer,
    include_search_fields boolean
) RETURNS SETOF jsonb
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE actor uuid:=public.acl_actor(); terms tsquery;
BEGIN
    IF actor IS NULL THEN RAISE SQLSTATE 'P0403'; END IF;
    IF kind_arg IS NULL OR kind_arg NOT IN ('all','note','collection')
       OR scope_arg IS NULL OR scope_arg NOT IN ('all','root','children')
       OR ((scope_arg='children') IS DISTINCT FROM (parent_arg IS NOT NULL))
       OR sort_arg IS NULL OR sort_arg NOT IN ('id','name','updated','relevance')
       OR archived_arg IS NULL OR legacy_after IS NULL OR include_search_fields IS NULL
       OR page_size IS NULL OR page_size NOT BETWEEN 1 AND 101
       OR (legacy_after AND sort_arg<>'id') OR (sort_arg='relevance' AND query_arg IS NULL)
       OR (tag_arg IS NOT NULL AND kind_arg='collection') THEN RAISE SQLSTATE 'P0400'; END IF;
    IF parent_arg IS NOT NULL THEN
       PERFORM public.collection_require(parent_arg,1);
    END IF;
    IF query_arg IS NOT NULL THEN
        IF length(btrim(query_arg)) NOT BETWEEN 1 AND 256 OR octet_length(query_arg)>1024 THEN RAISE SQLSTATE 'P0400'; END IF;
        terms:=plainto_tsquery('simple'::regconfig,query_arg);
        IF numnode(terms)=0 THEN RAISE SQLSTATE 'P0400'; END IF;
    END IF;
    RETURN QUERY
    WITH matched AS (
        SELECT n.resource_id AS id, n.title AS label, CASE WHEN terms IS NOT NULL THEN n.search_vector END AS vec
        FROM public.notes n
        WHERE kind_arg IN ('all','note') AND (terms IS NULL OR n.search_vector @@ terms)
          AND (NOT legacy_after OR after_arg IS NULL OR n.resource_id>after_arg)
        UNION ALL
        SELECT c.resource_id, c.name, CASE WHEN terms IS NOT NULL THEN to_tsvector('simple'::regconfig,c.name) END
        FROM public.collections c
        WHERE kind_arg IN ('all','collection') AND (terms IS NULL OR to_tsvector('simple'::regconfig,c.name) @@ terms)
          AND (NOT legacy_after OR after_arg IS NULL OR c.resource_id>after_arg)
    ), authorized AS MATERIALIZED (
        SELECT m.id,m.label,m.vec,r.kind,r.updated_at,
               public.acl_visible_parent(r.id) AS visible_parent,
               public.collection_path_archived(r.id) AS effective_archive
        FROM matched m JOIN public.resources r ON r.id=m.id
        WHERE (public.acl_mask(r.id)&1)=1
    ), ranked AS MATERIALIZED (
        SELECT a.*, CASE WHEN terms IS NULL THEN 0::real ELSE ts_rank(a.vec,terms) END AS rank_value
        FROM authorized a
        LEFT JOIN public.user_resource_preferences p ON p.resource_id=a.id AND p.user_id=actor
        WHERE (archived_arg OR NOT a.effective_archive)
          AND (scope_arg='all' OR (scope_arg='root' AND a.visible_parent IS NULL)
               OR (scope_arg='children' AND a.visible_parent=parent_arg))
          AND (tag_arg IS NULL OR EXISTS (SELECT 1 FROM public.note_tags nt WHERE nt.note_id=a.id AND nt.tag_id=tag_arg))
          AND (favorite_arg IS NULL OR coalesce(p.favorite,false)=favorite_arg)
          AND (pinned_arg IS NULL OR coalesce(p.pinned,false)=pinned_arg)
    ), anchor AS (SELECT * FROM ranked WHERE id=after_arg),
    selected AS (
        SELECT a.* FROM ranked a
        WHERE after_arg IS NULL OR (legacy_after AND a.id>after_arg) OR
          (NOT legacy_after AND EXISTS (SELECT 1 FROM anchor b WHERE
            CASE sort_arg
              WHEN 'id' THEN a.id>b.id
              WHEN 'name' THEN (a.label COLLATE "C",a.id)>(b.label COLLATE "C",b.id)
              WHEN 'updated' THEN a.updated_at<b.updated_at OR (a.updated_at=b.updated_at AND a.id>b.id)
              WHEN 'relevance' THEN a.rank_value<b.rank_value OR (a.rank_value=b.rank_value AND a.id>b.id)
            END))
        ORDER BY CASE WHEN sort_arg='name' THEN a.label END COLLATE "C",
                 CASE WHEN sort_arg='updated' THEN a.updated_at END DESC,
                 CASE WHEN sort_arg='relevance' THEN a.rank_value END DESC,a.id
        LIMIT page_size
    )
    SELECT jsonb_build_object('id',r.id,'ownerId',r.owner_id,'createdBy',r.created_by,
        'parentId',a.visible_parent,'version',r.version,'archivedAt',r.archived_at,
        'effectivelyArchived',a.effective_archive,'createdAt',r.created_at,'updatedAt',r.updated_at,
        'permissions',public.acl_mask(r.id)) ||
        CASE WHEN r.kind='note' THEN jsonb_build_object('title',n.title,'contentFormat',n.content_format,'contentSchemaVersion',n.content_schema_version)
             ELSE jsonb_build_object('name',c.name,'description',c.description) END ||
        CASE WHEN include_search_fields THEN jsonb_build_object('kind',r.kind,'score',a.rank_value) ELSE '{}'::jsonb END
    FROM selected a JOIN public.resources r ON r.id=a.id
    LEFT JOIN public.notes n ON n.resource_id=a.id
    LEFT JOIN public.collections c ON c.resource_id=a.id
    ORDER BY CASE WHEN sort_arg='name' THEN a.label END COLLATE "C",
             CASE WHEN sort_arg='updated' THEN a.updated_at END DESC,
             CASE WHEN sort_arg='relevance' THEN a.rank_value END DESC,a.id;
END $$;
REVOKE ALL ON FUNCTION public.resource_search_page(text,text,uuid,text,uuid,boolean,boolean,boolean,text,uuid,boolean,integer,boolean) FROM PUBLIC,notes_runtime;
GRANT EXECUTE ON FUNCTION public.resource_search_page(text,text,uuid,text,uuid,boolean,boolean,boolean,text,uuid,boolean,integer,boolean) TO notes_runtime;
