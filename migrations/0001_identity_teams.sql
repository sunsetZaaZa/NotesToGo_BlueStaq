-- Application identities only. Passwords and identity sessions belong to Rauthy.
CREATE TABLE users (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    issuer text NOT NULL CHECK (length(issuer) BETWEEN 1 AND 2048),
    subject text NOT NULL CHECK (length(subject) BETWEEN 1 AND 512),
    display_name text CHECK (length(display_name) <= 512),
    verified_email text CHECK (length(verified_email) <= 320),
    enabled boolean NOT NULL DEFAULT true,
    preferences jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(preferences) = 'object'),
    version bigint NOT NULL DEFAULT 1 CHECK (version > 0),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (issuer, subject)
);
CREATE TABLE teams (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name text NOT NULL CHECK (length(btrim(name)) BETWEEN 1 AND 512),
    description text NOT NULL DEFAULT '' CHECK (length(description) <= 8192),
    owner_id uuid NOT NULL REFERENCES users(id),
    owner_role text GENERATED ALWAYS AS ('owner'::text) STORED,
    version bigint NOT NULL DEFAULT 1 CHECK (version > 0),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE team_members (
    team_id uuid NOT NULL REFERENCES teams(id),
    user_id uuid NOT NULL REFERENCES users(id),
    role text NOT NULL CHECK (role IN ('owner','admin','member')),
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (team_id,user_id),
    UNIQUE (team_id,user_id,role)
);
CREATE UNIQUE INDEX team_single_owner ON team_members(team_id) WHERE role = 'owner';
ALTER TABLE teams ADD CONSTRAINT team_owner_membership
    FOREIGN KEY (id,owner_id,owner_role) REFERENCES team_members(team_id,user_id,role)
    DEFERRABLE INITIALLY DEFERRED;
CREATE INDEX membership_by_user ON team_members(user_id,team_id);
CREATE TABLE team_invitations (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    team_id uuid NOT NULL REFERENCES teams(id),
    created_by uuid NOT NULL REFERENCES users(id),
    target_user_id uuid REFERENCES users(id),
    target_email text CHECK (length(target_email) BETWEEN 1 AND 320),
    token_hash bytea NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
    role text NOT NULL CHECK (role IN ('admin','member')),
    created_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL CHECK (expires_at > created_at),
    used_at timestamptz,
    revoked_at timestamptz,
    CHECK (num_nonnulls(target_user_id,target_email) = 1),
    CHECK (num_nonnulls(used_at,revoked_at) <= 1)
);
CREATE INDEX invitations_by_team ON team_invitations(team_id,expires_at);
