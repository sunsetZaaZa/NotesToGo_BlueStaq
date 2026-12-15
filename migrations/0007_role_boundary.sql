-- Same owner is necessary for delegation; exact resource coverage is checked in NOTE-05.
ALTER TABLE share_recipients ADD CONSTRAINT grant_source_owner_key UNIQUE(id,recipient_id,owner_id);
ALTER TABLE share_recipients ADD CONSTRAINT grant_source_same_owner
    FOREIGN KEY (source_grant_id,grantor_id,owner_id) REFERENCES share_recipients(id,recipient_id,owner_id);
-- No application data grants before the central authorization model is implemented.
REVOKE ALL ON SCHEMA public FROM PUBLIC;
REVOKE ALL ON ALL TABLES IN SCHEMA public FROM PUBLIC, notes_runtime;
REVOKE ALL ON ALL SEQUENCES IN SCHEMA public FROM PUBLIC, notes_runtime;
REVOKE EXECUTE ON ALL FUNCTIONS IN SCHEMA public FROM PUBLIC, notes_runtime;
GRANT USAGE ON SCHEMA public TO notes_runtime;
GRANT SELECT ON TABLE public._sqlx_migrations TO notes_runtime;
ALTER DEFAULT PRIVILEGES IN SCHEMA public REVOKE EXECUTE ON FUNCTIONS FROM PUBLIC;
