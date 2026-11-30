//! Shared test helpers. `tests/common/mod.rs` (not `tests/common.rs`) so Cargo doesn't
//! treat it as a test file of its own.
//!
//! Storage: in-memory fixtures by default. `TEST_REPO=mongo` runs the same tests
//! against MongoDB (MONGODB_URI / MONGODB_DB from env or backend/.env), on a
//! freshly seeded database: `cargo run --bin seed -- --reset`.

#![allow(dead_code)] // each test file uses a different subset of these helpers

use std::path::PathBuf;

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::Value;
use ticket_api::{
    build_app,
    state::{mongo_env, AppState},
};
use tower::ServiceExt;

pub const CLAIRE_ADMIN_T1: &str = "20000000-0000-4000-8000-000000000001";
pub const JULIEN_AGENT_T1: &str = "20000000-0000-4000-8000-000000000002";
pub const SOPHIE_AGENT_T1: &str = "20000000-0000-4000-8000-000000000003";
pub const THOMAS_INACTIVE_T1: &str = "20000000-0000-4000-8000-000000000006";
pub const NICOLAS_ADMIN_T2: &str = "20000000-0000-4000-8000-000000000007";
pub const TEAM_1: &str = "10000000-0000-4000-8000-000000000001";
pub const TEAM_2: &str = "10000000-0000-4000-8000-000000000002";
pub const TICKET_JULIEN: &str = "30000000-0000-4000-8000-000000000001";
pub const TICKET_T1_OTHER: &str = "30000000-0000-4000-8000-000000000004";
pub const TICKET_T2: &str = "30000000-0000-4000-8000-000000000023";
pub const TICKET_T1_DELETED: &str = "30000000-0000-4000-8000-000000000006";

pub fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

/// Reads tickets.json directly, to compute expected values independently of the API.
pub fn raw_tickets() -> Vec<Value> {
    let raw = std::fs::read_to_string(fixtures_dir().join("tickets.json")).unwrap();
    serde_json::from_str(&raw).unwrap()
}

pub fn active_count(pred: impl Fn(&Value) -> bool) -> u64 {
    raw_tickets()
        .iter()
        .filter(|t| t["deleted_at"].is_null() && pred(t))
        .count() as u64
}

/// One app = one state. Requests sent through the same `TestApp` see each other's
/// writes (in memory too), so a test can create, then read, then delete.
pub struct TestApp {
    router: Router,
}

impl TestApp {
    pub async fn new() -> Self {
        let state = if std::env::var("TEST_REPO").as_deref() == Ok("mongo") {
            dotenvy::dotenv().ok();
            let (uri, db) = mongo_env().expect("MONGODB_URI / MONGODB_DB");
            AppState::from_mongo(&uri, &db)
                .await
                .expect("MongoDB connection")
        } else {
            AppState::from_fixtures(&fixtures_dir()).expect("fixtures")
        };
        Self {
            router: build_app(state),
        }
    }

    pub async fn send(
        &self,
        method: Method,
        uri: &str,
        user: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut req = Request::builder().method(method).uri(uri);
        if let Some(id) = user {
            req = req.header("x-user-id", id);
        }
        let body = match body {
            Some(json) => {
                req = req.header(header::CONTENT_TYPE, "application/json");
                Body::from(json.to_string())
            }
            None => Body::empty(),
        };
        // Router is cheap to clone (Arc inside); `oneshot` consumes the clone.
        let res = self
            .router
            .clone()
            .oneshot(req.body(body).unwrap())
            .await
            .unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, json)
    }

    pub async fn get(&self, uri: &str, user: Option<&str>) -> (StatusCode, Value) {
        self.send(Method::GET, uri, user, None).await
    }
}

/// Fresh app + one GET: for read-only tests.
pub async fn get(uri: &str, user: Option<&str>) -> (StatusCode, Value) {
    TestApp::new().await.get(uri, user).await
}
