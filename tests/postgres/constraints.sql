\set ON_ERROR_STOP on
BEGIN;
-- Real PostgreSQL regression fixture; run as notes_migrator, rollback all rows.
INSERT INTO users(id,issuer,subject) VALUES
 ('00000000-0000-0000-0000-000000000001','test-issuer','alice'),
 ('00000000-0000-0000-0000-000000000002','test-issuer','bob'),
 ('00000000-0000-0000-0000-000000000003','test-issuer','charlie');
INSERT INTO teams(id,name,owner_id) VALUES ('10000000-0000-0000-0000-000000000001','Fixture','00000000-0000-0000-0000-000000000001');
INSERT INTO team_members(team_id,user_id,role) VALUES ('10000000-0000-0000-0000-000000000001','00000000-0000-0000-0000-000000000001','owner');
INSERT INTO resources(id,kind,owner_id,created_by) VALUES
 ('20000000-0000-0000-0000-000000000001','collection','00000000-0000-0000-0000-000000000001','00000000-0000-0000-0000-000000000001'),
 ('20000000-0000-0000-0000-000000000002','collection','00000000-0000-0000-0000-000000000002','00000000-0000-0000-0000-000000000002'),
 ('20000000-0000-0000-0000-000000000003','note','00000000-0000-0000-0000-000000000001','00000000-0000-0000-0000-000000000001');
INSERT INTO collections(resource_id,name) VALUES ('20000000-0000-0000-0000-000000000001','Root'),('20000000-0000-0000-0000-000000000002','Other root');
INSERT INTO notes(resource_id,title,content_format,content,search_text) VALUES ('20000000-0000-0000-0000-000000000003','Fixture','markdown','{"text":"hello"}','hello');
UPDATE resources SET parent_collection_id='20000000-0000-0000-0000-000000000001' WHERE id='20000000-0000-0000-0000-000000000003';
INSERT INTO note_revisions(note_id,version,title,content_format,content,content_schema_version,author_id)
VALUES ('20000000-0000-0000-0000-000000000003',1,'Fixture','markdown','{"text":"hello"}',1,'00000000-0000-0000-0000-000000000001');
INSERT INTO shares(id,resource_id,owner_id,resource_kind,grantor_id) VALUES
 ('30000000-0000-0000-0000-000000000001','20000000-0000-0000-0000-000000000001','00000000-0000-0000-0000-000000000001','collection','00000000-0000-0000-0000-000000000001'),
 ('30000000-0000-0000-0000-000000000002','20000000-0000-0000-0000-000000000003','00000000-0000-0000-0000-000000000001','note','00000000-0000-0000-0000-000000000002');
INSERT INTO share_recipients(id,share_id,grantor_id,owner_id,resource_kind,recipient_id,permissions) VALUES
 ('40000000-0000-0000-0000-000000000001','30000000-0000-0000-0000-000000000001','00000000-0000-0000-0000-000000000001','00000000-0000-0000-0000-000000000001','collection','00000000-0000-0000-0000-000000000002',9);
INSERT INTO share_recipients(id,share_id,grantor_id,owner_id,resource_kind,recipient_id,permissions,source_grant_id) VALUES
 ('40000000-0000-0000-0000-000000000002','30000000-0000-0000-0000-000000000002','00000000-0000-0000-0000-000000000002','00000000-0000-0000-0000-000000000001','note','00000000-0000-0000-0000-000000000003',1,'40000000-0000-0000-0000-000000000001');
SET CONSTRAINTS ALL IMMEDIATE;
-- Assert SQLSTATE, not generic failure. Each negative statement is rolled back.
CREATE FUNCTION pg_temp.expect_error(statement text, expected text) RETURNS void LANGUAGE plpgsql AS $$
BEGIN
  BEGIN
    EXECUTE statement;
  EXCEPTION WHEN OTHERS THEN
    IF SQLSTATE = expected THEN RETURN; END IF;
    RAISE;
  END;
  RAISE EXCEPTION 'Expected SQLSTATE %, but statement succeeded', expected;
END $$;
SELECT pg_temp.expect_error($q$INSERT INTO users(issuer,subject) VALUES ('test-issuer','alice')$q$,'23505');
SELECT pg_temp.expect_error($q$UPDATE users SET version=0 WHERE subject='alice'$q$,'23514');
SELECT pg_temp.expect_error($q$INSERT INTO team_members(team_id,user_id,role) VALUES ('10000000-0000-0000-0000-000000000001','00000000-0000-0000-0000-000000000002','owner')$q$,'23505');
SELECT pg_temp.expect_error($q$DELETE FROM team_members WHERE role='owner'$q$,'23503');
SELECT pg_temp.expect_error($q$INSERT INTO resources(kind,owner_id,created_by) VALUES ('note','00000000-0000-0000-0000-000000000001','00000000-0000-0000-0000-000000000001')$q$,'23503');
SELECT pg_temp.expect_error($q$INSERT INTO notes(resource_id,title,content_format,content) VALUES ('20000000-0000-0000-0000-000000000001','Wrong type','plain_text','{"text":"x"}')$q$,'23503');
SELECT pg_temp.expect_error($q$UPDATE resources SET parent_collection_id='20000000-0000-0000-0000-000000000002' WHERE kind='note'$q$,'23503');
SELECT pg_temp.expect_error($q$UPDATE resources SET parent_collection_id='20000000-0000-0000-0000-000000000003' WHERE id='20000000-0000-0000-0000-000000000001'$q$,'23503');
SELECT pg_temp.expect_error($q$UPDATE resources SET owner_id='00000000-0000-0000-0000-000000000002' WHERE kind='note'$q$,'23514');
SELECT pg_temp.expect_error($q$UPDATE notes SET title='without snapshot'$q$,'23514');
SELECT pg_temp.expect_error($q$UPDATE resources SET version=version+1 WHERE kind='note'$q$,'23514');
SELECT pg_temp.expect_error($q$INSERT INTO note_revisions(note_id,version,title,content_format,content,content_schema_version,author_id) SELECT note_id,3,title,content_format,content,content_schema_version,author_id FROM note_revisions WHERE version=1$q$,'23514');
SELECT pg_temp.expect_error($q$UPDATE notes SET content='{}'$q$,'23514');
SELECT pg_temp.expect_error($q$UPDATE notes SET content_format='rich_text',content='{"type":"doc"}'$q$,'23514');
SELECT pg_temp.expect_error($q$UPDATE share_recipients SET permissions=17 WHERE resource_kind='note'$q$,'23514');
SELECT pg_temp.expect_error($q$UPDATE share_recipients SET permissions=129 WHERE resource_kind='note'$q$,'23514');
SELECT pg_temp.expect_error($q$UPDATE share_recipients SET source_grant_id=NULL WHERE resource_kind='note'$q$,'23514');
UPDATE share_recipients SET revoked_at=now() WHERE resource_kind='note';
SELECT pg_temp.expect_error($q$UPDATE share_recipients SET revoked_at=NULL WHERE resource_kind='note'$q$,'23514');
DO $$ BEGIN
  IF NOT EXISTS (SELECT FROM notes WHERE search_vector @@ plainto_tsquery('simple','hello')) THEN RAISE EXCEPTION 'missing search vector'; END IF;
END $$;
ROLLBACK;
