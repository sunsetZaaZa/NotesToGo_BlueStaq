//! Run only against the disposable migrated database used by CI.
use notes_service::{authentication::Actor, authorization::{self, AccessError, Capability}, database::begin_acl};
use sqlx::{Connection, PgConnection, postgres::PgPoolOptions};
use uuid::Uuid;

fn actor(subject: Uuid) -> Actor {
    Actor { issuer: "note05-pool-fixture".into(), subject: subject.to_string(), verified_email: None }
}

#[tokio::test]
#[ignore = "requires disposable migrated PostgreSQL and separate credentials"]
async fn actor_context_is_transaction_local_and_guards_agree_with_rls() {
    assert_eq!(std::env::var("NOTES_TEST_FRESH_DATABASE").as_deref(), Ok("1"));
    let mut admin = PgConnection::connect(&std::env::var("NOTES_MIGRATION_DATABASE_URL").unwrap()).await.unwrap();
    let correct: bool = sqlx::query_scalar("SELECT current_user='notes_migrator' AND current_database()='notes_service'").fetch_one(&mut admin).await.unwrap();
    assert!(correct);
    let owner = Uuid::new_v4(); let other = Uuid::new_v4(); let note = Uuid::new_v4();
    let mut fixture = admin.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)").bind(0x4e4f_5445_535f_4150_i64).execute(&mut *fixture).await.unwrap();
    for id in [owner,other] {
        sqlx::query("INSERT INTO public.users(id,issuer,subject) VALUES($1,'note05-pool-fixture',$2)")
            .bind(id).bind(id.to_string()).execute(&mut *fixture).await.unwrap();
    }
    sqlx::query("INSERT INTO public.resources(id,kind,owner_id,created_by) VALUES($1,'note',$2,$2)").bind(note).bind(owner).execute(&mut *fixture).await.unwrap();
    sqlx::query("INSERT INTO public.notes(resource_id,title,content_format,content) VALUES($1,'ACL fixture','plain_text','{\"text\":\"fixture\"}')").bind(note).execute(&mut *fixture).await.unwrap();
    sqlx::query("INSERT INTO public.note_revisions(note_id,version,title,content_format,content,content_schema_version,author_id) SELECT resource_id,1,title,content_format,content,1,$2 FROM public.notes WHERE resource_id=$1").bind(note).bind(owner).execute(&mut *fixture).await.unwrap();
    fixture.commit().await.unwrap();
    let pool = PgPoolOptions::new().max_connections(1).connect(&std::env::var("NOTES_DATABASE_URL").unwrap()).await.unwrap();
    let (mut tx, id) = authorization::begin_existing_actor(&pool,&actor(owner),false).await.unwrap();
    assert_eq!(id,owner);
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()").fetch_one(&mut *tx).await.unwrap();
    assert!(authorization::require(&mut tx,note,&[Capability::Read,Capability::Edit]).await.is_ok());
    assert_eq!(authorization::visible_parent(&mut tx,note).await.unwrap(),None);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM public.notes WHERE resource_id=$1").bind(note).fetch_one(&mut *tx).await.unwrap();
    assert_eq!(count,1);
    tx.commit().await.unwrap();
    let (mut tx, _) = authorization::begin_existing_actor(&pool,&actor(other),false).await.unwrap();
    let reused: i32 = sqlx::query_scalar("SELECT pg_backend_pid()").fetch_one(&mut *tx).await.unwrap();
    assert_eq!(pid,reused);
    assert_eq!(authorization::require(&mut tx,note,&[Capability::Read]).await,Err(AccessError::Hidden));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM public.notes WHERE resource_id=$1").bind(note).fetch_one(&mut *tx).await.unwrap();
    assert_eq!(count,0);
    tx.rollback().await.unwrap();
    // Both commit and rollback must erase transaction-local actor context.
    let (tx,_) = authorization::begin_existing_actor(&pool,&actor(owner),false).await.unwrap();
    tx.rollback().await.unwrap();
    let mut tx = begin_acl(&pool,false).await.unwrap();
    assert_eq!(authorization::effective(&mut tx,note).await.unwrap().bits(),0);
    tx.commit().await.unwrap();
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM public.notes WHERE resource_id=$1").bind(note).fetch_one(&pool).await.unwrap();
    assert_eq!(count,0);
    pool.close().await;
    // Fixture stays in the disposable database, destroyed by CI. Never run on live data.
}
