//! STEP 2 — src/auth/sessions.rs
//! A session = a random token in the cookie + a row in `sessions` keyed by sha256(token).
//! Storing only the hash means a leaked database can't be used to sign in as anyone.
//! Run: cargo test --test step2_sessions

use chrono::Utc;
use gains_api::auth::{
    sessions::{create_session, delete_session, find_user_by_session, hash_token},
    user::SessionUser,
};
use sqlx::PgPool;
use uuid::Uuid;

async fn make_user(pool: &PgPool) -> Uuid {
    sqlx::query_scalar("insert into users (username, display_name, email) values ('ali_01', 'Ali', 'ali@example.com') returning id")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[test]
fn hash_token_is_the_sha256_hex_of_the_token() {
    // printf 'abc123' | shasum -a 256
    assert_eq!(hash_token("abc123"), "6ca13d52ca70c883e0f0bb101e425a89e8624de51db2d2392593af6a84118090");
}

#[sqlx::test(migrations = "./migrations")]
async fn create_session_returns_a_long_random_token_and_stores_only_its_hash(pool: PgPool) {
    let user_id = make_user(&pool).await;
    let s = create_session(&pool, user_id, 30).await.unwrap();
    assert!(s.token.len() >= 43, "token too short: {}", s.token); // 32 random bytes in base64url

    let rows: Vec<(String, Uuid)> = sqlx::query_as("select id, user_id from sessions").fetch_all(&pool).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0, hash_token(&s.token));
    assert_ne!(rows[0].0, s.token);
    assert_eq!(rows[0].1, user_id);

    let days = (s.expires_at - Utc::now()).num_minutes() as f64 / 1440.0;
    assert!(days > 29.9 && days < 30.1, "expires in {days} days");
}

#[sqlx::test(migrations = "./migrations")]
async fn gives_a_different_token_every_time(pool: PgPool) {
    let user_id = make_user(&pool).await;
    let a = create_session(&pool, user_id, 30).await.unwrap();
    let b = create_session(&pool, user_id, 30).await.unwrap();
    assert_ne!(a.token, b.token);
}

#[sqlx::test(migrations = "./migrations")]
async fn find_user_by_session_returns_the_user_for_a_live_token(pool: PgPool) {
    let user_id = make_user(&pool).await;
    let s = create_session(&pool, user_id, 30).await.unwrap();
    let user = find_user_by_session(&pool, &s.token).await.unwrap();
    assert_eq!(
        user,
        Some(SessionUser {
            id: user_id,
            username: "ali_01".into(),
            display_name: "Ali".into(),
            email: Some("ali@example.com".into()),
            timezone: "Asia/Jakarta".into(),
        })
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn find_user_by_session_is_none_for_unknown_or_expired_tokens(pool: PgPool) {
    let user_id = make_user(&pool).await;
    assert_eq!(find_user_by_session(&pool, "no-such-token").await.unwrap(), None);

    let s = create_session(&pool, user_id, 30).await.unwrap();
    sqlx::query("update sessions set expires_at = now() - interval '1 minute'").execute(&pool).await.unwrap();
    assert_eq!(find_user_by_session(&pool, &s.token).await.unwrap(), None);
}

#[sqlx::test(migrations = "./migrations")]
async fn delete_session_ends_that_session_only(pool: PgPool) {
    let user_id = make_user(&pool).await;
    let a = create_session(&pool, user_id, 30).await.unwrap();
    let b = create_session(&pool, user_id, 30).await.unwrap();
    delete_session(&pool, &a.token).await.unwrap();
    assert_eq!(find_user_by_session(&pool, &a.token).await.unwrap(), None);
    assert!(find_user_by_session(&pool, &b.token).await.unwrap().is_some());
}
