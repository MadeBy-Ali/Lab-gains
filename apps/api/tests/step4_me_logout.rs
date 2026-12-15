//! STEP 4 — GET /api/auth/me and POST /api/auth/logout  (src/auth/extractor.rs + routes.rs)
//! Run: cargo test --test step4_me_logout
mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::json;
use sqlx::PgPool;

async fn me(app: &axum::Router, token: Option<&str>) -> Res {
    send(app, Method::GET, "/api/auth/me", None, token).await
}
async fn logout(app: &axum::Router, token: Option<&str>) -> Res {
    send(app, Method::POST, "/api/auth/logout", None, token).await
}

#[sqlx::test(migrations = "./migrations")]
async fn answers_401_when_nobody_is_signed_in(pool: PgPool) {
    let res = me(&test_app(pool), None).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.json()["error"], "unauthorized");
}

#[sqlx::test(migrations = "./migrations")]
async fn answers_401_for_a_made_up_session(pool: PgPool) {
    assert_eq!(me(&test_app(pool), Some("made-up")).await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn returns_the_signed_in_user(pool: PgPool) {
    let app = test_app(pool);
    let (token, id) = register_user(&app).await;
    let res = me(&app, Some(&token)).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json(), json!({ "user": { "id": id, "username": "ali_01", "displayName": "ali_01", "email": null } }));
}

#[sqlx::test(migrations = "./migrations")]
async fn answers_401_once_the_session_has_expired(pool: PgPool) {
    let app = test_app(pool.clone());
    let (token, _) = register_user(&app).await;
    sqlx::query("update sessions set expires_at = now() - interval '1 second'").execute(&pool).await.unwrap();
    assert_eq!(me(&app, Some(&token)).await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn logout_ends_the_session_and_clears_the_cookie(pool: PgPool) {
    let app = test_app(pool.clone());
    let (token, _) = register_user(&app).await;
    let res = logout(&app, Some(&token)).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);

    let line = res.session_set_cookie().expect("logout should clear the cookie").to_lowercase();
    assert!(line.contains("max-age=0") || line.contains("1970"), "{line}");

    let left: i64 = sqlx::query_scalar("select count(*) from sessions").fetch_one(&pool).await.unwrap();
    assert_eq!(left, 0);
    assert_eq!(me(&app, Some(&token)).await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn logout_without_a_session_is_harmless(pool: PgPool) {
    assert_eq!(logout(&test_app(pool), None).await.status, StatusCode::NO_CONTENT);
}
