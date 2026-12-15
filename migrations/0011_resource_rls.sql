-- ACL source tables intentionally are NOT FORCE RLS: their migration owner is
-- the fixed SECURITY DEFINER reader in 0010. Runtime is NOBYPASSRLS, not owner.
ALTER TABLE public.resources ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.shares ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.share_recipients ENABLE ROW LEVEL SECURITY;
CREATE POLICY runtime_resource_read ON public.resources FOR SELECT TO notes_runtime
    USING ((public.acl_mask(id) & 1)=1);
-- Parent IDs are deliberately omitted; use acl_visible_parent instead.
GRANT SELECT (id,kind,owner_id,created_by,version,archived_at,created_at,updated_at)
    ON public.resources TO notes_runtime;

-- Content tables do not participate in the privileged ACL lookup. FORCE RLS
-- here, with an explicit migration-owner maintenance policy for fixtures/DDL.
ALTER TABLE public.collections ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.collections FORCE ROW LEVEL SECURITY;
CREATE POLICY migrator_collections ON public.collections TO notes_migrator USING (true) WITH CHECK (true);
CREATE POLICY runtime_collection_read ON public.collections FOR SELECT TO notes_runtime
    USING ((public.acl_mask(resource_id) & 1)=1);
GRANT SELECT ON public.collections TO notes_runtime;

ALTER TABLE public.notes ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.notes FORCE ROW LEVEL SECURITY;
CREATE POLICY migrator_notes ON public.notes TO notes_migrator USING (true) WITH CHECK (true);
CREATE POLICY runtime_note_read ON public.notes FOR SELECT TO notes_runtime
    USING ((public.acl_mask(resource_id) & 1)=1);
GRANT SELECT ON public.notes TO notes_runtime;

ALTER TABLE public.note_revisions ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.note_revisions FORCE ROW LEVEL SECURITY;
CREATE POLICY migrator_revisions ON public.note_revisions TO notes_migrator USING (true) WITH CHECK (true);
CREATE POLICY runtime_revision_read ON public.note_revisions FOR SELECT TO notes_runtime
    USING ((public.acl_mask(note_id) & 5)=5);
GRANT SELECT ON public.note_revisions TO notes_runtime;

-- Future features remain entirely private. No raw share/grant reads, content
-- inserts/updates/deletes, trash, attachment, or organization access yet.
ALTER TABLE public.attachments ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.revision_attachments ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.storage_jobs ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.tags ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.note_tags ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.user_resource_preferences ENABLE ROW LEVEL SECURITY;
