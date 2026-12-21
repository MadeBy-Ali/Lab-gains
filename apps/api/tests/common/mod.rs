//! (Mine.) Helpers shared by the test files: build the app on a test database and send it requests.
#![allow(dead_code)] // each test file uses a different subset

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use gains_api::{app, config::Config, state::AppState};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt; // brings `.oneshot()`: send one request straight into the router

pub const COOKIE: &str = "gains_session";

pub fn test_app(pool: PgPool) -> Router {
    app(AppState::new(pool, Config::for_tests()))
}

/// A response with its body already read.
pub struct Res {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: String,
}

impl Res {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("expected JSON, got: {}", self.body))
    }
    pub fn set_cookies(&self) -> Vec<String> {
        self.headers.get_all(header::SET_COOKIE).iter().map(|v| v.to_str().unwrap().to_owned()).collect()
    }
    /// The whole Set-Cookie line for the session cookie, if any.
    pub fn session_set_cookie(&self) -> Option<String> {
        self.set_cookies().into_iter().find(|c| c.starts_with(&format!("{COOKIE}=")))
    }
    /// Just the token value (None if the cookie was cleared or never set).
    pub fn session_token(&self) -> Option<String> {
        let line = self.session_set_cookie()?;
        let value = line[COOKIE.len() + 1..].split(';').next().unwrap_or("").to_owned();
        (!value.is_empty()).then_some(value)
    }
}

pub async fn send(app: &Router, method: Method, uri: &str, body: Option<Value>, session: Option<&str>) -> Res {
    let mut req = Request::builder().method(method).uri(uri);
    if let Some(token) = session {
        req = req.header(header::COOKIE, format!("{COOKIE}={token}"));
    }
    let req = match body {
        Some(v) => req.header(header::CONTENT_TYPE, "application/json").body(Body::from(v.to_string())).unwrap(),
        None => req.body(Body::empty()).unwrap(),
    };
    let res = app.clone().oneshot(req).await.unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Res { status, headers, body: String::from_utf8_lossy(&bytes).into_owned() }
}

pub async fn post(app: &Router, uri: &str, body: Value) -> Res {
    send(app, Method::POST, uri, Some(body), None).await
}

/// Register someone and return (session token, user id).
pub async fn register_user(app: &Router) -> (String, String) {
    let res = post(app, "/api/auth/register", json!({ "username": "ali_01", "password": "correct horse battery" })).await;
    assert_eq!(res.status, StatusCode::CREATED, "register_user failed: {}", res.body);
    let token = res.session_token().expect("register should set a session cookie");
    (token, res.json()["user"]["id"].as_str().unwrap().to_owned())
}

/// Register a specific username in a specific timezone; returns (session token, user id).
pub async fn register_as(app: &Router, username: &str, timezone: &str) -> (String, String) {
    let res = post(
        app,
        "/api/auth/register",
        json!({ "username": username, "password": "correct horse battery", "timezone": timezone }),
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "register_as failed: {}", res.body);
    let token = res.session_token().expect("register should set a session cookie");
    (token, res.json()["user"]["id"].as_str().unwrap().to_owned())
}

/// GET the OpenAPI JSON (to check an endpoint is documented).
pub async fn openapi(app: &Router) -> Value {
    send(app, Method::GET, "/api-docs/openapi.json", None, None).await.json()
}
