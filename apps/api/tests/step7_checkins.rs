//! STEP 7 — the daily log  (src/checkins.rs)
//!   PUT    /api/checkins/{day}          log a day: { weightKg?, calories?, proteinG?, note? }
//!   GET    /api/checkins?from=&to=      your days, oldest first (default: the last 30 days)
//!   DELETE /api/checkins/{day}          remove a day
//! Only TODAY or YESTERDAY can be logged, counted in the user's own timezone. That stops anyone
//! back-filling a fake streak once the leaderboard exists.
//! Run: cargo test --test step7_checkins
mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate, Utc};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn today_in(tz: &str) -> NaiveDate {
    Utc::now().with_timezone(&tz.parse::<chrono_tz::Tz>().unwrap()).date_naive()
}
fn jakarta_today() -> NaiveDate {
    today_in("Asia/Jakarta")
}
async fn put_day(app: &axum::Router, token: Option<&str>, day: &str, body: Value) -> Res {
    send(app, Method::PUT, &format!("/api/checkins/{day}"), Some(body), token).await
}
async fn list(app: &axum::Router, token: Option<&str>, query: &str) -> Res {
    send(app, Method::GET, &format!("/api/checkins{query}"), None, token).await
}
async fn delete_day(app: &axum::Router, token: Option<&str>, day: &str) -> Res {
    send(app, Method::DELETE, &format!("/api/checkins/{day}"), None, token).await
}
/// Old days can't be logged through the API (that's the rule), so tests put them in directly.
async fn insert_raw(pool: &PgPool, user_id: &str, day: NaiveDate, calories: i32) {
    sqlx::query("insert into checkins (user_id, day, calories) values ($1, $2, $3)")
        .bind(Uuid::parse_str(user_id).unwrap())
        .bind(day)
        .bind(calories)
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn all_need_you_to_be_signed_in(pool: PgPool) {
    let app = test_app(pool);
    let day = jakarta_today().to_string();
    assert_eq!(list(&app, None, "").await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(put_day(&app, None, &day, json!({ "calories": 2500 })).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(delete_day(&app, None, &day).await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn logs_today(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await; // Asia/Jakarta
    let day = jakarta_today().to_string();
    let res = put_day(&app, Some(&token), &day, json!({ "weightKg": 62.5, "calories": 2700, "proteinG": 130, "note": "leg day" })).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(
        res.json(),
        json!({ "checkin": { "day": day, "weightKg": 62.5, "calories": 2700, "proteinG": 130, "note": "leg day" } })
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn logs_yesterday_too(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let day = (jakarta_today() - Duration::days(1)).to_string();
    assert_eq!(put_day(&app, Some(&token), &day, json!({ "calories": 2600 })).await.status, StatusCode::OK);
}

#[sqlx::test(migrations = "./migrations")]
async fn refuses_older_days_and_future_days(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    for offset in [-2, -30, 1, 7] {
        let day = (jakarta_today() + Duration::days(offset)).to_string();
        let res = put_day(&app, Some(&token), &day, json!({ "calories": 2600 })).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{day} (today {offset:+}) should be refused");
        assert_eq!(res.json()["issues"][0]["path"], "day");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn today_follows_the_users_own_timezone(pool: PgPool) {
    // Kiritimati is UTC+14 and Pago Pago is UTC-11: 25 hours apart, so their "today" never matches.
    let app = test_app(pool);
    let (early, _) = register_as(&app, "early_bird", "Pacific/Kiritimati").await;
    let (late, _) = register_as(&app, "night_owl", "Pacific/Pago_Pago").await;
    let kiritimati_today = today_in("Pacific/Kiritimati").to_string();

    assert_eq!(put_day(&app, Some(&early), &kiritimati_today, json!({ "calories": 2500 })).await.status, StatusCode::OK);
    // for the Pago Pago user that date is still in the future
    assert_eq!(put_day(&app, Some(&late), &kiritimati_today, json!({ "calories": 2500 })).await.status, StatusCode::BAD_REQUEST);
    let pago_today = today_in("Pacific/Pago_Pago").to_string();
    assert_eq!(put_day(&app, Some(&late), &pago_today, json!({ "calories": 2500 })).await.status, StatusCode::OK);
}

#[sqlx::test(migrations = "./migrations")]
async fn rejects_a_day_that_is_not_a_date(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    for bad in ["2026-13-40", "yesterday", "20261215", "2026-02-30"] {
        let res = put_day(&app, Some(&token), bad, json!({ "calories": 2600 })).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{bad:?} should be rejected");
        assert_eq!(res.json()["issues"][0]["path"], "day");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn needs_at_least_one_value(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let day = jakarta_today().to_string();
    let res = put_day(&app, Some(&token), &day, json!({})).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(res.json()["error"], "invalid_input");
    // a note on its own is enough
    assert_eq!(put_day(&app, Some(&token), &day, json!({ "note": "rest day" })).await.status, StatusCode::OK);
}

#[sqlx::test(migrations = "./migrations")]
async fn rejects_numbers_out_of_range(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let day = jakarta_today().to_string();
    let cases = [
        ("weightKg", json!(34.9)), ("weightKg", json!(200.1)),
        ("calories", json!(-1)), ("calories", json!(15001)),
        ("proteinG", json!(-1)), ("proteinG", json!(1001)),
        ("note", json!("x".repeat(281))),
    ];
    for (field, value) in cases {
        let res = put_day(&app, Some(&token), &day, json!({ field: value })).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{field} should be rejected");
        assert_eq!(res.json()["issues"][0]["path"], field, "the error should name the field");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn logging_the_same_day_again_replaces_it(pool: PgPool) {
    let app = test_app(pool.clone());
    let (token, _) = register_user(&app).await;
    let day = jakarta_today().to_string();
    put_day(&app, Some(&token), &day, json!({ "weightKg": 62.5, "calories": 2700 })).await;
    let res = put_day(&app, Some(&token), &day, json!({ "calories": 3000 })).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["checkin"]["calories"], 3000);
    assert_eq!(res.json()["checkin"]["weightKg"], Value::Null, "PUT replaces the whole day");
    let rows: i64 = sqlx::query_scalar("select count(*) from checkins").fetch_one(&pool).await.unwrap();
    assert_eq!(rows, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn lists_your_days_oldest_first(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let today = jakarta_today();
    let yesterday = today - Duration::days(1);
    put_day(&app, Some(&token), &today.to_string(), json!({ "calories": 2700 })).await;
    put_day(&app, Some(&token), &yesterday.to_string(), json!({ "calories": 2600 })).await;

    let res = list(&app, Some(&token), "").await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let body = res.json();
    assert_eq!(body["checkins"].as_array().unwrap().len(), 2);
    assert_eq!(body["checkins"][0]["day"], yesterday.to_string());
    assert_eq!(body["checkins"][1]["day"], today.to_string());
}

#[sqlx::test(migrations = "./migrations")]
async fn the_default_list_is_the_last_30_days_and_from_to_picks_a_range(pool: PgPool) {
    let app = test_app(pool.clone());
    let (token, id) = register_user(&app).await;
    let today = jakarta_today();
    insert_raw(&pool, &id, today - Duration::days(10), 2500).await;
    insert_raw(&pool, &id, today - Duration::days(40), 2400).await;

    let recent = list(&app, Some(&token), "").await.json();
    assert_eq!(recent["checkins"].as_array().unwrap().len(), 1, "only the day within the last 30");
    assert_eq!(recent["checkins"][0]["day"], (today - Duration::days(10)).to_string());

    let q = format!("?from={}&to={}", today - Duration::days(45), today - Duration::days(35));
    let old = list(&app, Some(&token), &q).await.json();
    assert_eq!(old["checkins"].as_array().unwrap().len(), 1);
    assert_eq!(old["checkins"][0]["day"], (today - Duration::days(40)).to_string());
}

#[sqlx::test(migrations = "./migrations")]
async fn rejects_a_bad_range(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    for q in ["?from=2026-02-01&to=2026-01-01", "?from=2024-01-01&to=2026-01-01", "?from=nope", "?to=2026-99-99"] {
        let res = list(&app, Some(&token), q).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{q} should be rejected");
        assert_eq!(res.json()["error"], "invalid_input");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn everyone_only_sees_their_own_log(pool: PgPool) {
    let app = test_app(pool);
    let (ali, _) = register_as(&app, "ali_01", "Asia/Jakarta").await;
    let (budi, _) = register_as(&app, "budi_02", "Asia/Jakarta").await;
    put_day(&app, Some(&ali), &jakarta_today().to_string(), json!({ "calories": 2700 })).await;
    assert_eq!(list(&app, Some(&budi), "").await.json(), json!({ "checkins": [] }));
}

#[sqlx::test(migrations = "./migrations")]
async fn delete_removes_the_day_and_is_harmless_twice(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let day = jakarta_today().to_string();
    put_day(&app, Some(&token), &day, json!({ "calories": 2700 })).await;
    assert_eq!(delete_day(&app, Some(&token), &day).await.status, StatusCode::NO_CONTENT);
    assert_eq!(list(&app, Some(&token), "").await.json(), json!({ "checkins": [] }));
    assert_eq!(delete_day(&app, Some(&token), &day).await.status, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = "./migrations")]
async fn is_documented_in_swagger(pool: PgPool) {
    let doc = openapi(&test_app(pool)).await;
    for (path, method) in [("/api/checkins", "get"), ("/api/checkins/{day}", "put"), ("/api/checkins/{day}", "delete")] {
        let op = &doc["paths"][path][method];
        assert!(op.is_object(), "{method} {path} is missing from the docs");
        assert_eq!(op["security"][0]["session"], json!([]), "{method} {path} should show it needs the session cookie");
    }
}
