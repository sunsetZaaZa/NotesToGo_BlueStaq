-- NOTE-04 application administration only. Content tables remain inaccessible.
GRANT SELECT ON users TO notes_runtime;
GRANT INSERT (issuer, subject) ON users TO notes_runtime;
GRANT UPDATE (display_name, preferences, version, updated_at) ON users TO notes_runtime;
GRANT SELECT, INSERT, DELETE ON teams, team_members, team_invitations TO notes_runtime;
GRANT UPDATE (name, description, owner_id, version, updated_at) ON teams TO notes_runtime;
GRANT UPDATE (role) ON team_members TO notes_runtime;
GRANT UPDATE (used_at, revoked_at) ON team_invitations TO notes_runtime;
GRANT INSERT (actor_id, action, resource_id, metadata, correlation_id) ON audit_events TO notes_runtime;
-- Audit is append-only for runtime; no ability to change enabled, identity, or content.
