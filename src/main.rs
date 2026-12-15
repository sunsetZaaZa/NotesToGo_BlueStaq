use notes_service::{config::Config, authentication::{Provider, Settings}, database, storage, router_with_options};
use std::{io, process::ExitCode};

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::INFO)
        .init();
    let config = match Config::from_env() {
        Ok(config) => config,
        Err(error) => {
            tracing::error!(%error, "invalid configuration");
            return ExitCode::FAILURE;
        }
    };
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 1 && args[0] == "--migrate" {
        return match database::migrate_from_env().await {
            Ok(()) => { tracing::info!("database migrations complete"); ExitCode::SUCCESS }
            Err(error) => { tracing::error!(%error, "database migration failed"); ExitCode::FAILURE }
        };
    }
    if !args.is_empty() { tracing::error!("unsupported command arguments"); return ExitCode::FAILURE; }
    let pool = match database::runtime_pool() {
        Ok(pool) => pool,
        Err(error) => { tracing::error!(%error, "invalid database configuration"); return ExitCode::FAILURE; }
    };
    let identity = match Settings::from_env().and_then(|settings| settings.map(Provider::new).transpose()) {
        Ok(provider) => provider.map(std::sync::Arc::new),
        Err(error) => { tracing::error!(%error, "invalid identity configuration"); return ExitCode::FAILURE; }
    };
    if config.production && (pool.is_none() || identity.is_none() ||
        !std::env::var_os("NOTES_STORAGE_ROOT").is_some_and(|p| std::path::Path::new(&p).is_absolute())) {
        tracing::error!("production requires database, identity and explicit absolute storage root");
        return ExitCode::FAILURE;
    }
    if run(config, pool, identity).await.is_err() {
        // Avoid including configuration values or arbitrary OS error strings in logs.
        tracing::error!("server startup or execution failed");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

async fn run(config: Config, pool: Option<sqlx::PgPool>, identity: Option<notes_service::authentication::SharedProvider>) -> io::Result<()> {
    let listener = tokio::net::TcpListener::bind(config.bind).await?;
    // Register signal handlers before serving. If registration fails, fail startup.
    #[cfg(unix)]
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    #[cfg(unix)]
    let mut interrupt = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
    #[cfg(windows)]
    let mut interrupt = tokio::signal::windows::ctrl_c()?;
    #[cfg(windows)]
    let mut terminate = tokio::signal::windows::ctrl_break()?;
    tracing::info!(bind = %listener.local_addr()?, "REST server starting");
    let store=if pool.is_some() {
        let root=std::env::var_os("NOTES_STORAGE_ROOT").unwrap_or_else(|| "data/attachments".into());
        Some(storage::LocalStorage::open(std::path::PathBuf::from(root))?)
    } else {None};
    let worker=if let (Some(pool),Some(store))=(pool.clone(),store.clone()) {
        Some(tokio::spawn(async move {
            loop {
                if storage::reconcile(&pool,&store).await.is_err(){tracing::warn!("attachment reconciliation unavailable");}
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            }
        }))
    }else{None};
    let result=axum::serve(listener, router_with_options(pool, identity,store,config.docs_enabled))
        .with_graceful_shutdown(async move {
            tokio::select! {
                _ = interrupt.recv() => {},
                _ = terminate.recv() => {},
            }
            tracing::info!("shutdown requested");
        })
        .await;
    if let Some(worker)=worker {worker.abort();let _=worker.await;}
    result
}
