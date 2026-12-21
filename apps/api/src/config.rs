//! Every setting comes from environment variables (12-factor). Locally they come from
//! `.cargo/config.toml`; in production, and later Kubernetes ConfigMaps/Secrets, from the environment.

use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    pub app_env: AppEnv,
    pub host: String,
    pub port: u16,
    pub database_url: String,
    /// Send the session cookie only over HTTPS. Must be true in production.
    pub cookie_secure: bool,
    pub session_days: i64,
    /// Serve Swagger UI at /docs and the OpenAPI JSON at /api-docs/openapi.json.
    pub api_docs: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnv {
    Development,
    Test,
    Production,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let app_env = match env::var("APP_ENV").as_deref() {
            Ok("production") => AppEnv::Production,
            Ok("test") => AppEnv::Test,
            Ok("development") | Err(_) => AppEnv::Development,
            Ok(other) => return Err(format!("APP_ENV: unknown value {other:?}")),
        };
        let config = Config {
            app_env,
            host: env::var("HOST").unwrap_or_else(|_| "0.0.0.0".into()),
            port: parse_or("PORT", 4181)?,
            database_url: env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is required".to_string())?,
            cookie_secure: parse_or("COOKIE_SECURE", false)?,
            session_days: parse_or("SESSION_DAYS", 30)?,
            api_docs: parse_or("API_DOCS", app_env != AppEnv::Production)?,
        };
        if config.app_env == AppEnv::Production && !config.cookie_secure {
            return Err("COOKIE_SECURE must be true in production".into());
        }
        if !(1..=365).contains(&config.session_days) {
            return Err("SESSION_DAYS must be between 1 and 365".into());
        }
        Ok(config)
    }

    /// The settings every test runs with.
    pub fn for_tests() -> Self {
        Config {
            app_env: AppEnv::Test,
            host: "127.0.0.1".into(),
            port: 0,
            database_url: String::new(),
            cookie_secure: false,
            session_days: 30,
            api_docs: true,
        }
    }
}

fn parse_or<T: std::str::FromStr>(key: &str, default: T) -> Result<T, String> {
    match env::var(key) {
        Ok(v) => v.parse().map_err(|_| format!("{key}: can't parse {v:?}")),
        Err(_) => Ok(default),
    }
}
