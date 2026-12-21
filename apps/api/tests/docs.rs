//! (Mine.) The API documents itself: Swagger UI at /docs, OpenAPI JSON at /api-docs/openapi.json.
//! When you add an endpoint, add its path to EXPECTED so a forgotten annotation fails the build.
mod common;

use axum::http::{Method, StatusCode};
use common::*;
use sqlx::PgPool;

const EXPECTED: &[(&str, &str)] = &[
    ("/healthz", "get"),
    ("/readyz", "get"),
    ("/api/auth/register", "post"),
    ("/api/auth/login", "post"),
    ("/api/auth/logout", "post"),
    ("/api/auth/me", "get"),
];

#[sqlx::test(migrations = "./migrations")]
async fn openapi_json_documents_every_endpoint(pool: PgPool) {
    let res = send(&test_app(pool), Method::GET, "/api-docs/openapi.json", None, None).await;
    assert_eq!(res.status, StatusCode::OK);
    let doc = res.json();
    for (path, method) in EXPECTED {
        assert!(doc["paths"][path][method].is_object(), "{method} {path} is missing from the OpenAPI doc");
    }
    assert_eq!(doc["components"]["securitySchemes"]["session"]["in"], "cookie");
    assert_eq!(doc["paths"]["/api/auth/me"]["get"]["security"][0]["session"], serde_json::json!([]));
}

#[sqlx::test(migrations = "./migrations")]
async fn swagger_ui_is_served_at_docs(pool: PgPool) {
    let res = send(&test_app(pool), Method::GET, "/docs/", None, None).await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(res.body.contains("swagger"), "expected the Swagger UI page");
}
