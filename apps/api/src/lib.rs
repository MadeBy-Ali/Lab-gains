//! The Gains API as a library, so the binary (main.rs) and the tests build the exact same app.

pub mod account;
pub mod auth;
pub mod checkins;
pub mod config;
pub mod docs;
pub mod error;
pub mod health;
pub mod leaderboard;
pub mod profile;
pub mod state;
pub mod stats;

use axum::Router;
use tower_http::trace::TraceLayer;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::{error::AppError, state::AppState};

/// Every route, wired together. Tests call this and send requests straight in, no network needed.
pub fn app(state: AppState) -> Router {
    let mut router = Router::new()
        .merge(health::router())
        .nest("/api/auth", auth::routes::router())
        .nest("/api/profile", profile::router())
        .nest("/api/checkins", checkins::router())
        .nest("/api/account", account::router())
        .nest("/api/stats", stats::router())
        .nest("/api/leaderboard", leaderboard::router());

    // Swagger UI at /docs, the raw OpenAPI JSON at /api-docs/openapi.json (off by default in production)
    if state.config.api_docs {
        router = router.merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", docs::ApiDoc::openapi()));
    }

    router
        .fallback(|| async { AppError::not_found() })
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
