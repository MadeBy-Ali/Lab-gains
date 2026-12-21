//! STEP 8 — account settings  (src/account.rs)
//!   GET   /api/account     { "account": { username, displayName, email, timezone, showOnLeaderboard } }
//!   PATCH /api/account     body: any of { displayName?, email?, timezone?, showOnLeaderboard? }
//! PATCH changes only the fields you send; the rest stay as they are.
//!   email: ""  removes the email (it's optional); any other value must look like an email.
//! The leaderboard (step 10) shows your displayName, and only if showOnLeaderboard is true.
//! Run: cargo test --test step8_account
mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn get_account(app: &axum::Router, token: Option<&str>) -> Res {
    send(app, Method::GET, "/api/account", None, token).await
}
async fn patch(app: &axum::Router, token: Option<&str>, body: Value) -> Res {
    send(app, Method::PATCH, "/api/account", Some(body), token).await
}
fn first_issue_path(res: &Res) -> Value {
    res.json()["issues"][0]["path"].clone()
}

#[sqlx::test(migrations = "./migrations")]
async fn both_need_you_to_be_signed_in(pool: PgPool) {
    let app = test_app(pool);
    assert_eq!(get_account(&app, None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(patch(&app, None, json!({ "showOnLeaderboard": true })).await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn get_shows_your_settings_with_the_defaults(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let res = get_account(&app, Some(&token)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(
        res.json(),
        json!({ "account": {
            "username": "ali_01", "displayName": "ali_01", "email": null,
            "timezone": "Asia/Jakarta", "showOnLeaderboard": false
        }})
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn patch_changes_only_what_you_send(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;

    let res = patch(&app, Some(&token), json!({ "showOnLeaderboard": true })).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.json()["account"]["showOnLeaderboard"], true);
    assert_eq!(res.json()["account"]["displayName"], "ali_01");

    let res = patch(&app, Some(&token), json!({ "displayName": "Ali the Lifter", "timezone": "Europe/London" })).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let account = &res.json()["account"];
    assert_eq!(account["displayName"], "Ali the Lifter");
    assert_eq!(account["timezone"], "Europe/London");
    assert_eq!(account["showOnLeaderboard"], true, "a field you didn't send must keep its value");

    // and it's really saved
    assert_eq!(get_account(&app, Some(&token)).await.json(), res.json());
}

#[sqlx::test(migrations = "./migrations")]
async fn display_name_is_trimmed_and_must_be_1_to_40_characters(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;

    let res = patch(&app, Some(&token), json!({ "displayName": "  Ali  " })).await;
    assert_eq!(res.json()["account"]["displayName"], "Ali");

    let res = patch(&app, Some(&token), json!({ "displayName": "   " })).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(first_issue_path(&res), "displayName");

    let res = patch(&app, Some(&token), json!({ "displayName": "é".repeat(41) })).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "41 characters is too long (count characters, not bytes)");
    let res = patch(&app, Some(&token), json!({ "displayName": "é".repeat(40) })).await;
    assert_eq!(res.status, StatusCode::OK, "40 characters is fine: {}", res.body);
}

#[sqlx::test(migrations = "./migrations")]
async fn the_new_display_name_shows_up_in_me(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    patch(&app, Some(&token), json!({ "displayName": "Ali" })).await;
    let me = send(&app, Method::GET, "/api/auth/me", None, Some(&token)).await;
    assert_eq!(me.json()["user"]["displayName"], "Ali");
}

#[sqlx::test(migrations = "./migrations")]
async fn timezone_must_be_a_real_one(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let res = patch(&app, Some(&token), json!({ "timezone": "Mars/Olympus" })).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(first_issue_path(&res), "timezone");
    assert_eq!(get_account(&app, Some(&token)).await.json()["account"]["timezone"], "Asia/Jakarta");
}

#[sqlx::test(migrations = "./migrations")]
async fn email_can_be_added_changed_and_removed(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;

    let res = patch(&app, Some(&token), json!({ "email": "  Ali@Example.COM " })).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.json()["account"]["email"], "ali@example.com", "trimmed and lowercased, like register");

    // sending other fields leaves the email alone
    let res = patch(&app, Some(&token), json!({ "showOnLeaderboard": true })).await;
    assert_eq!(res.json()["account"]["email"], "ali@example.com");

    // "" removes it
    let res = patch(&app, Some(&token), json!({ "email": "" })).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.json()["account"]["email"], Value::Null);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_bad_email_is_rejected(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let res = patch(&app, Some(&token), json!({ "email": "not-an-email" })).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(first_issue_path(&res), "email");
}

#[sqlx::test(migrations = "./migrations")]
async fn an_email_someone_else_uses_is_a_409(pool: PgPool) {
    let app = test_app(pool);
    let (first, _) = register_as(&app, "first", "Asia/Jakarta").await;
    patch(&app, Some(&first), json!({ "email": "taken@example.com" })).await;

    let (second, _) = register_as(&app, "second", "Asia/Jakarta").await;
    let res = patch(&app, Some(&second), json!({ "email": "Taken@Example.com" })).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.body);
    assert_eq!(res.json()["error"], "email_taken");

    // setting your own current email again is fine
    let res = patch(&app, Some(&first), json!({ "email": "taken@example.com" })).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}

#[sqlx::test(migrations = "./migrations")]
async fn an_empty_or_wrongly_typed_body_is_a_400(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;

    let res = patch(&app, Some(&token), json!({})).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "nothing to change");
    assert_eq!(first_issue_path(&res), "body");

    let res = patch(&app, Some(&token), json!({ "showOnLeaderboard": "yes" })).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "must be true or false, not a string");
}

#[sqlx::test(migrations = "./migrations")]
async fn you_only_change_your_own_account(pool: PgPool) {
    let app = test_app(pool);
    let (a, _) = register_as(&app, "aaa", "Asia/Jakarta").await;
    let (b, _) = register_as(&app, "bbb", "Asia/Jakarta").await;
    patch(&app, Some(&a), json!({ "displayName": "A", "showOnLeaderboard": true })).await;
    let other = get_account(&app, Some(&b)).await.json();
    assert_eq!(other["account"]["displayName"], "bbb");
    assert_eq!(other["account"]["showOnLeaderboard"], false);
}

#[sqlx::test(migrations = "./migrations")]
async fn is_documented_in_swagger(pool: PgPool) {
    let doc = openapi(&test_app(pool)).await;
    for (path, method) in [("/api/account", "get"), ("/api/account", "patch")] {
        let op = &doc["paths"][path][method];
        assert!(op.is_object(), "{method} {path} is missing from the docs");
        assert_eq!(op["security"][0]["session"], json!([]), "{method} {path} should show it needs the session cookie");
    }
}
