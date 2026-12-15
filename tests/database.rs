//! Opt-in integration test on a disposable, provisioned, EMPTY notes_service database.
use notes_service::database::{MIGRATOR, begin_acl, migrate_from_env, runtime_pool, schema_ready};
use sqlx::{Connection, PgConnection, migrate::Migrator};
use std::{env, fs, path::Path, time::Duration};

#[tokio::test]
#[ignore = "requires fresh dedicated PostgreSQL and both role credentials"]
async fn migration_upgrade_and_locking() {
    assert_eq!(env::var("NOTES_TEST_FRESH_DATABASE").as_deref(), Ok("1"));
    let url = env::var("NOTES_MIGRATION_DATABASE_URL").expect("migration URL required");
    let mut conn = PgConnection::connect(&url).await.expect("test DB connection failed");
    let empty: bool = sqlx::query_scalar("SELECT current_database()='notes_service' AND current_user='notes_migrator' AND to_regclass('public._sqlx_migrations') IS NULL AND to_regclass('public.users') IS NULL")
        .fetch_one(&mut conn).await.unwrap();
    assert!(empty, "test requires freshly provisioned empty database");
    let pool = runtime_pool().unwrap().unwrap();
    assert!(!schema_ready(&pool).await);
    // Apply the actual first migration through SQLx, then upgrade via the same production runner.
    let dir = env::temp_dir().join(format!("notes-migrations-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&dir).unwrap();
    fs::copy(Path::new("migrations/0001_identity_teams.sql"), dir.join("0001_identity_teams.sql")).unwrap();
    let prefix = Migrator::new(dir.as_path()).await.unwrap();
    prefix.run(&mut conn).await.unwrap();
    // Upgrade the real NOTE-07 prefix, including preexisting historical content.
    for entry in fs::read_dir("migrations").unwrap() {
        let entry=entry.unwrap(); let name=entry.file_name();
        let number=name.to_string_lossy().split('_').next().unwrap().parse::<u32>().unwrap();
        if number<=16 {fs::copy(entry.path(),dir.join(name)).unwrap();}
    }
    Migrator::new(dir.as_path()).await.unwrap().run(&mut conn).await.unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert!(!schema_ready(&pool).await);
    let user=uuid::Uuid::new_v4();let note=uuid::Uuid::new_v4();
    let mut fixture=conn.begin().await.unwrap();
    sqlx::query("INSERT INTO public.users(id,issuer,subject) VALUES($1,'note08-upgrade','fixture')").bind(user).execute(&mut *fixture).await.unwrap();
    sqlx::query("INSERT INTO public.resources(id,kind,owner_id,created_by) VALUES($1,'note',$2,$2)").bind(note).bind(user).execute(&mut *fixture).await.unwrap();
    sqlx::query("INSERT INTO public.notes(resource_id,title,content_format,content) VALUES($1,'Upgrade fixture','plain_text',jsonb_build_object('text','preserve me'))").bind(note).execute(&mut *fixture).await.unwrap();
    fixture.commit().await.unwrap();
    // An incomplete pre-08 history blocks the upgrade. Repair only this synthetic fixture.
    assert!(migrate_from_env().await.is_err());
    let installed:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM public._sqlx_migrations WHERE version=17 AND success)").fetch_one(&mut conn).await.unwrap();assert!(!installed);
    sqlx::query("INSERT INTO public.note_revisions(note_id,version,title,content_format,content,content_schema_version,author_id) SELECT resource_id,1,title,content_format,content,1,$2 FROM public.notes WHERE resource_id=$1").bind(note).bind(user).execute(&mut conn).await.unwrap();
    let (a,b) = tokio::join!(migrate_from_env(), migrate_from_env());
    a.unwrap(); b.unwrap();
    migrate_from_env().await.unwrap();
    assert!(schema_ready(&pool).await);
    let content:serde_json::Value=sqlx::query_scalar("SELECT content FROM public.note_revisions WHERE note_id=$1 AND version=1").bind(note).fetch_one(&mut conn).await.unwrap();assert_eq!(content,serde_json::json!({"text":"preserve me"}));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM public._sqlx_migrations").fetch_one(&mut conn).await.unwrap();
    assert_eq!(count as usize, MIGRATOR.iter().count());
    // Confirm checksum drift fails closed, then restore it before completing test.
    let original: Vec<u8> = sqlx::query_scalar("SELECT checksum FROM public._sqlx_migrations WHERE version=1").fetch_one(&mut conn).await.unwrap();
    sqlx::query("UPDATE public._sqlx_migrations SET checksum='\\x00' WHERE version=1").execute(&mut conn).await.unwrap();
    assert!(!schema_ready(&pool).await);
    sqlx::query("UPDATE public._sqlx_migrations SET checksum=$1 WHERE version=1").bind(original).execute(&mut conn).await.unwrap();
    assert!(schema_ready(&pool).await);
    let first = begin_acl(&pool, false).await.unwrap();
    let second = begin_acl(&pool, false).await.unwrap();
    let blocked = tokio::time::timeout(Duration::from_secs(4), begin_acl(&pool, true)).await.unwrap();
    assert!(blocked.is_err());
    first.rollback().await.unwrap(); second.rollback().await.unwrap();
    begin_acl(&pool, true).await.unwrap().rollback().await.unwrap();
    pool.close().await;
}
