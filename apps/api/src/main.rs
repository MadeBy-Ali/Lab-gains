//! Runs the API: read config, connect to Postgres, apply migrations, serve.
//! Stops gracefully on Ctrl+C or SIGTERM (what Docker and Kubernetes send before stopping a container):
//! stop accepting new connections, let in-flight requests finish, then exit.

use std::time::Duration;

use gains_api::{app, config::Config, state::AppState};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "gains_api=debug,tower_http=info".into()))
        .init();

    let config = Config::from_env().unwrap_or_else(|e| panic!("invalid configuration: {e}"));

    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
        .expect("can't connect to Postgres (is `docker compose up -d db` running?)");

    sqlx::migrate!("./migrations").run(&db).await.expect("migrations failed");

    let addr = format!("{}:{}", config.host, config.port);
    let listener = TcpListener::bind(&addr).await.expect("can't bind the port");
    tracing::info!("gains api listening on http://{addr}");

    axum::serve(listener, app(AppState::new(db, config)))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server error");
}

async fn shutdown_signal() {
    let ctrl_c = async { tokio::signal::ctrl_c().await.expect("ctrl-c handler") };
    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("SIGTERM handler").recv().await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = terminate => {} }
    tracing::info!("shutdown signal received, finishing in-flight requests");
}
