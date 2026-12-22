//! STEP 11 — sensitive account actions  (src/account.rs)
//!   POST   /api/account/password   { currentPassword, newPassword }  -> 204
//!          changes your password and signs out your OTHER devices (this one stays signed in)
//!   GET    /api/account/export     everything stored about you, as a downloadable JSON file
//!   DELETE /api/account            { password }  -> 204, deletes the account and all its data
//! A wrong password answers 400 with the issue on that field, NOT 401: you're still signed in,
//! you just typed it wrong. (401 would make the web app think your session ended.)
//! Run: cargo test --test step11_account_safety
mod common;

use axum::http::{Method, StatusCode, header};
use chrono::{Duration, NaiveDate, Utc};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const PASSWORD: &str = "correct horse battery"; // what register_user / register_as use

fn jakarta_today() -> NaiveDate {
    Utc::now().with_timezone(&chrono_tz::Asia::Jakarta).date_naive()
}
async fn change_password(app: &axum::Router, token: Option<&str>, current: &str, new: &str) -> Res {
    send(app, Method::POST, "/api/account/password", Some(json!({ "currentPassword": current, "newPassword": new })), token).await
}
async fn export(app: &axum::Router, token: Option<&str>) -> Res {
    send(app, Method::GET, "/api/account/export", None, token).await
}
async fn delete_account(app: &axum::Router, token: Option<&str>, password: &str) -> Res {
    send(app, Method::DELETE, "/api/account", Some(json!({ "password": password })), token).await
}
async fn login(app: &axum::Router, username: &str, password: &str) -> Res {
    post(app, "/api/auth/login", json!({ "username": username, "password": password })).await
}
async fn me(app: &axum::Router, token: &str) -> StatusCode {
    send(app, Method::GET, "/api/auth/me", None, Some(token)).await.status
}
fn first_issue_path(res: &Res) -> Value {
    res.json()["issues"][0]["path"].clone()
}
async fn count(pool: &PgPool, table_sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(table_sql).bind(id).fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn all_need_you_to_be_signed_in(pool: PgPool) {
    let app = test_app(pool);
    assert_eq!(change_password(&app, None, PASSWORD, "new password 123").await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(export(&app, None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(delete_account(&app, None, PASSWORD).await.status, StatusCode::UNAUTHORIZED);
}

// ---------- change password ----------

#[sqlx::test(migrations = "./migrations")]
async fn changing_the_password_works(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let res = change_password(&app, Some(&token), PASSWORD, "a brand new password").await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    assert_eq!(login(&app, "ali_01", "a brand new password").await.status, StatusCode::OK);
    assert_eq!(login(&app, "ali_01", PASSWORD).await.status, StatusCode::UNAUTHORIZED, "the old one stops working");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_wrong_current_password_is_a_400_and_changes_nothing(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let res = change_password(&app, Some(&token), "not my password", "a brand new password").await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.body);
    assert_eq!(first_issue_path(&res), "currentPassword");
    assert_eq!(me(&app, &token).await, StatusCode::OK, "still signed in");
    assert_eq!(login(&app, "ali_01", PASSWORD).await.status, StatusCode::OK, "password unchanged");
}

#[sqlx::test(migrations = "./migrations")]
async fn the_new_password_must_be_8_to_128_characters(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let res = change_password(&app, Some(&token), PASSWORD, "short").await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(first_issue_path(&res), "newPassword");
    let res = change_password(&app, Some(&token), PASSWORD, &"x".repeat(129)).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "./migrations")]
async fn other_devices_are_signed_out_but_this_one_stays(pool: PgPool) {
    let app = test_app(pool);
    let (this_device, _) = register_user(&app).await;
    let other_device = login(&app, "ali_01", PASSWORD).await.session_token().unwrap();
    assert_eq!(me(&app, &other_device).await, StatusCode::OK);

    change_password(&app, Some(&this_device), PASSWORD, "a brand new password").await;
    assert_eq!(me(&app, &this_device).await, StatusCode::OK, "the device that changed it stays signed in");
    assert_eq!(me(&app, &other_device).await, StatusCode::UNAUTHORIZED, "every other session ends");
}

#[sqlx::test(migrations = "./migrations")]
async fn changing_your_password_never_touches_anyone_else(pool: PgPool) {
    let app = test_app(pool);
    let (a, _) = register_as(&app, "aaa", "Asia/Jakarta").await;
    let (b, _) = register_as(&app, "bbb", "Asia/Jakarta").await;
    change_password(&app, Some(&a), PASSWORD, "a brand new password").await;
    assert_eq!(me(&app, &b).await, StatusCode::OK, "bbb's session is untouched");
    assert_eq!(login(&app, "bbb", PASSWORD).await.status, StatusCode::OK);
}

// ---------- export ----------

#[sqlx::test(migrations = "./migrations")]
async fn export_has_everything_and_downloads_as_a_file(pool: PgPool) {
    let app = test_app(pool.clone());
    let (token, id) = register_user(&app).await;
    let profile = json!({ "sex": "male", "age": 26, "weightKg": 62.0, "heightCm": 170, "activity": 2,
        "experience": "beginner", "pace": 0.5, "goalKg": 5.0, "meals": 4, "units": "metric" });
    send(&app, Method::PUT, "/api/profile", Some(profile), Some(&token)).await;
    // an old day (straight into the db) and today (through the API)
    sqlx::query("insert into checkins (user_id, day, calories) values ($1, $2, 2400)")
        .bind(Uuid::parse_str(&id).unwrap())
        .bind(jakarta_today() - Duration::days(400))
        .execute(&pool)
        .await
        .unwrap();
    let today = jakarta_today().to_string();
    send(&app, Method::PUT, &format!("/api/checkins/{today}"), Some(json!({ "weightKg": 62.4, "note": "hi" })), Some(&token)).await;

    let res = export(&app, Some(&token)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let disposition = res.headers.get(header::CONTENT_DISPOSITION).expect("needs Content-Disposition").to_str().unwrap();
    assert!(disposition.starts_with("attachment") && disposition.contains("gains-export"), "got: {disposition}");

    let body = res.json();
    assert!(body["exportedAt"].is_string());
    assert_eq!(body["account"]["username"], "ali_01");
    assert_eq!(body["account"]["timezone"], "Asia/Jakarta");
    assert_eq!(body["profile"]["heightCm"], 170);
    let days = body["checkins"].as_array().unwrap();
    assert_eq!(days.len(), 2, "ALL days, not just the last 30");
    assert_eq!(days[0]["calories"], 2400, "oldest first");
    assert_eq!(days[1]["note"], "hi");
    assert!(!res.body.contains("argon2"), "never export the password hash");
}

#[sqlx::test(migrations = "./migrations")]
async fn export_with_nothing_saved_yet(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let body = export(&app, Some(&token)).await.json();
    assert_eq!(body["profile"], Value::Null);
    assert_eq!(body["checkins"], json!([]));
}

#[sqlx::test(migrations = "./migrations")]
async fn export_only_has_your_own_data(pool: PgPool) {
    let app = test_app(pool);
    let (a, _) = register_as(&app, "aaa", "Asia/Jakarta").await;
    let (b, _) = register_as(&app, "bbb", "Asia/Jakarta").await;
    let today = jakarta_today().to_string();
    send(&app, Method::PUT, &format!("/api/checkins/{today}"), Some(json!({ "calories": 3000 })), Some(&b)).await;
    let body = export(&app, Some(&a)).await.json();
    assert_eq!(body["account"]["username"], "aaa");
    assert_eq!(body["checkins"], json!([]));
}

// ---------- delete ----------

#[sqlx::test(migrations = "./migrations")]
async fn deleting_needs_the_right_password(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let res = delete_account(&app, Some(&token), "not my password").await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.body);
    assert_eq!(first_issue_path(&res), "password");
    assert_eq!(me(&app, &token).await, StatusCode::OK, "nothing was deleted");
}

#[sqlx::test(migrations = "./migrations")]
async fn deleting_removes_the_account_and_everything_in_it(pool: PgPool) {
    let app = test_app(pool.clone());
    let (token, id) = register_user(&app).await;
    let id = Uuid::parse_str(&id).unwrap();
    let today = jakarta_today().to_string();
    send(&app, Method::PUT, &format!("/api/checkins/{today}"), Some(json!({ "calories": 3000 })), Some(&token)).await;
    let other_device = login(&app, "ali_01", PASSWORD).await.session_token().unwrap();

    let res = delete_account(&app, Some(&token), PASSWORD).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    let cleared = res.session_set_cookie().expect("should clear the session cookie");
    assert!(res.session_token().is_none(), "cookie should be emptied, got: {cleared}");

    assert_eq!(me(&app, &token).await, StatusCode::UNAUTHORIZED);
    assert_eq!(me(&app, &other_device).await, StatusCode::UNAUTHORIZED, "every device is signed out");
    assert_eq!(login(&app, "ali_01", PASSWORD).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(count(&pool, "select count(*) from users where id = $1", id).await, 0);
    assert_eq!(count(&pool, "select count(*) from checkins where user_id = $1", id).await, 0);
    assert_eq!(count(&pool, "select count(*) from sessions where user_id = $1", id).await, 0);

    // the username is free again
    let again = post(&app, "/api/auth/register", json!({ "username": "ali_01", "password": PASSWORD })).await;
    assert_eq!(again.status, StatusCode::CREATED);
}

#[sqlx::test(migrations = "./migrations")]
async fn deleting_your_account_leaves_everyone_else_alone(pool: PgPool) {
    let app = test_app(pool);
    let (a, _) = register_as(&app, "aaa", "Asia/Jakarta").await;
    let (b, _) = register_as(&app, "bbb", "Asia/Jakarta").await;
    delete_account(&app, Some(&a), PASSWORD).await;
    assert_eq!(me(&app, &b).await, StatusCode::OK);
}

#[sqlx::test(migrations = "./migrations")]
async fn is_documented_in_swagger(pool: PgPool) {
    let doc = openapi(&test_app(pool)).await;
    for (path, method) in [("/api/account/password", "post"), ("/api/account/export", "get"), ("/api/account", "delete")] {
        let op = &doc["paths"][path][method];
        assert!(op.is_object(), "{method} {path} is missing from the docs");
        assert_eq!(op["security"][0]["session"], json!([]), "{method} {path} should show it needs the session cookie");
    }
}
