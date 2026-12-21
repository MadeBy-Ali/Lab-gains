use std::sync::LazyLock;

use axum::{
    Json, Router, 
    extract::State, 
    http::StatusCode, 
    routing::{get, post},
};

use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};

use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    extractor::CurrentUser,
    password::{hash_password, verify_password},
    sessions::{SESSION_COOKIE, create_session, delete_session},
    user::{PublicUser, SessionUser},
};

use crate::{
    error::{AppError, JsonBody}, state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/me", get(me))
}

#[derive(Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RegisterBody{
    /// 3–20 letters, numbers or `_`. Stored lowercase.
    #[schema(example = "ali_01")]
    username: String,
    /// 8–128 characters.
    #[schema(example = "correct horse battery")]
    password: String,
    /// Optional. Only used for password recovery. Stored lowercase.
    #[schema(example = "ali@example.com")]
    email: Option<String>,
    /// Optional, up to 40 characters. Defaults to the username as typed.
    #[schema(example = "Ali")]
    display_name: Option<String>,
    /// Optional IANA timezone; decides where "today" starts for streaks. Defaults to Asia/Jakarta.
    #[schema(example = "Asia/Jakarta")]
    timezone: Option<String>,
}

#[derive(Deserialize, utoipa::ToSchema)]
pub(crate) struct LoginBody{
    /// Any letter case.
    #[schema(example = "ali_01")]
    username: String,
    #[schema(example = "correct horse battery")]
    password: String
}

pub(crate) fn looks_like_email(e: &str) -> bool {
    let mut parts = e.split('@');
    match (parts.next(), parts.next(), parts.next()){
        (Some(local), Some(domain), None) => {
            !local.is_empty()
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
            && !e.chars().any(char::is_whitespace)
            && e.len() <= 254
        }
        _=> false,
    }
}

async fn hash_off_thread(plain: String) -> Result<String, AppError> {
    tokio::task::spawn_blocking(move || hash_password(&plain))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}
async fn sign_in(state: &AppState, jar: CookieJar, user_id: Uuid) -> Result<CookieJar, AppError> {
    let session = create_session(&state.db, user_id, state.config.session_days).await?;
    let cookie = Cookie::build((SESSION_COOKIE, session.token))
        .http_only(true)
        .same_site(SameSite::Lax)
        .path("/")
        .secure(state.config.cookie_secure)
        .max_age(cookie::time::Duration::days(state.config.session_days));
    Ok(jar.add(cookie))
}

/// Create an account and sign in
///
/// Creates the account, then sets the `gains_session` cookie so the new user is signed in right away.
#[utoipa::path(
    post, path = "/api/auth/register", tag = "auth",
    request_body = RegisterBody,
    responses(
        (status = 201, description = "Account created and session cookie set", body = crate::auth::user::UserResponse),
        (status = 400, description = "Invalid input", body = crate::error::InvalidBody),
        (status = 409, description = "Username or email already taken (`username_taken`, `email_taken`)", body = crate::error::ErrorBody),
    )
)]
pub(crate) async fn register(
    State(state): State<AppState>,
    jar: CookieJar,
    JsonBody(body): JsonBody<RegisterBody>,
) -> Result<(StatusCode, CookieJar, Json<Value>), AppError> {

    let username = body.username.trim();
    if !(3..=20).contains(&username.len()) || !username.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'){
        return Err(AppError::invalid("username", "3-20 letters, numbers or _"));
    }
    if !(8..=128).contains(&body.password.chars().count()){
        return Err(AppError::invalid("password", "8-128 characters"));
    }
    let email = match body.email {
        Some(e) => {
            let e = e.trim().to_lowercase();
            if !looks_like_email(&e) {
                return Err(AppError::invalid("email", "not a valid email"));
            }
            Some(e)
        }
        None => None,
    };

    let display_name = body
        .display_name
        .map(|d| d.trim().to_owned())
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| username.to_owned());

    if display_name.chars().count() > 40 {
        return Err(AppError::invalid("displayName", "at most 40 characters"));
    }

    let timezone = match body.timezone {
        Some(tz) => {
            tz.parse::<chrono_tz::Tz>()
                .map_err(|_| AppError::invalid("timezone", "unknwon timezone"))?;
            tz
        }
        None => "Asia/Jakarta".to_owned(),
    };

    let password_hash = hash_off_thread(body.password).await?;

    let user: SessionUser = sqlx::query_as(
        "insert into users (username, display_name, email, password_hash, timezone)
        values ($1, $2, $3, $4, $5)
        returning id, username, display_name, email, timezone",
    )
    .bind(username.to_lowercase())
    .bind(&display_name)
    .bind(&email)
    .bind(&password_hash)
    .bind(&timezone)
    .fetch_one(&state.db)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(db) if db.is_unique_violation() => {
            if db.constraint() == Some("users_email_key"){
                AppError::conflict("email_taken", "That email is already taken")
            } else {
                AppError::conflict("username_taken", "That username is already taken")
            }
        }
        _=> AppError::from(e),
    })?;

    let jar = sign_in(&state, jar, user.id).await?;
    Ok((StatusCode::CREATED, jar, Json(json!({"user": PublicUser::from(&user) }))))

}

