//! STEP 3 — POST /api/auth/register  (src/auth/routes.rs)
//! Body: { username, password, email?, displayName?, timezone? }
//! 201 { "user": { id, username, displayName, email } } + a session cookie (signed in right away).
//! Run: cargo test --test step3_register
mod common;

use axum::http::StatusCode;
use common::*;
use gains_api::auth::sessions::hash_token;
use serde_json::{Value, json};
use sqlx::PgPool;

fn ok() -> Value {
    json!({ "username": "Ali_01", "password": "correct horse battery" })
}
fn with(extra: Value) -> Value {
    let mut body = ok();
    body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    body
}
async fn register(app: &axum::Router, body: Value) -> Res {
    post(app, "/api/auth/register", body).await
}

#[sqlx::test(migrations = "./migrations")]
async fn creates_the_account_and_signs_in(pool: PgPool) {
    let app = test_app(pool);
    let res = register(&app, ok()).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let user = &res.json()["user"];
    assert!(user["id"].is_string());
    assert_eq!(user["username"], "ali_01"); // stored lowercase
    assert_eq!(user["displayName"], "Ali_01"); // display name keeps what they typed
    assert_eq!(user["email"], Value::Null);
    assert!(res.session_token().is_some());
}

#[sqlx::test(migrations = "./migrations")]
async fn never_sends_the_password_or_its_hash_back(pool: PgPool) {
    let res = register(&test_app(pool), ok()).await;
    assert!(!res.body.contains("correct horse battery"));
    assert!(!res.body.contains("argon2"));
    assert!(!res.body.to_lowercase().contains("password"));
}

#[sqlx::test(migrations = "./migrations")]
async fn stores_an_argon2id_hash_never_the_password(pool: PgPool) {
    register(&test_app(pool.clone()), ok()).await;
    let (username, hash): (String, String) = sqlx::query_as("select username, password_hash from users").fetch_one(&pool).await.unwrap();
    assert_eq!(username, "ali_01");
    assert!(hash.starts_with("$argon2id$"));
}

#[sqlx::test(migrations = "./migrations")]
async fn sets_a_safe_session_cookie_and_stores_only_the_token_hash(pool: PgPool) {
    let res = register(&test_app(pool.clone()), ok()).await;
    let line = res.session_set_cookie().expect("no session cookie");
    let lower = line.to_lowercase();
    assert!(lower.contains("httponly"), "{line}"); // JavaScript can't read it
    assert!(lower.contains("samesite=lax"), "{line}"); // not sent on cross-site form posts
    assert!(lower.contains("path=/"), "{line}");
    assert!(lower.contains("max-age=2592000"), "{line}"); // 30 days
    assert!(!lower.contains("secure"), "{line}"); // cookie_secure is off in tests

    let id: String = sqlx::query_scalar("select id from sessions").fetch_one(&pool).await.unwrap();
    assert_eq!(id, hash_token(&res.session_token().unwrap()));
}

#[sqlx::test(migrations = "./migrations")]
async fn keeps_the_display_name_and_an_optional_email_in_lowercase(pool: PgPool) {
    let res = register(&test_app(pool), with(json!({ "displayName": "Ali the Lifter", "email": "Ali@Example.COM" }))).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.json()["user"]["displayName"], "Ali the Lifter");
    assert_eq!(res.json()["user"]["email"], "ali@example.com");
}

#[sqlx::test(migrations = "./migrations")]
async fn accepts_a_real_timezone_and_rejects_a_made_up_one(pool: PgPool) {
    let app = test_app(pool.clone());
    assert_eq!(register(&app, with(json!({ "timezone": "Europe/London" }))).await.status, StatusCode::CREATED);
    let tz: String = sqlx::query_scalar("select timezone from users").fetch_one(&pool).await.unwrap();
    assert_eq!(tz, "Europe/London");
    let bad = register(&app, with(json!({ "username": "other", "timezone": "Mars/Olympus" }))).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "./migrations")]
async fn rejects_bad_usernames(pool: PgPool) {
    let app = test_app(pool);
    for username in ["ab", "a_very_long_username_x", "ali 01", "ali!", "ali-01"] {
        let res = register(&app, with(json!({ "username": username }))).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{username:?} should be rejected");
        assert_eq!(res.json()["error"], "invalid_input");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn rejects_passwords_shorter_than_8_or_longer_than_128(pool: PgPool) {
    let app = test_app(pool);
    assert_eq!(register(&app, with(json!({ "password": "short" }))).await.status, StatusCode::BAD_REQUEST);
    assert_eq!(register(&app, with(json!({ "password": "x".repeat(129) }))).await.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "./migrations")]
async fn rejects_an_invalid_email(pool: PgPool) {
    let app = test_app(pool);
    for email in ["not-an-email", "a@b", "two@@example.com", "spa ce@example.com"] {
        assert_eq!(register(&app, with(json!({ "email": email }))).await.status, StatusCode::BAD_REQUEST, "{email:?}");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn rejects_a_body_with_a_missing_field(pool: PgPool) {
    let res = register(&test_app(pool), json!({ "username": "ali_01" })).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(res.json()["error"], "invalid_input");
}

#[sqlx::test(migrations = "./migrations")]
async fn refuses_a_taken_username_ignoring_case(pool: PgPool) {
    let app = test_app(pool);
    register(&app, ok()).await;
    let res = register(&app, with(json!({ "username": "ALI_01" }))).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["error"], "username_taken");
}

#[sqlx::test(migrations = "./migrations")]
async fn refuses_a_taken_email_ignoring_case(pool: PgPool) {
    let app = test_app(pool);
    register(&app, with(json!({ "email": "ali@example.com" }))).await;
    let res = register(&app, with(json!({ "username": "someone", "email": "ALI@example.com" }))).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["error"], "email_taken");
}

#[sqlx::test(migrations = "./migrations")]
async fn two_people_grabbing_the_same_username_at_once(pool: PgPool) {
    // "Check first, then insert" lets both through. Let the database's unique constraint decide.
    let app = test_app(pool);
    let (a, b) = tokio::join!(register(&app, ok()), register(&app, ok()));
    let mut statuses = [a.status.as_u16(), b.status.as_u16()];
    statuses.sort();
    assert_eq!(statuses, [201, 409]);
}
