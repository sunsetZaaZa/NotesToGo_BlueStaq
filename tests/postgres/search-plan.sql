\set ON_ERROR_STOP on
-- Disposable real tables, rolled back. Plan output is evidence only when run.
BEGIN;
SET LOCAL statement_timeout='120s';
INSERT INTO public.users(id,issuer,subject) VALUES('a1100000-0000-4000-8000-000000000001','search-plan-fixture','owner');
WITH inserted AS (
  INSERT INTO public.resources(kind,owner_id,created_by)
    SELECT 'note','a1100000-0000-4000-8000-000000000001','a1100000-0000-4000-8000-000000000001' FROM generate_series(1,10000)
    RETURNING id
), numbered AS (SELECT id,row_number() OVER(ORDER BY id) AS seq FROM inserted)
INSERT INTO public.notes(resource_id,title,content_format,content,search_text)
SELECT id,'Fixture '||seq,'plain_text',jsonb_build_object('text',CASE WHEN seq%1000=0 THEN 'rareplanneedle' ELSE 'ordinary fixture text' END),CASE WHEN seq%1000=0 THEN 'rareplanneedle' ELSE 'ordinary fixture text' END FROM numbered;
INSERT INTO public.note_revisions(note_id,version,title,content_format,content,content_schema_version,author_id)
SELECT n.resource_id,1,n.title,n.content_format,n.content,n.content_schema_version,r.owner_id FROM public.notes n JOIN public.resources r ON r.id=n.resource_id WHERE r.owner_id='a1100000-0000-4000-8000-000000000001';
WITH inserted AS (
  INSERT INTO public.resources(kind,owner_id,created_by)
    SELECT 'collection','a1100000-0000-4000-8000-000000000001','a1100000-0000-4000-8000-000000000001' FROM generate_series(1,1000)
    RETURNING id
), numbered AS (SELECT id,row_number() OVER(ORDER BY id) AS seq FROM inserted)
INSERT INTO public.collections(resource_id,name)
SELECT id,CASE WHEN seq%100=0 THEN 'rareplanneedle' ELSE 'ordinary collection' END||' '||seq FROM numbered;
SET CONSTRAINTS ALL IMMEDIATE;
ANALYZE public.notes;
ANALYZE public.collections;
ANALYZE public.resources;
-- Plans include actual rows, buffers, chosen access path, and execution time.
EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) SELECT resource_id FROM public.notes WHERE search_vector @@ plainto_tsquery('simple','rareplanneedle');
EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) SELECT resource_id FROM public.collections WHERE to_tsvector('simple'::regconfig,name) @@ plainto_tsquery('simple','rareplanneedle');
SELECT set_config('notes.actor_id','a1100000-0000-4000-8000-000000000001',true);
EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) SELECT public.resource_search_page('all','all',NULL,'rareplanneedle',NULL,NULL,NULL,false,'relevance',NULL,false,51,true);
EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) SELECT public.resource_search_page('note','all',NULL,NULL,NULL,NULL,NULL,false,'id',NULL,false,51,false);
DO $$ BEGIN
  IF (SELECT count(*) FROM public.resource_search_page('all','all',NULL,'rareplanneedle',NULL,NULL,NULL,false,'relevance',NULL,false,51,true))<>20 THEN
    RAISE EXCEPTION 'unexpected search fixture result count'; END IF;
END $$;
ROLLBACK;
