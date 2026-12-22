//! STEP 10 — the leaderboard  (src/leaderboard.rs), plus a refactor of src/stats.rs
//!   GET /api/leaderboard   public, no sign-in needed
//!   { "leaderboard": [ { rank, displayName, currentStreak, bestStreak, consistency } ] }
//! Who's on it: users with showOnLeaderboard = true AND a current streak above 0. Top 50.
//! Order: currentStreak, then daysLogged30 (more logged days in the last 30 wins), both highest first.
//! Exact ties share a rank (1, 1, 3), and are listed by displayName.
//! Never shows usernames, ids or body numbers: only the display name and streak numbers.
//! Run: cargo test --test step10_leaderboard   (and step9_stats must stay green after the refactor)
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

/// A user straight in the database (registering through the API hashes a password, which is slow
/// when a test needs dozens of users). Returns the user id.
async fn user(pool: &PgPool, username: &str, display_name: &str, opted_in: bool, tz: &str) -> Uuid {
    sqlx::query_scalar(
        "insert into users (username, display_name, timezone, show_on_leaderboard) values ($1, $2, $3, $4) returning id",
    )
    .bind(username)
    .bind(display_name)
    .bind(tz)
    .bind(opted_in)
    .fetch_one(pool)
    .await
    .unwrap()
}
/// Check-ins on these days, counted back from the user's today (0 = today, 1 = yesterday...).
async fn days_ago(pool: &PgPool, user_id: Uuid, tz: &str, ago: impl IntoIterator<Item = i64>) {
    let today = today_in(tz);
    for n in ago {
        sqlx::query("insert into checkins (user_id, day, weight_kg) values ($1, $2, 70)")
            .bind(user_id)
            .bind(today - Duration::days(n))
            .execute(pool)
            .await
            .unwrap();
    }
}
const JKT: &str = "Asia/Jakarta";

async fn board(app: &axum::Router) -> Vec<Value> {
    let res = send(app, Method::GET, "/api/leaderboard", None, None).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    res.json()["leaderboard"].as_array().expect("leaderboard should be a list").clone()
}
fn names(rows: &[Value]) -> Vec<&str> {
    rows.iter().map(|r| r["displayName"].as_str().unwrap()).collect()
}

#[sqlx::test(migrations = "./migrations")]
async fn is_public_and_empty_at_first(pool: PgPool) {
    let res = send(&test_app(pool), Method::GET, "/api/leaderboard", None, None).await;
    assert_eq!(res.status, StatusCode::OK, "no sign-in needed: {}", res.body);
    assert_eq!(res.json(), json!({ "leaderboard": [] }));
}

