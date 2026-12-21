//! STEP 9 — streaks  (src/stats.rs)
//!   GET /api/stats   { "stats": { today, currentStreak, bestStreak, totalDays, daysLogged30,
//!                                 consistency, loggedToday, lastLogged } }
//! A day counts if it has a check-in. "Today" is the user's own today (their timezone).
//!   currentStreak  consecutive days ending today, or ending yesterday if today isn't logged yet
//!                  (the streak is still alive until today is over)
//!   bestStreak     the longest run ever
//!   daysLogged30   logged days among today and the 29 days before it
//!   consistency    daysLogged30 out of 30, as a whole percent (rounded)
//! Run: cargo test --test step9_stats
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
/// Old days can't be logged through the API, so tests put check-ins in directly.
/// `ago` is how many days before `today`: 0 = today, 1 = yesterday...
async fn log_days_ago(pool: &PgPool, user_id: &str, today: NaiveDate, ago: &[i64]) {
    for n in ago {
        sqlx::query("insert into checkins (user_id, day, calories) values ($1, $2, 2500)")
            .bind(Uuid::parse_str(user_id).unwrap())
            .bind(today - Duration::days(*n))
            .execute(pool)
            .await
            .unwrap();
    }
}
async fn stats(app: &axum::Router, token: Option<&str>) -> Res {
    send(app, Method::GET, "/api/stats", None, token).await
}
async fn my_stats(app: &axum::Router, token: &str) -> Value {
    let res = stats(app, Some(token)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    res.json()["stats"].clone()
}

#[sqlx::test(migrations = "./migrations")]
async fn needs_you_to_be_signed_in(pool: PgPool) {
    assert_eq!(stats(&test_app(pool), None).await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_new_user_has_all_zeros(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let res = stats(&app, Some(&token)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(
        res.json(),
        json!({ "stats": {
            "today": jakarta_today().to_string(),
            "currentStreak": 0, "bestStreak": 0, "totalDays": 0,
            "daysLogged30": 0, "consistency": 0,
            "loggedToday": false, "lastLogged": null
        }})
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn logging_today_starts_a_streak(pool: PgPool) {
    let app = test_app(pool.clone());
    let (token, id) = register_user(&app).await;
    log_days_ago(&pool, &id, jakarta_today(), &[0]).await;
    let s = my_stats(&app, &token).await;
    assert_eq!(s["currentStreak"], 1);
    assert_eq!(s["bestStreak"], 1);
    assert_eq!(s["totalDays"], 1);
    assert_eq!(s["daysLogged30"], 1);
    assert_eq!(s["consistency"], 3, "1 of 30 = 3.33% rounds to 3");
    assert_eq!(s["loggedToday"], true);
    assert_eq!(s["lastLogged"], jakarta_today().to_string());
}

#[sqlx::test(migrations = "./migrations")]
async fn the_streak_survives_until_today_is_over(pool: PgPool) {
    let app = test_app(pool.clone());
    let (token, id) = register_user(&app).await;
    log_days_ago(&pool, &id, jakarta_today(), &[1, 2, 3]).await; // not today yet
    let s = my_stats(&app, &token).await;
    assert_eq!(s["currentStreak"], 3, "a run ending yesterday is still alive");
    assert_eq!(s["loggedToday"], false);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_missed_day_breaks_the_streak(pool: PgPool) {
    let app = test_app(pool.clone());
    let (token, id) = register_user(&app).await;
    log_days_ago(&pool, &id, jakarta_today(), &[2, 3]).await; // yesterday was missed
    let s = my_stats(&app, &token).await;
    assert_eq!(s["currentStreak"], 0);
    assert_eq!(s["bestStreak"], 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn best_and_current_are_different_runs(pool: PgPool) {
    let app = test_app(pool.clone());
    let (token, id) = register_user(&app).await;
    // an old run of 5, a gap, then today + yesterday
    log_days_ago(&pool, &id, jakarta_today(), &[20, 19, 18, 17, 16, 1, 0]).await;
    let s = my_stats(&app, &token).await;
    assert_eq!(s["bestStreak"], 5);
    assert_eq!(s["currentStreak"], 2);
    assert_eq!(s["totalDays"], 7);
}

#[sqlx::test(migrations = "./migrations")]
async fn consistency_looks_at_today_and_the_29_days_before(pool: PgPool) {
    let app = test_app(pool.clone());
    let (token, id) = register_user(&app).await;
    let every_other_day: Vec<i64> = (0..30).step_by(2).collect(); // 15 days within the window
    log_days_ago(&pool, &id, jakarta_today(), &every_other_day).await;
    log_days_ago(&pool, &id, jakarta_today(), &[30, 45]).await; // outside the window
    let s = my_stats(&app, &token).await;
    assert_eq!(s["daysLogged30"], 15);
    assert_eq!(s["consistency"], 50);
    assert_eq!(s["totalDays"], 17, "totalDays counts everything");

    let (token2, id2) = register_as(&app, "every_day", "Asia/Jakarta").await;
    log_days_ago(&pool, &id2, jakarta_today(), &(0..30).collect::<Vec<_>>()).await;
    let s = my_stats(&app, &token2).await;
    assert_eq!(s["consistency"], 100);
    assert_eq!(s["currentStreak"], 30);
}

#[sqlx::test(migrations = "./migrations")]
async fn today_is_the_users_own_today(pool: PgPool) {
    let app = test_app(pool.clone());
    // UTC-11: often still "yesterday" compared to Jakarta
    let (token, id) = register_as(&app, "samoa", "Pacific/Pago_Pago").await;
    let their_today = today_in("Pacific/Pago_Pago");
    log_days_ago(&pool, &id, their_today, &[0]).await;
    let s = my_stats(&app, &token).await;
    assert_eq!(s["today"], their_today.to_string());
    assert_eq!(s["loggedToday"], true);
    assert_eq!(s["currentStreak"], 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn only_your_own_days_count(pool: PgPool) {
    let app = test_app(pool.clone());
    let (a, _) = register_as(&app, "aaa", "Asia/Jakarta").await;
    let (_, b_id) = register_as(&app, "bbb", "Asia/Jakarta").await;
    log_days_ago(&pool, &b_id, jakarta_today(), &[0, 1, 2]).await;
    let s = my_stats(&app, &a).await;
    assert_eq!(s["totalDays"], 0);
    assert_eq!(s["currentStreak"], 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn is_documented_in_swagger(pool: PgPool) {
    let doc = openapi(&test_app(pool)).await;
    let op = &doc["paths"]["/api/stats"]["get"];
    assert!(op.is_object(), "GET /api/stats is missing from the docs");
    assert_eq!(op["security"][0]["session"], json!([]), "should show it needs the session cookie");
}
