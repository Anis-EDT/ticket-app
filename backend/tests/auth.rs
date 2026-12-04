//! Login, JWT and the current-user extractor.
//!
//! Tests that change a user (deactivate, change role) create their OWN user with a random
//! email and soft-delete it at the end: fixture users are never modified, so the suite
//! also runs against a seeded MongoDB (`TEST_REPO=mongo`).

mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, Utc};
use common::*;
use serde_json::{json, Value};
use ticket_api::{
    models::{Role, User},
    password::hash_password,
};
use uuid::Uuid;

const JULIEN_EMAIL: &str = "julien.bernard@exemple-societe.fr";
const THOMAS_INACTIVE_EMAIL: &str = "thomas.petit@exemple-societe.fr";

/// Creates an active agent in team 1 with a known password.
async fn create_user(app: &TestApp, password: &str) -> User {
    let now = Utc::now();
    let user = User {
        id: Uuid::new_v4(),
        team_id: Uuid::parse_str(TEAM_1).unwrap(),
        first_name: "Test".into(),
        last_name: "Auth".into(),
        email: format!("auth-test-{}@exemple-societe.fr", Uuid::new_v4().simple()),
        business_role: "Test".into(),
        role: Role::Agent,
        password_hash: hash_password(password).unwrap(),
        must_change_password: false,
        is_active: true,
        created_at: now,
        updated_at: now,
        deleted_at: None,
    };
    app.state.users.insert(&user).await.unwrap();
    user
}

async fn save(app: &TestApp, user: &User) {
    assert!(app.state.users.update(user).await.unwrap());
}

async fn soft_delete(app: &TestApp, mut user: User) {
    user.deleted_at = Some(Utc::now());
    save(app, &user).await;
}

async fn auth_me(app: &TestApp, token: &str) -> (StatusCode, Value) {
    app.send_token(Method::GET, "/api/v1/auth/me", Some(token), None)
        .await
}

// ---------- login ----------

#[tokio::test]
async fn login_returns_a_token_and_the_user_without_hash() {
    let app = TestApp::new().await;
    let (status, body) = app.login(JULIEN_EMAIL, FIXTURE_PASSWORD).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["token"].as_str().unwrap().split('.').count() == 3);
    assert!(body["expires_at"].is_string());
    assert_eq!(body["user"]["email"], JULIEN_EMAIL);
    assert_eq!(body["user"]["role"], "agent");
    assert_eq!(body["user"]["must_change_password"], false);

    let raw = body.to_string();
    assert!(!raw.contains("password_hash") && !raw.contains("$argon2"));

    // The token works.
    let (status, me) = auth_me(&app, body["token"].as_str().unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["email"], JULIEN_EMAIL);
    assert!(!me.to_string().contains("password_hash"));
}

#[tokio::test]
async fn login_email_is_case_and_space_insensitive() {
    let app = TestApp::new().await;
    let (status, _) = app
        .login("  Julien.BERNARD@exemple-societe.fr ", FIXTURE_PASSWORD)
        .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn unknown_email_and_wrong_password_get_the_same_answer() {
    let app = TestApp::new().await;
    let wrong_password = app.login(JULIEN_EMAIL, "mauvais-mot-de-passe").await;
    let unknown_email = app
        .login("personne@exemple-societe.fr", FIXTURE_PASSWORD)
        .await;
    assert_eq!(wrong_password.0, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong_password, unknown_email, "identical status AND body");
    assert_eq!(wrong_password.1["error"]["code"], "invalid_credentials");
    assert_eq!(
        wrong_password.1["error"]["message"],
        "Identifiants invalides"
    );
}

#[tokio::test]
async fn deactivated_account_cannot_log_in() {
    let app = TestApp::new().await;
    let (status, body) = app.login(THOMAS_INACTIVE_EMAIL, FIXTURE_PASSWORD).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "account_disabled");
    // With a wrong password, nothing reveals that the account exists.
    let (_, body) = app.login(THOMAS_INACTIVE_EMAIL, "mauvais").await;
    assert_eq!(body["error"]["code"], "invalid_credentials");
}

#[tokio::test]
async fn malformed_login_body_is_400() {
    let app = TestApp::new().await;
    let (status, body) = app
        .send_with(
            Method::POST,
            "/api/v1/auth/login",
            &[],
            Some(json!({ "email": JULIEN_EMAIL })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "bad_request");
}

// ---------- token checks ----------

#[tokio::test]
async fn missing_malformed_foreign_or_expired_token_is_401() {
    let app = TestApp::new().await;
    let me = "/api/v1/auth/me";

    let (status, _) = app.send_token(Method::GET, me, None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = auth_me(&app, "pas.un.jwt").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = app
        .send_with(Method::GET, me, &[("authorization", "Basic abc")], None)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let julien = Uuid::parse_str(JULIEN_AGENT_T1).unwrap();
    let other = ticket_api::jwt::JwtKeys::new("an-attacker-secret-an-attacker-secret").unwrap();
    let (forged, _) = other.issue(julien, Role::Admin).unwrap();
    let (status, _) = auth_me(&app, &forged).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (expired, _) = app
        .state
        .jwt
        .issue_at(julien, Role::Agent, Utc::now() - Duration::hours(9))
        .unwrap();
    let (status, body) = auth_me(&app, &expired).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(body["error"]["message"]
        .as_str()
        .unwrap()
        .contains("expirée"));
}

#[tokio::test]
async fn a_bad_token_never_falls_back_to_the_dev_header() {
    let app = TestApp::new().await;
    let (status, _) = app
        .send_with(
            Method::GET,
            "/api/v1/auth/me",
            &[
                ("authorization", "Bearer pas.un.jwt"),
                ("x-user-id", JULIEN_AGENT_T1),
            ],
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn tokens_also_work_on_existing_routes() {
    let app = TestApp::new().await;
    let token = app.token_for(JULIEN_AGENT_T1).await;
    let (status, body) = app
        .send_token(Method::GET, "/api/v1/tickets", Some(&token), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

// ---------- user reloaded on every request ----------

#[tokio::test]
async fn deactivation_invalidates_the_current_token() {
    let app = TestApp::new().await;
    let mut user = create_user(&app, "MotDePasse!42").await;
    let (status, body) = app.login(&user.email, "MotDePasse!42").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let token = body["token"].as_str().unwrap().to_owned();
    assert_eq!(auth_me(&app, &token).await.0, StatusCode::OK);

    user.is_active = false;
    save(&app, &user).await;
    assert_eq!(auth_me(&app, &token).await.0, StatusCode::UNAUTHORIZED);

    soft_delete(&app, user).await;
}

#[tokio::test]
async fn role_change_is_seen_without_a_new_token() {
    let app = TestApp::new().await;
    let mut user = create_user(&app, "MotDePasse!42").await;
    let (_, body) = app.login(&user.email, "MotDePasse!42").await;
    let token = body["token"].as_str().unwrap().to_owned();
    assert_eq!(auth_me(&app, &token).await.1["role"], "agent");

    user.role = Role::Admin;
    save(&app, &user).await;
    assert_eq!(auth_me(&app, &token).await.1["role"], "admin");

    soft_delete(&app, user).await;
}
