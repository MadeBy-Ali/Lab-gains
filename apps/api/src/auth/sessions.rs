use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use super::user::SessionUser;
use crate::error::AppError;

pub const SESSION_COOKIE: &str = "gains_session";

#[derive(Debug)]
pub struct NewSession {
    pub token: String,
    pub expires_at: DateTime<Utc>,
}

pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub async fn create_session(db: &PgPool, user_id: Uuid, days: i64) -> Result<NewSession, AppError> {
    let bytes: [u8; 32] = rand::random();
    let token = URL_SAFE_NO_PAD.encode(bytes);
    let expires_at = Utc::now() + Duration::days(days);

    sqlx::query("insert into sessions (id, user_id, expires_at) values ($1, $2, $3)")
        .bind(hash_token(&token))
        .bind(user_id)
        .bind(expires_at)
        .execute(db)
        .await?;

    Ok(NewSession { token, expires_at })
}

pub async fn find_user_by_session(db: &PgPool, token: &str) -> Result<Option<SessionUser>, AppError> {
    let user = sqlx::query_as::<_, SessionUser>(
        "select u.id, u.username, u.display_name, u.email, u.timezone
           from sessions s join users u on u.id = s.user_id
          where s.id = $1 and s.expires_at > now()",
    )
    .bind(hash_token(token))
    .fetch_optional(db)
    .await?;

    Ok(user)
}

pub async fn delete_session(db: &PgPool, token: &str) -> Result<(), AppError> {
    sqlx::query("delete from sessions where id = $1")
        .bind(hash_token(token))
        .execute(db)
        .await?;

    Ok(())
}