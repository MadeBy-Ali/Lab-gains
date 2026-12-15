//! STEP 5 — POST /api/auth/login  (src/auth/routes.rs)
//! Body: { username, password }   200 { "user": {...} } + a fresh session cookie.
//! Run: cargo test --test step5_login
mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

async fn login(app: &axum::Router, username: &str, password: &str) -> Res {
    post(app, "/api/auth/login", json!({ "username": username, "password": password })).await
}

#[sqlx::test(migrations = "./migrations")]
async fn signs_in_with_the_right_password_username_in_any_case(pool: PgPool) {
    let app = test_app(pool);
    register_user(&app).await;
    let res = login(&app, "ALI_01", "correct horse battery").await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.json()["user"]["username"], "ali_01");
    assert!(res.session_token().is_some());
}

#[sqlx::test(migrations = "./migrations")]
async fn every_login_starts_a_new_session(pool: PgPool) {
    let app = test_app(pool.clone());
    register_user(&app).await;
    login(&app, "ali_01", "correct horse battery").await;
    let n: i64 = sqlx::query_scalar("select count(*) from sessions").fetch_one(&pool).await.unwrap();
    assert_eq!(n, 2); // one from register, one from login: one per device
}

#[sqlx::test(migrations = "./migrations")]
async fn same_answer_for_a_wrong_password_and_an_unknown_user(pool: PgPool) {
    // Different answers would let anyone test which usernames exist.
    let app = test_app(pool);
    register_user(&app).await;
    let wrong = login(&app, "ali_01", "wrong password!!").await;
    let nobody = login(&app, "nobody", "wrong password!!").await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    assert_eq!(nobody.status, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong.json(), nobody.json());
    assert_eq!(wrong.json()["error"], "invalid_credentials");
}

#[sqlx::test(migrations = "./migrations")]
async fn refuses_a_password_login_for_a_google_only_account(pool: PgPool) {
    sqlx::query("insert into users (username, display_name, google_sub) values ('googler', 'G', 'google-123')")
        .execute(&pool)
        .await
        .unwrap();
    let res = login(&test_app(pool), "googler", "anything at all").await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.json()["error"], "invalid_credentials");
}

#[sqlx::test(migrations = "./migrations")]
async fn rejects_a_request_with_missing_fields(pool: PgPool) {
    let res = post(&test_app(pool), "/api/auth/login", json!({ "username": "ali_01" })).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
}
