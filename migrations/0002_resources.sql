CREATE TABLE resources (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    kind text NOT NULL CHECK (kind IN ('note','collection')),
    owner_id uuid NOT NULL REFERENCES users(id),
    created_by uuid NOT NULL REFERENCES users(id),
    parent_collection_id uuid,
    parent_kind text GENERATED ALWAYS AS ('collection'::text) STORED,
    version bigint NOT NULL DEFAULT 1 CHECK (version > 0),
    archived_at timestamptz,
    deleted_at timestamptz,
    deletion_batch_id uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (id,owner_id), UNIQUE (id,kind), UNIQUE (id,owner_id,kind),
    CHECK (parent_collection_id IS DISTINCT FROM id),
    CHECK ((deleted_at IS NULL) = (deletion_batch_id IS NULL)),
    FOREIGN KEY (parent_collection_id,owner_id,parent_kind) REFERENCES resources(id,owner_id,kind)
);
CREATE INDEX resources_owner_parent ON resources(owner_id,parent_collection_id,deleted_at);
CREATE INDEX resources_parent ON resources(parent_collection_id);
CREATE INDEX resources_owner_updated ON resources(owner_id,updated_at DESC,id DESC);
CREATE FUNCTION prevent_resource_identity_change() RETURNS trigger LANGUAGE plpgsql
SET search_path = pg_catalog, public AS $$
BEGIN
    IF (NEW.id, NEW.owner_id, NEW.kind, NEW.created_by) IS DISTINCT FROM
       (OLD.id, OLD.owner_id, OLD.kind, OLD.created_by) THEN
        RAISE EXCEPTION 'resource identity is immutable' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER immutable_resource_identity BEFORE UPDATE ON resources
FOR EACH ROW EXECUTE FUNCTION prevent_resource_identity_change();
CREATE TABLE collections (
    resource_id uuid PRIMARY KEY,
    kind text GENERATED ALWAYS AS ('collection'::text) STORED,
    name text NOT NULL CHECK (length(btrim(name)) BETWEEN 1 AND 512),
    description text NOT NULL DEFAULT '' CHECK (length(description) <= 8192),
    FOREIGN KEY (resource_id,kind) REFERENCES resources(id,kind)
);
-- The reciprocal deferred FK requires a detail row at commit, not just a catalog stub.
ALTER TABLE resources ADD COLUMN collection_detail uuid GENERATED ALWAYS AS
    (CASE WHEN kind = 'collection' THEN id END) STORED;
ALTER TABLE resources ADD CONSTRAINT collection_detail_required
    FOREIGN KEY (collection_detail) REFERENCES collections(resource_id) DEFERRABLE INITIALLY DEFERRED;
