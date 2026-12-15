CREATE TABLE shares (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    resource_id uuid NOT NULL,
    owner_id uuid NOT NULL,
    resource_kind text NOT NULL,
    grantor_id uuid NOT NULL REFERENCES users(id),
    version bigint NOT NULL DEFAULT 1 CHECK (version > 0),
    revoked_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (resource_id,owner_id,resource_kind) REFERENCES resources(id,owner_id,kind),
    UNIQUE (id,grantor_id,owner_id,resource_kind)
);
CREATE INDEX shares_resource ON shares(resource_id);
CREATE INDEX shares_grantor ON shares(grantor_id);
CREATE TABLE share_recipients (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    share_id uuid NOT NULL,
    grantor_id uuid NOT NULL,
    owner_id uuid NOT NULL,
    resource_kind text NOT NULL,
    recipient_id uuid NOT NULL REFERENCES users(id),
    source_grant_id uuid,
    -- read=1 edit=2 history=4 share=8 delegate=16 duplicate=32 export=64
    -- createChildren=128 deleteChildren=256 moveChildren=512
    permissions integer NOT NULL DEFAULT 1 CHECK (permissions BETWEEN 1 AND 1023 AND (permissions & 1) = 1),
    revoked_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (id,recipient_id),
    FOREIGN KEY (share_id,grantor_id,owner_id,resource_kind) REFERENCES shares(id,grantor_id,owner_id,resource_kind),
    FOREIGN KEY (source_grant_id,grantor_id) REFERENCES share_recipients(id,recipient_id),
    CHECK (recipient_id <> grantor_id AND recipient_id <> owner_id),
    CHECK ((source_grant_id IS NULL) = (grantor_id = owner_id)),
    CHECK (source_grant_id IS DISTINCT FROM id),
    CHECK ((permissions & 16) = 0 OR (permissions & 8) = 8),
    CHECK (resource_kind = 'collection' OR (permissions & 896) = 0)
);
CREATE UNIQUE INDEX active_recipient_per_share ON share_recipients(share_id,recipient_id) WHERE revoked_at IS NULL;
CREATE INDEX grants_by_recipient ON share_recipients(recipient_id) WHERE revoked_at IS NULL;
CREATE INDEX grants_by_source ON share_recipients(source_grant_id);
-- Exact scope, capability ceilings, cycles and revocation are checked by NOTE-05/09
-- under a transaction lock; the schema alone is not an authorization engine.
CREATE FUNCTION prevent_grant_lineage_change() RETURNS trigger LANGUAGE plpgsql
SET search_path = pg_catalog, public AS $$
BEGIN
    IF (NEW.id,NEW.share_id,NEW.grantor_id,NEW.owner_id,NEW.resource_kind,NEW.recipient_id,NEW.source_grant_id)
       IS DISTINCT FROM (OLD.id,OLD.share_id,OLD.grantor_id,OLD.owner_id,OLD.resource_kind,OLD.recipient_id,OLD.source_grant_id)
       OR (OLD.revoked_at IS NOT NULL AND NEW.revoked_at IS DISTINCT FROM OLD.revoked_at) THEN
        RAISE EXCEPTION 'grant lineage and revocation are immutable' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER immutable_grant_lineage BEFORE UPDATE ON share_recipients
FOR EACH ROW EXECUTE FUNCTION prevent_grant_lineage_change();
CREATE FUNCTION prevent_share_identity_change() RETURNS trigger LANGUAGE plpgsql
SET search_path = pg_catalog, public AS $$
BEGIN
    IF (NEW.id,NEW.resource_id,NEW.owner_id,NEW.resource_kind,NEW.grantor_id)
       IS DISTINCT FROM (OLD.id,OLD.resource_id,OLD.owner_id,OLD.resource_kind,OLD.grantor_id)
       OR (OLD.revoked_at IS NOT NULL AND NEW.revoked_at IS DISTINCT FROM OLD.revoked_at) THEN
        RAISE EXCEPTION 'share identity and revocation are immutable' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER immutable_share_identity BEFORE UPDATE ON shares
FOR EACH ROW EXECUTE FUNCTION prevent_share_identity_change();
