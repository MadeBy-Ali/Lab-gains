//! The Gains API as a library, so the binary (main.rs) and the tests build the exact same app.

pub mod auth;
pub mod checkins;
pub mod config;
pub mod error;
pub mod health;
pub mod profile;
pub mod state;

use axum::Router;
use tower_http::trace::TraceLayer;

use crate::{error::AppError, state::AppState};

/// Every route, wired together. Tests call this and send requests straight in, no network needed.
pub fn app(state: AppState) -> Router {
    Router::new()
        .merge(health::router())
        .nest("/api/auth", auth::routes::router())
        .nest("/api/profile", profile::router())
        .nest("/api/checkins", checkins::router())
        .fallback(|| async { AppError::not_found() })
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
