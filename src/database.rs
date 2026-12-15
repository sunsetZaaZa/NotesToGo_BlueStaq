//! PostgreSQL connection, migration and transaction primitives. Resource ACL transactions share the same global lock.
use sqlx::{
    ConnectOptions, Connection, PgConnection, PgPool, Postgres, Transaction,
    migrate::Migrator,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use std::{env, fs, time::Duration};

pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");
const LOCK_KEY: i64 = 0x4e4f_5445_535f_4150; // NOTES_AP; reserved for application ACL transactions.

#[derive(Debug, Clone, Copy)]
pub struct DatabaseError(pub &'static str);
impl std::fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for DatabaseError {}

fn read_env(name: &str) -> Result<Option<String>, DatabaseError> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(_) => Err(DatabaseError("invalid database configuration encoding")),
    }
}

fn load_url(name: &str) -> Result<Option<String>, DatabaseError> {
    let value = read_env(name)?;
    let file = read_env(&format!("{name}_FILE"))?;
    let value = match (value, file) {
        (Some(_), Some(_)) => return Err(DatabaseError("configure database URL or URL file, not both")),
        (Some(value), None) => Some(value),
        (None, Some(path)) => Some(fs::read_to_string(path).map_err(|_| DatabaseError("database URL file unreadable"))?),
        (None, None) => None,
    };
    match value {
        Some(value) if value.trim().is_empty() => Err(DatabaseError("empty database URL")),
        Some(value) => Ok(Some(value.trim().to_owned())),
        None => Ok(None),
    }
}

fn options(url: &str) -> Result<PgConnectOptions, DatabaseError> {
    let options = url.parse::<PgConnectOptions>().map_err(|_| DatabaseError("invalid database URL"))?;
    // Disable SQL and bind value logging. URLs, SQL, database errors never enter API logs.
    Ok(options.disable_statement_logging())
}

pub fn runtime_pool() -> Result<Option<PgPool>, DatabaseError> {
    let Some(url) = load_url("NOTES_DATABASE_URL")? else { return Ok(None) };
    let max = read_env("NOTES_DB_MAX_CONNECTIONS")?.unwrap_or_else(|| "10".to_owned())
        .parse::<u32>().ok().filter(|n| (1..=50).contains(n))
        .ok_or(DatabaseError("NOTES_DB_MAX_CONNECTIONS must be 1..50"))?;
    let pool = PgPoolOptions::new()
        .max_connections(max)
        .acquire_timeout(Duration::from_secs(2))
        .after_connect(|conn, _| Box::pin(async move {
            // Default deny: never run the API with owner, superuser or BYPASSRLS privileges.
            let allowed: bool = sqlx::query_scalar("SELECT current_database() = 'notes_service' AND current_user = 'notes_runtime' AND NOT (rolsuper OR rolbypassrls OR rolcreaterole OR rolcreatedb) FROM pg_catalog.pg_roles WHERE rolname = current_user")
                .fetch_one(&mut *conn).await?;
            if !allowed { return Err(sqlx::Error::Protocol("unexpected database role".into())); }
            sqlx::query("SET statement_timeout = '5s'").execute(&mut *conn).await?;
            sqlx::query("SET search_path = pg_catalog, public").execute(&mut *conn).await?;
            Ok(())
        }))
        .connect_lazy_with(options(&url)?);
    Ok(Some(pool))
}

/// Match every applied migration checksum to the embedded immutable migration set.
/// A healthy database alone does not imply application readiness without identity-provider readiness.
pub async fn schema_ready(pool: &PgPool) -> bool {
    let check = async {
        let rows: Vec<(i64, Vec<u8>, bool)> = sqlx::query_as(
            "SELECT version, checksum, success FROM public._sqlx_migrations ORDER BY version",
        ).fetch_all(pool).await.ok()?;
        let expected = MIGRATOR.iter();
        if rows.len() != expected.len() { return Some(false); }
        Some(rows.iter().zip(expected).all(|((version,checksum,success),migration)|
            *success && *version == migration.version && checksum.as_slice() == migration.checksum.as_ref()))
    };
    matches!(tokio::time::timeout(Duration::from_secs(3), check).await, Ok(Some(true)))
}

/// Separate process/credential. SQLx owns migration locking and checksum verification.
/// Dedicated connection ensures timeout/error never returns a locked session to a pool.
pub async fn migrate_from_env() -> Result<(), DatabaseError> {
    let url = load_url("NOTES_MIGRATION_DATABASE_URL")?.ok_or(DatabaseError("migration database URL required"))?;
    let opts = options(&url)?;
    let result = tokio::time::timeout(Duration::from_secs(120), async {
        let mut conn = PgConnection::connect_with(&opts).await.map_err(|_| DatabaseError("migration database connection failed"))?;
        let allowed: bool = sqlx::query_scalar("SELECT current_database() = 'notes_service' AND current_user = 'notes_migrator' AND NOT (rolsuper OR rolbypassrls OR rolcreaterole OR rolcreatedb) FROM pg_catalog.pg_roles WHERE rolname = current_user")
            .fetch_one(&mut conn).await.map_err(|_| DatabaseError("migration role verification failed"))?;
        if !allowed { return Err(DatabaseError("migration requires notes_migrator role")); }
        // SQLx creates _sqlx_migrations in the first schema on search_path.
        sqlx::query("SET search_path = public, pg_catalog").execute(&mut conn).await.map_err(|_| DatabaseError("migration search path failed"))?;
        sqlx::query("SET lock_timeout = '10s'").execute(&mut conn).await.map_err(|_| DatabaseError("migration lock timeout setup failed"))?;
        sqlx::query("SET statement_timeout = '60s'").execute(&mut conn).await.map_err(|_| DatabaseError("migration statement timeout setup failed"))?;
        MIGRATOR.run(&mut conn).await.map_err(|_| DatabaseError("migration failed; inspect PostgreSQL privately"))?;
        conn.close().await.map_err(|_| DatabaseError("migration connection close failed"))?;
        Ok(())
    }).await;
    result.map_err(|_| DatabaseError("migration timed out"))?
}

/// First statement of application transactions: one bounded shared/exclusive ACL lock.
/// Subsequent permission reads must use this transaction (READ COMMITTED).
pub async fn begin_acl(pool: &PgPool, write: bool) -> Result<Transaction<'_, Postgres>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    // SET TRANSACTION is transaction setup, not an application read.
    sqlx::query("SET TRANSACTION ISOLATION LEVEL READ COMMITTED").execute(&mut *tx).await?;
    sqlx::query("SET LOCAL lock_timeout = '2s'").execute(&mut *tx).await?;
    let query = if write { "SELECT pg_advisory_xact_lock($1)" } else { "SELECT pg_advisory_xact_lock_shared($1)" };
    sqlx::query(query).bind(LOCK_KEY).execute(&mut *tx).await?;
    // Blank context even for a reused connection; local scope is undone at end.
    sqlx::query("SELECT set_config('notes.actor_id', '', true)").execute(&mut *tx).await?;
    Ok(tx)
}

/// Bind the actor only after validated identity provisioning/lookup, on this transaction.
/// No request parameter is allowed to provide this value.
pub(crate) async fn bind_actor(tx: &mut Transaction<'_, Postgres>, user: uuid::Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT set_config('notes.actor_id', $1, true)")
        .bind(user.to_string()).execute(&mut **tx).await?;
    Ok(())
}
