\set ON_ERROR_STOP on
\getenv runtime_password NOTES_RUNTIME_PASSWORD
\getenv migrator_password NOTES_MIGRATOR_PASSWORD
\getenv identity_password RAUTHY_DB_PASSWORD
-- Dedicated development cluster. Never apply to an unrelated database cluster.
SELECT 'CREATE ROLE notes_runtime LOGIN' WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname='notes_runtime') \gexec
SELECT 'CREATE ROLE notes_migrator LOGIN' WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname='notes_migrator') \gexec
SELECT 'CREATE ROLE rauthy_service LOGIN' WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname='rauthy_service') \gexec
ALTER ROLE notes_runtime NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS NOINHERIT PASSWORD :'runtime_password';
ALTER ROLE notes_migrator NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS NOINHERIT PASSWORD :'migrator_password';
ALTER ROLE rauthy_service NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS NOINHERIT PASSWORD :'identity_password';
-- Reject unexpected memberships instead of silently granting transitive authority.
DO $$ BEGIN
    IF EXISTS (SELECT FROM pg_auth_members m JOIN pg_roles r ON r.oid=m.member
               WHERE r.rolname IN ('notes_runtime','notes_migrator','rauthy_service')) THEN
        RAISE EXCEPTION 'unexpected application role membership';
    END IF;
END $$;
SELECT 'CREATE DATABASE notes_service OWNER notes_migrator' WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname='notes_service') \gexec
SELECT 'CREATE DATABASE rauthy OWNER rauthy_service' WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname='rauthy') \gexec
DO $$ BEGIN
    IF EXISTS (SELECT FROM pg_database WHERE (datname='notes_service' AND datdba <> 'notes_migrator'::regrole)
              OR (datname='rauthy' AND datdba <> 'rauthy_service'::regrole)) THEN
        RAISE EXCEPTION 'unexpected database ownership';
    END IF;
END $$;
REVOKE ALL ON DATABASE notes_service FROM PUBLIC, rauthy_service, notes_runtime;
GRANT CONNECT ON DATABASE notes_service TO notes_runtime;
REVOKE ALL ON DATABASE rauthy FROM PUBLIC, notes_runtime, notes_migrator;
\connect notes_service
REVOKE ALL ON SCHEMA public FROM PUBLIC, notes_runtime, rauthy_service;
GRANT USAGE ON SCHEMA public TO notes_runtime;
\connect rauthy
REVOKE ALL ON SCHEMA public FROM PUBLIC, notes_runtime, notes_migrator;
