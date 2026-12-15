CREATE TABLE attachments (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    note_id uuid NOT NULL REFERENCES notes(resource_id),
    object_key uuid NOT NULL UNIQUE DEFAULT gen_random_uuid(),
    display_name text NOT NULL CHECK (length(display_name) BETWEEN 1 AND 255),
    bytes bigint NOT NULL CHECK (bytes >= 0),
    sha256 bytea NOT NULL CHECK (octet_length(sha256) = 32),
    content_type text NOT NULL CHECK (length(content_type) BETWEEN 1 AND 255),
    uploader_id uuid NOT NULL REFERENCES users(id),
    state text NOT NULL CHECK (state IN ('staged','ready','deleted','failed')),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (note_id,id)
);
CREATE INDEX attachments_note_state ON attachments(note_id,state);
CREATE TABLE revision_attachments (
    note_id uuid NOT NULL,
    version bigint NOT NULL,
    attachment_id uuid NOT NULL,
    PRIMARY KEY(note_id,version,attachment_id),
    FOREIGN KEY (note_id,version) REFERENCES note_revisions(note_id,version),
    FOREIGN KEY (note_id,attachment_id) REFERENCES attachments(note_id,id)
);
CREATE INDEX revision_attachments_by_attachment ON revision_attachments(attachment_id);
CREATE TABLE storage_jobs (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operation text NOT NULL CHECK (operation IN ('publish','delete')),
    object_key uuid NOT NULL,
    attempt_count integer NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
    next_attempt timestamptz NOT NULL DEFAULT now(),
    status text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','running','done','failed')),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX storage_jobs_active ON storage_jobs(operation,object_key) WHERE status IN ('pending','running');
CREATE INDEX storage_jobs_due ON storage_jobs(status,next_attempt);