/// Who am I
///
/// The signed-in user. Needs the session cookie.
#[utoipa::path(
    get, path = "/api/auth/me", tag = "auth",
    security(("session" = [])),
    responses(
        (status = 200, description = "The signed-in user", body = crate::auth::user::UserResponse),
        (status = 401, description = "Not signed in, or the session expired", body = crate::error::ErrorBody),
    )
)]
pub(crate) async fn me(CurrentUser(user): CurrentUser) -> Json<Value> {
    Json(json!({"user": PublicUser::from(&user)}))

}

/// Sign out
///
/// Ends this device's session and clears the cookie. Harmless without a session.
#[utoipa::path(
    post, path = "/api/auth/logout", tag = "auth",
    responses((status = 204, description = "Signed out, cookie cleared"))
)]
pub(crate) async fn logout(State(state) : State<AppState>, jar: CookieJar) -> Result<(StatusCode, CookieJar), AppError> {
    if let Some(cookie) = jar.get(SESSION_COOKIE) {
        delete_session(&state.db, cookie.value()).await?;
    }
    Ok((StatusCode::NO_CONTENT, jar.remove(Cookie::build(SESSION_COOKIE).path("/"))))
}

static DUMMY_HASH: LazyLock<String> = LazyLock::new(||hash_password("timing-equaliser").expect("dummyhash"));

/// Sign in
///
/// Starts a new session (one per device) and sets the `gains_session` cookie.
/// A wrong password and an unknown username get the same answer, on purpose.
#[utoipa::path(
    post, path = "/api/auth/login", tag = "auth",
    request_body = LoginBody,
    responses(
        (status = 200, description = "Signed in and session cookie set", body = crate::auth::user::UserResponse),
        (status = 400, description = "Missing fields", body = crate::error::InvalidBody),
        (status = 401, description = "Wrong username or password (`invalid_credentials`)", body = crate::error::ErrorBody),
    )
)]
pub(crate) async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    JsonBody(body): JsonBody<LoginBody>,
) -> Result<(CookieJar, Json<Value>), AppError> 
    {
    #[derive(sqlx::FromRow)]
    struct Row {
        #[sqlx(flatten)]
        user: SessionUser,
        password_hash: Option<String>,
    }

    let row: Option<Row> = sqlx::query_as(
        "select id, username, display_name, email, timezone, password_hash from users where username= $1",
    )
    .bind(body.username.trim().to_lowercase())
    .fetch_optional(&state.db)
    .await?;

    let stored = row.as_ref().and_then(|r|
    r.password_hash.clone());

    let password = body.password;
    let ok = tokio::task::spawn_blocking(move || match 
    stored{
        Some(hash) => verify_password(&hash, &password),
        None => {
            let _ = verify_password(&DUMMY_HASH, &password);
            false
        }
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;
    
    let Some(row) = row.filter(|_| ok) else {
        return Err(AppError::http(
            StatusCode::UNAUTHORIZED,
            "invalid_credentials",
            "Wrong username or password",
        ));
    };

    let jar = sign_in(&state, jar, row.user.id).await?;
    Ok((jar, Json(json!({"user": 
    PublicUser::from(&row.user)}))))
    
}
