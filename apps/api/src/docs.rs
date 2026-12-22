//! (Mine.) The OpenAPI description of the API, served as Swagger UI at /docs.
//!
//! Each endpoint documents itself with `#[utoipa::path(...)]` right above its handler; this file only
//! lists them. When you add an endpoint: annotate the handler, then add it to `paths(...)` below.
//! Request and response types used in those annotations are picked up automatically.

use utoipa::{
    Modify, OpenApi,
    openapi::security::{ApiKey, ApiKeyValue, SecurityScheme},
};

use crate::auth::sessions::SESSION_COOKIE;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Gains API",
        description = "Bulking calculator + daily tracker. Sign in with **register** or **login**: the browser \
                       stores the `gains_session` cookie and sends it with every request after that, so \
                       \"Try it out\" on `/api/auth/me` works right away."
    ),
    paths(
        crate::health::healthz,
        crate::health::readyz,
        crate::profile::get_profile,
        crate::profile::put_profile,
        crate::auth::routes::register,
        crate::auth::routes::login,
        crate::auth::routes::logout,
        crate::auth::routes::me,
        crate::checkins::list_checkins,
        crate::checkins::put_checkin,
        crate::checkins::delete_checkin,
        crate::account::get_account,
        crate::account::update_account,
        crate::stats::get_stats,
        crate::leaderboard::get_leaderboard
    ),
    tags(
        (name = "auth", description = "Accounts and sign-in"),
        (name = "health", description = "Probes for Docker and Kubernetes"),
        (name = "profile", description = "Your saved calculator inputs"),
        (name = "checkins", description = "Your daily log"),
        (name = "account", description = "Your settings"),
        (name = "stats", description = "Streaks and consistency"),
        (name = "leaderboard", description = "Public streak rankings")
    ),
    modifiers(&SessionCookie),
)]
pub struct ApiDoc;

/// Describes the session cookie, so endpoints marked `security(("session" = []))` show a lock icon.
struct SessionCookie;

impl Modify for SessionCookie {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme("session", SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::new(SESSION_COOKIE))));
    }
}
