use axum::{Json, Router, extract::State, routing::get};
use serde::{Deserialize, Serialize};

use crate::{
    auth::{extractor::CurrentUser, routes::looks_like_email},
    error::{AppError, JsonBody},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new().route("/", get(get_account).patch(update_account))
}

#[derive(Serialize, sqlx::FromRow, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Account {
    #[schema(example = "ali_01")]
    username: String,
    #[schema(example = "Ali")]
    display_name: String,
    #[schema(example = "ali@example.com")]
    email: Option<String>,
    #[schema(example = "Asia/Jakarta")]
    timezone: String,
    show_on_leaderboard: bool,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct AccountResponse {
    account: Account,
}

#[derive(Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountUpdate {
    /// 1–40 characters. This is the name the leaderboard shows.
    #[schema(example = "Ali")]
    display_name: Option<String>,
    /// Send `""` to remove your email.
    #[schema(example = "ali@example.com")]
    email: Option<String>,
    #[schema(example = "Asia/Jakarta")]
    timezone: Option<String>,
    show_on_leaderboard: Option<bool>,
}

/// Your account settings
#[utoipa::path(get, path = "/api/account", tag = "account", security(("session" = [])), responses(
    (status = 200, description = "Your settings", body = AccountResponse),
    (status = 401, description = "Not signed in", body = crate::error::ErrorBody),
))]
pub(crate) async fn get_account(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<AccountResponse>, AppError> {
    let account = sqlx::query_as::<_, Account>(
        "select username, display_name, email, timezone, show_on_leaderboard from users where id = $1",
    )
    .bind(user.id)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(AccountResponse { account }))
}

/// Change your settings
///
/// Send only the fields you want to change. `email: ""` removes your email.
#[utoipa::path(patch, path = "/api/account", tag = "account", security(("session" = [])),
    request_body = AccountUpdate,
    responses(
        (status = 200, description = "Saved", body = AccountResponse),
        (status = 400, description = "Nothing to change, or a value is invalid", body = crate::error::InvalidBody),
        (status = 401, description = "Not signed in", body = crate::error::ErrorBody),
        (status = 409, description = "That email is already used (`email_taken`)", body = crate::error::ErrorBody),
))]
pub(crate) async fn update_account(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    JsonBody(body): JsonBody<AccountUpdate>,
) -> Result<Json<AccountResponse>, AppError> {
    if body.display_name.is_none() && body.email.is_none() && body.timezone.is_none() && body.show_on_leaderboard.is_none() {
        return Err(AppError::invalid("body", "send at least one setting to change"));
    }

    let display_name = match body.display_name {
        Some(d) => {
            let d = d.trim().to_owned();
            if d.is_empty() || d.chars().count() > 40 {
                return Err(AppError::invalid("displayName", "1-40 characters"));
            }
            Some(d)
        }
        None => None,
    };

    let email = match body.email {
        Some(e) => {
            let e = e.trim().to_lowercase();
            if !e.is_empty() && !looks_like_email(&e) {
                return Err(AppError::invalid("email", "not a valid email"));
            }
            Some(e)
        }
        None => None,
    };

    if let Some(tz) = &body.timezone {
        tz.parse::<chrono_tz::Tz>().map_err(|_| AppError::invalid("timezone", "unknown timezone"))?;
    }

    let account = sqlx::query_as::<_, Account>(
        "update users set
           display_name        = coalesce($2, display_name),
           email               = case when $3::text is null then email
                                      when $3 = '' then null
                                      else $3 end,
           timezone            = coalesce($4, timezone),
           show_on_leaderboard = coalesce($5, show_on_leaderboard)
         where id = $1
         returning username, display_name, email, timezone, show_on_leaderboard",
    )
    .bind(user.id)
    .bind(&display_name)
    .bind(&email)
    .bind(&body.timezone)
    .bind(body.show_on_leaderboard)
    .fetch_one(&state.db)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(db) if db.is_unique_violation() => {
            AppError::conflict("email_taken", "That email is already taken")
        }
        _ => AppError::from(e),
    })?;
    Ok(Json(AccountResponse { account }))
}