#[sqlx::test(migrations = "./migrations")]
async fn shows_exactly_these_fields_and_nothing_private(pool: PgPool) {
    let id = user(&pool, "ali_01", "Ali", true, JKT).await;
    days_ago(&pool, id, JKT, [0, 1, 2]).await;
    let rows = board(&test_app(pool)).await;
    assert_eq!(
        rows,
        vec![json!({ "rank": 1, "displayName": "Ali", "currentStreak": 3, "bestStreak": 3, "consistency": 10 })],
        "no username, id, weight or email on the public board"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn only_opted_in_users_with_a_live_streak(pool: PgPool) {
    let shy = user(&pool, "shy", "Shy", false, JKT).await;
    days_ago(&pool, shy, JKT, 0..20).await; // long streak, but didn't opt in
    let broken = user(&pool, "broken", "Broken", true, JKT).await;
    days_ago(&pool, broken, JKT, 2..10).await; // opted in, but missed yesterday
    let _never = user(&pool, "never", "Never", true, JKT).await; // opted in, never logged
    let on = user(&pool, "on_it", "On", true, JKT).await;
    days_ago(&pool, on, JKT, [1]).await; // yesterday only: still alive today

    assert_eq!(names(&board(&test_app(pool)).await), vec!["On"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn ranks_by_streak_then_by_days_in_the_last_30(pool: PgPool) {
    let a = user(&pool, "alpha", "Alpha", true, JKT).await;
    days_ago(&pool, a, JKT, 0..5).await; // streak 5
    let b = user(&pool, "bravo", "Bravo", true, JKT).await;
    days_ago(&pool, b, JKT, (0..3).chain(5..15)).await; // streak 3, 13 days in 30
    let c = user(&pool, "charlie", "Charlie", true, JKT).await;
    days_ago(&pool, c, JKT, 0..3).await; // streak 3, 3 days in 30
    let d = user(&pool, "delta", "Delta", true, JKT).await;
    days_ago(&pool, d, JKT, 0..10).await; // streak 10

    let rows = board(&test_app(pool)).await;
    assert_eq!(names(&rows), vec!["Delta", "Alpha", "Bravo", "Charlie"]);
    let ranks: Vec<i64> = rows.iter().map(|r| r["rank"].as_i64().unwrap()).collect();
    assert_eq!(ranks, vec![1, 2, 3, 4]);
}

#[sqlx::test(migrations = "./migrations")]
async fn exact_ties_share_a_rank(pool: PgPool) {
    for (username, display) in [("zed", "Zed"), ("amy", "Amy")] {
        let id = user(&pool, username, display, true, JKT).await;
        days_ago(&pool, id, JKT, 0..4).await;
    }
    let last = user(&pool, "last", "Last", true, JKT).await;
    days_ago(&pool, last, JKT, [0]).await;

    let rows = board(&test_app(pool)).await;
    assert_eq!(names(&rows), vec!["Amy", "Zed", "Last"], "ties are listed by display name");
    let ranks: Vec<i64> = rows.iter().map(|r| r["rank"].as_i64().unwrap()).collect();
    assert_eq!(ranks, vec![1, 1, 3]);
}

#[sqlx::test(migrations = "./migrations")]
async fn best_streak_is_shown_even_when_it_was_an_older_run(pool: PgPool) {
    let id = user(&pool, "comeback", "Comeback", true, JKT).await;
    days_ago(&pool, id, JKT, (0..2).chain(10..18)).await;
    let rows = board(&test_app(pool)).await;
    assert_eq!(rows[0]["currentStreak"], 2);
    assert_eq!(rows[0]["bestStreak"], 8);
}

#[sqlx::test(migrations = "./migrations")]
async fn each_user_is_judged_by_their_own_today(pool: PgPool) {
    let tz = "Pacific/Pago_Pago"; // UTC-11
    let id = user(&pool, "samoa", "Samoa", true, tz).await;
    days_ago(&pool, id, tz, [0]).await;
    let rows = board(&test_app(pool)).await;
    assert_eq!(names(&rows), vec!["Samoa"]);
    assert_eq!(rows[0]["currentStreak"], 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn shows_the_top_50(pool: PgPool) {
    for i in 0..55i64 {
        let id = user(&pool, &format!("user_{i:02}"), &format!("User {i:02}"), true, JKT).await;
        days_ago(&pool, id, JKT, 0..=i).await; // user_54 has the longest streak
    }
    let rows = board(&test_app(pool)).await;
    assert_eq!(rows.len(), 50);
    assert_eq!(rows[0]["displayName"], "User 54");
    assert_eq!(rows[49]["displayName"], "User 05");
}

#[sqlx::test(migrations = "./migrations")]
async fn opting_in_through_the_api_puts_you_on_it(pool: PgPool) {
    let app = test_app(pool.clone());
    let (token, id) = register_user(&app).await;
    days_ago(&pool, Uuid::parse_str(&id).unwrap(), JKT, [0]).await;
    assert!(board(&app).await.is_empty(), "off by default");

    send(&app, Method::PATCH, "/api/account", Some(json!({ "showOnLeaderboard": true, "displayName": "Ali" })), Some(&token)).await;
    assert_eq!(names(&board(&app).await), vec!["Ali"]);
}

#[sqlx::test(migrations = "./migrations")]
async fn is_documented_in_swagger_as_public(pool: PgPool) {
    let doc = openapi(&test_app(pool)).await;
    let op = &doc["paths"]["/api/leaderboard"]["get"];
    assert!(op.is_object(), "GET /api/leaderboard is missing from the docs");
    assert!(op["security"].is_null(), "the leaderboard is public: no lock icon");
}
