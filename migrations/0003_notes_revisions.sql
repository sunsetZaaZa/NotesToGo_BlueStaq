CREATE FUNCTION valid_note_content(format text, body jsonb) RETURNS boolean
LANGUAGE sql IMMUTABLE STRICT SET search_path = pg_catalog AS $$
    SELECT COALESCE(jsonb_typeof(body) = 'object' AND
      CASE WHEN format IN ('plain_text','markdown') THEN jsonb_typeof(body->'text') = 'string'
           WHEN format = 'rich_text' THEN body->>'type' = 'doc' AND jsonb_typeof(body->'content') = 'array'
           ELSE false END, false)
$$;
CREATE TABLE notes (
    resource_id uuid PRIMARY KEY,
    kind text GENERATED ALWAYS AS ('note'::text) STORED,
    title text NOT NULL CHECK (length(title) BETWEEN 1 AND 512),
    content_format text NOT NULL,
    content jsonb NOT NULL CHECK (valid_note_content(content_format,content)),
    content_schema_version integer NOT NULL DEFAULT 1 CHECK (content_schema_version > 0),
    search_text text NOT NULL DEFAULT '',
    search_vector tsvector GENERATED ALWAYS AS
        (to_tsvector('simple'::regconfig, title || ' ' || search_text)) STORED,
    FOREIGN KEY (resource_id,kind) REFERENCES resources(id,kind)
);
CREATE INDEX notes_search_gin ON notes USING gin(search_vector);
ALTER TABLE resources ADD COLUMN note_detail uuid GENERATED ALWAYS AS
    (CASE WHEN kind = 'note' THEN id END) STORED;
ALTER TABLE resources ADD CONSTRAINT note_detail_required
    FOREIGN KEY (note_detail) REFERENCES notes(resource_id) DEFERRABLE INITIALLY DEFERRED;
CREATE TABLE note_revisions (
    note_id uuid NOT NULL REFERENCES notes(resource_id),
    version bigint NOT NULL CHECK (version > 0),
    title text NOT NULL CHECK (length(title) BETWEEN 1 AND 512),
    content_format text NOT NULL,
    content jsonb NOT NULL CHECK (valid_note_content(content_format,content)),
    content_schema_version integer NOT NULL CHECK (content_schema_version > 0),
    author_id uuid NOT NULL REFERENCES users(id),
    created_at timestamptz NOT NULL DEFAULT now(),
    restored_from_version bigint CHECK (restored_from_version > 0 AND restored_from_version < version),
    PRIMARY KEY(note_id,version),
    FOREIGN KEY (note_id,restored_from_version) REFERENCES note_revisions(note_id,version)
);
-- Application transaction establishes contiguous snapshots in NOTE-07/08.
-- Runtime role has no UPDATE/DELETE on revisions; later purge needs a reviewed path.
