//! What every request handler can reach: the database pool and the config.
//! `Clone` is cheap here: a PgPool is a handle to a shared pool, and the config sits behind an Arc.

use std::sync::Arc;

use sqlx::PgPool;

use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
}

impl AppState {
    pub fn new(db: PgPool, config: Config) -> Self {
        Self { db, config: Arc::new(config) }
    }
}
