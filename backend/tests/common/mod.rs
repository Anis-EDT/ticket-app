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
use chrono::Utc;
use http_body_util::BodyExt;
use serde_json::Value;
use ticket_api::{
    build_app,
    jwt::JwtKeys,
    models::{Role, User},
    password::hash_password,
    state::{mongo_env, AppState},
};
use tower::ServiceExt;
use uuid::Uuid;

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

/// Password of every fixture user (docs/fixtures.md).
pub const FIXTURE_PASSWORD: &str = "Password123!";
pub const TEST_JWT_SECRET: &str = "test-secret-test-secret-test-secret!";

pub fn test_jwt() -> JwtKeys {
    JwtKeys::new(TEST_JWT_SECRET).unwrap()
}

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

/// Fixtures in memory, or MongoDB when `TEST_REPO=mongo`.
pub async fn test_state() -> AppState {
    if std::env::var("TEST_REPO").as_deref() == Ok("mongo") {
        dotenvy::dotenv().ok();
        let (uri, db) = mongo_env().expect("MONGODB_URI / MONGODB_DB");
        AppState::from_mongo(&uri, &db, test_jwt())
            .await
            .expect("MongoDB connection")
    } else {
        AppState::from_fixtures(&fixtures_dir(), test_jwt()).expect("fixtures")
    }
}

/// One app = one state. Requests sent through the same `TestApp` see each other's
/// writes (in memory too), so a test can create, then read, then delete.
pub struct TestApp {
    router: Router,
    /// Direct repo access, to set up data the API can't create (yet).
    pub state: AppState,
}

impl TestApp {
    pub async fn new() -> Self {
        let state = test_state().await;
        Self {
            router: build_app(state.clone()),
            state,
        }
    }

    /// A valid token for this user, without going through the login route.
    pub async fn token_for(&self, user_id: &str) -> String {
        let id = Uuid::parse_str(user_id).unwrap();
        let user = self.state.users.find_by_id(id).await.unwrap().unwrap();
        self.state.jwt.issue(user.id, user.role).unwrap().0
    }

    /// Request with arbitrary headers (e.g. `("authorization", "Bearer ...")`).
    pub async fn send_with(
        &self,
        method: Method,
        uri: &str,
        headers: &[(&str, &str)],
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut req = Request::builder().method(method).uri(uri);
        for (name, value) in headers {
            req = req.header(*name, *value);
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

    /// Request as `token` (Bearer), or anonymous with `None`.
    pub async fn send_token(
        &self,
        method: Method,
        uri: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let auth = token.map(|t| format!("Bearer {t}"));
        let headers: Vec<(&str, &str)> = auth
            .as_deref()
            .map(|a| vec![("authorization", a)])
            .unwrap_or_default();
        self.send_with(method, uri, &headers, body).await
    }

    pub async fn login(&self, email: &str, password: &str) -> (StatusCode, Value) {
        let body = serde_json::json!({ "email": email, "password": password });
        self.send_with(Method::POST, "/api/v1/auth/login", &[], Some(body))
            .await
    }

    /// Request as `user` (a fixture user id).
    /// TEMPORARY: uses the dev header `X-User-Id` until step 5 switches it to a token.
    pub async fn send(
        &self,
        method: Method,
        uri: &str,
        user: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let headers: Vec<(&str, &str)> = user.map(|id| vec![("x-user-id", id)]).unwrap_or_default();
        self.send_with(method, uri, &headers, body).await
    }

    pub async fn get(&self, uri: &str, user: Option<&str>) -> (StatusCode, Value) {
        self.send(Method::GET, uri, user, None).await
    }
}

/// Fresh app + one GET: for read-only tests.
pub async fn get(uri: &str, user: Option<&str>) -> (StatusCode, Value) {
    TestApp::new().await.get(uri, user).await
}

/// Creates a user in team 1 with a known password and a random email. For tests that
/// modify users: fixture users are never changed (the Mongo test runs depend on them).
/// Pair it with `soft_delete` at the end of the test.
pub async fn create_user(
    app: &TestApp,
    password: &str,
    role: Role,
    must_change_password: bool,
) -> User {
    let now = Utc::now();
    let user = User {
        id: Uuid::new_v4(),
        team_id: Uuid::parse_str(TEAM_1).unwrap(),
        first_name: "Test".into(),
        last_name: "Auth".into(),
        email: format!("auth-test-{}@exemple-societe.fr", Uuid::new_v4().simple()),
        business_role: "Test".into(),
        role,
        password_hash: hash_password(password).unwrap(),
        must_change_password,
        is_active: true,
        created_at: now,
        updated_at: now,
        deleted_at: None,
    };
    app.state.users.insert(&user).await.unwrap();
    user
}

/// Saves a modified user directly in the repo.
pub async fn save(app: &TestApp, user: &User) {
    assert!(app.state.users.update(user).await.unwrap());
}

pub async fn soft_delete(app: &TestApp, mut user: User) {
    user.deleted_at = Some(Utc::now());
    save(app, &user).await;
}
