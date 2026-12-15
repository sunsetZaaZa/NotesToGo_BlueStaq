CREATE TABLE audit_events (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    actor_id uuid REFERENCES users(id),
    action text NOT NULL CHECK (length(action) BETWEEN 1 AND 128),
    resource_id uuid,
    share_id uuid,
    metadata jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(metadata) = 'object' AND octet_length(metadata::text) <= 16384),
    correlation_id uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
-- Resource/share identifiers intentionally survive purge; no content or credentials.
CREATE INDEX audit_resource_time ON audit_events(resource_id,created_at DESC);
CREATE INDEX audit_share_time ON audit_events(share_id,created_at DESC);
CREATE TABLE tags (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    owner_id uuid NOT NULL REFERENCES users(id),
    label text NOT NULL CHECK (length(btrim(label)) BETWEEN 1 AND 128),
    normalized_label text NOT NULL CHECK (length(normalized_label) BETWEEN 1 AND 512),
    UNIQUE (owner_id,normalized_label), UNIQUE (id,owner_id)
);
CREATE TABLE note_tags (
    note_id uuid NOT NULL REFERENCES notes(resource_id),
    tag_id uuid NOT NULL,
    owner_id uuid NOT NULL,
    PRIMARY KEY (note_id,tag_id),
    FOREIGN KEY (note_id,owner_id) REFERENCES resources(id,owner_id),
    FOREIGN KEY (tag_id,owner_id) REFERENCES tags(id,owner_id)
);
CREATE INDEX note_tags_by_tag ON note_tags(tag_id);
CREATE TABLE user_resource_preferences (
    user_id uuid NOT NULL REFERENCES users(id),
    resource_id uuid NOT NULL REFERENCES resources(id),
    favorite boolean NOT NULL DEFAULT false,
    pinned boolean NOT NULL DEFAULT false,
    PRIMARY KEY(user_id,resource_id)
);
