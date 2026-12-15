//! (Mine. Passes already.) The probes Docker and Kubernetes will use.
mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrations = "./migrations")]
async fn healthz_says_the_process_is_alive(pool: PgPool) {
    let res = send(&test_app(pool), Method::GET, "/healthz", None, None).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json(), json!({ "ok": true }));
}

#[sqlx::test(migrations = "./migrations")]
async fn readyz_checks_the_database_answers(pool: PgPool) {
    let res = send(&test_app(pool), Method::GET, "/readyz", None, None).await;
    assert_eq!(res.status, StatusCode::OK);
}

#[sqlx::test(migrations = "./migrations")]
async fn unknown_routes_answer_404_in_the_standard_shape(pool: PgPool) {
    let res = send(&test_app(pool), Method::GET, "/nope", None, None).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.json()["error"], "not_found");
}
