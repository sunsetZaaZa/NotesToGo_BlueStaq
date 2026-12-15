-- Verify existing history rather than invent missing historical content.
DO $$ BEGIN
    IF EXISTS (SELECT 1 FROM public.resources r JOIN public.notes n ON n.resource_id=r.id
        LEFT JOIN LATERAL (SELECT count(*) AS total,max(version) AS latest FROM public.note_revisions WHERE note_id=r.id) h ON true
        LEFT JOIN public.note_revisions v ON v.note_id=r.id AND v.version=r.version
        WHERE h.total<>r.version OR h.latest IS DISTINCT FROM r.version OR v.note_id IS NULL
          OR (v.title,v.content_format,v.content_schema_version,v.content) IS DISTINCT FROM (n.title,n.content_format,n.content_schema_version,n.content))
    THEN RAISE EXCEPTION 'Existing note history is inconsistent; repair from trusted evidence before migration'; END IF;
END $$;

-- Deferred because the resource, note and snapshot are written in one transaction.
-- No full history scan on each write: PK lookup of predecessor and latest version.
CREATE FUNCTION public.check_note_snapshot() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog,public,pg_temp AS $$
DECLARE target uuid; current_version bigint; latest public.note_revisions; current_note public.notes;
BEGIN
    IF TG_TABLE_NAME='resources' THEN
        IF NEW.kind<>'note' THEN RETURN NULL; END IF;
        target:=NEW.id;
    ELSIF TG_TABLE_NAME='notes' THEN target:=NEW.resource_id;
    ELSE
        target:=NEW.note_id;
        IF NEW.version>1 AND NOT EXISTS(SELECT 1 FROM public.note_revisions WHERE note_id=target AND version=NEW.version-1)
        THEN RAISE EXCEPTION 'Note revision predecessor missing' USING ERRCODE='23514'; END IF;
    END IF;
    SELECT version INTO current_version FROM public.resources WHERE id=target AND kind='note';
    IF NOT FOUND THEN RETURN NULL; END IF;
    SELECT * INTO current_note FROM public.notes WHERE resource_id=target;
    IF NOT FOUND THEN RAISE EXCEPTION 'Note snapshot missing content' USING ERRCODE='23514'; END IF;
    SELECT * INTO latest FROM public.note_revisions WHERE note_id=target ORDER BY version DESC LIMIT 1;
    IF NOT FOUND OR latest.version<>current_version OR
       (latest.title,latest.content_format,latest.content_schema_version,latest.content) IS DISTINCT FROM
       (current_note.title,current_note.content_format,current_note.content_schema_version,current_note.content)
    THEN RAISE EXCEPTION 'Current note and revision disagree' USING ERRCODE='23514'; END IF;
    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER resource_note_snapshot AFTER INSERT OR UPDATE ON public.resources DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.check_note_snapshot();
CREATE CONSTRAINT TRIGGER note_content_snapshot AFTER INSERT OR UPDATE ON public.notes DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.check_note_snapshot();
CREATE CONSTRAINT TRIGGER revision_snapshot AFTER INSERT ON public.note_revisions DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.check_note_snapshot();
REVOKE ALL ON FUNCTION public.check_note_snapshot() FROM PUBLIC,notes_runtime;
