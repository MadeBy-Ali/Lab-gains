//! STEP 6 — GET and PUT /api/profile  (src/profile.rs)
//! The signed-in user's saved calculator inputs. PUT replaces the whole profile.
//! Body: { sex, age, weightKg, heightCm, activity, experience, pace, goalKg, meals, units }
//! Run: cargo test --test step6_profile
mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

fn sample() -> Value {
    json!({
        "sex": "male", "age": 26, "weightKg": 62.0, "heightCm": 170, "activity": 2,
        "experience": "intermediate", "pace": 0.5, "goalKg": 5.0, "meals": 4, "units": "metric"
    })
}
fn with(extra: Value) -> Value {
    let mut body = sample();
    body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    body
}
async fn get_profile(app: &axum::Router, token: Option<&str>) -> Res {
    send(app, Method::GET, "/api/profile", None, token).await
}
async fn put_profile(app: &axum::Router, token: Option<&str>, body: Value) -> Res {
    send(app, Method::PUT, "/api/profile", Some(body), token).await
}

#[sqlx::test(migrations = "./migrations")]
async fn both_need_you_to_be_signed_in(pool: PgPool) {
    let app = test_app(pool);
    assert_eq!(get_profile(&app, None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(put_profile(&app, None, sample()).await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn starts_empty(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let res = get_profile(&app, Some(&token)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.json(), json!({ "profile": null }));
}

#[sqlx::test(migrations = "./migrations")]
async fn put_saves_it_and_get_returns_it(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;

    let saved = put_profile(&app, Some(&token), sample()).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    let profile = saved.json()["profile"].clone();
    for (key, value) in sample().as_object().unwrap() {
        assert_eq!(&profile[key], value, "field {key}");
    }
    assert!(profile["updatedAt"].is_string(), "updatedAt should be a timestamp string");

    let read = get_profile(&app, Some(&token)).await.json();
    assert_eq!(read["profile"], profile);
}

#[sqlx::test(migrations = "./migrations")]
async fn put_again_replaces_the_profile(pool: PgPool) {
    let app = test_app(pool.clone());
    let (token, _) = register_user(&app).await;
    put_profile(&app, Some(&token), sample()).await;
    let res = put_profile(&app, Some(&token), with(json!({ "age": 30, "units": "imperial", "experience": "advanced" }))).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    let read = get_profile(&app, Some(&token)).await.json();
    assert_eq!(read["profile"]["age"], 30);
    assert_eq!(read["profile"]["units"], "imperial");
    assert_eq!(read["profile"]["experience"], "advanced");
    let rows: i64 = sqlx::query_scalar("select count(*) from profiles").fetch_one(&pool).await.unwrap();
    assert_eq!(rows, 1, "one profile per user: update it, don't add a second row");
}

#[sqlx::test(migrations = "./migrations")]
async fn everyone_has_their_own_profile(pool: PgPool) {
    let app = test_app(pool);
    let (ali, _) = register_as(&app, "ali_01", "Asia/Jakarta").await;
    let (budi, _) = register_as(&app, "budi_02", "Asia/Jakarta").await;
    put_profile(&app, Some(&ali), sample()).await;
    assert_eq!(get_profile(&app, Some(&budi)).await.json(), json!({ "profile": null }));
}

#[sqlx::test(migrations = "./migrations")]
async fn rejects_numbers_outside_the_calculator_limits(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let cases = [
        ("age", json!(14)), ("age", json!(81)),
        ("weightKg", json!(34.9)), ("weightKg", json!(200.1)),
        ("heightCm", json!(129)), ("heightCm", json!(221)),
        ("activity", json!(-1)), ("activity", json!(5)),
        ("pace", json!(-0.1)), ("pace", json!(1.1)),
        ("goalKg", json!(0.5)), ("goalKg", json!(20.5)),
        ("meals", json!(1)), ("meals", json!(7)),
    ];
    for (field, value) in cases {
        let res = put_profile(&app, Some(&token), with(json!({ field: value }))).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{field} = {value} should be rejected");
        assert_eq!(res.json()["error"], "invalid_input");
        assert_eq!(res.json()["issues"][0]["path"], field, "the error should name the field");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn rejects_choices_that_do_not_exist(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    for bad in [json!({ "sex": "robot" }), json!({ "experience": "wizard" }), json!({ "units": "furlongs" })] {
        let res = put_profile(&app, Some(&token), with(bad.clone())).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{bad} should be rejected");
        assert_eq!(res.json()["error"], "invalid_input");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn rejects_a_missing_field(pool: PgPool) {
    let app = test_app(pool);
    let (token, _) = register_user(&app).await;
    let mut body = sample();
    body.as_object_mut().unwrap().remove("meals");
    assert_eq!(put_profile(&app, Some(&token), body).await.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "./migrations")]
async fn is_documented_in_swagger(pool: PgPool) {
    let doc = openapi(&test_app(pool)).await;
    for method in ["get", "put"] {
        let op = &doc["paths"]["/api/profile"][method];
        assert!(op.is_object(), "{method} /api/profile is missing from the docs");
        assert_eq!(op["security"][0]["session"], json!([]), "{method} /api/profile should show it needs the session cookie");
    }
}
