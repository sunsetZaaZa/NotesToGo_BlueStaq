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
    prefix.run_direct(&mut conn).await.unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert!(!schema_ready(&pool).await);
    let (a,b) = tokio::join!(migrate_from_env(), migrate_from_env());
    a.unwrap(); b.unwrap();
    migrate_from_env().await.unwrap();
    assert!(schema_ready(&pool).await);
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
