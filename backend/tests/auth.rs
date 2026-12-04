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
    auth::AdminUser,
    models::{Role, User},
};
use uuid::Uuid;

const JULIEN_EMAIL: &str = "julien.bernard@exemple-societe.fr";
const THOMAS_INACTIVE_EMAIL: &str = "thomas.petit@exemple-societe.fr";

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
    let mut user = create_user(&app, "MotDePasse!42", Role::Agent, false).await;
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
    let mut user = create_user(&app, "MotDePasse!42", Role::Agent, false).await;
    let (_, body) = app.login(&user.email, "MotDePasse!42").await;
    let token = body["token"].as_str().unwrap().to_owned();
    assert_eq!(auth_me(&app, &token).await.1["role"], "agent");

    user.role = Role::Admin;
    save(&app, &user).await;
    assert_eq!(auth_me(&app, &token).await.1["role"], "admin");

    soft_delete(&app, user).await;
}

// ---------- forced password change (PASSWORD_CHANGE_REQUIRED) ----------

const TEMP_PASSWORD: &str = "Temporaire-123";

/// Logs in a fresh user who still has a temporary password; returns (user, token).
async fn user_with_temporary_password(app: &TestApp, role: Role) -> (User, String) {
    let user = create_user(app, TEMP_PASSWORD, role, true).await;
    let (status, body) = app.login(&user.email, TEMP_PASSWORD).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "login works with a temporary password"
    );
    assert_eq!(body["user"]["must_change_password"], true);
    (user, body["token"].as_str().unwrap().to_owned())
}

async fn change_password(
    app: &TestApp,
    token: &str,
    current: &str,
    new: &str,
) -> (StatusCode, Value) {
    app.send_token(
        Method::POST,
        "/api/v1/auth/change-password",
        Some(token),
        Some(json!({ "current_password": current, "new_password": new })),
    )
    .await
}

#[tokio::test]
async fn temporary_password_blocks_everything_but_me_and_change_password() {
    let app = TestApp::new().await;
    let (user, token) = user_with_temporary_password(&app, Role::Agent).await;

    for uri in ["/api/v1/tickets", "/api/v1/dashboard/stats", "/api/v1/me"] {
        let (status, body) = app.send_token(Method::GET, uri, Some(&token), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{uri}");
        assert_eq!(body["error"]["code"], "PASSWORD_CHANGE_REQUIRED", "{uri}");
    }
    let (status, body) = app
        .send_token(
            Method::POST,
            "/api/v1/tickets",
            Some(&token),
            Some(json!({"title": "x", "description": "x", "priority": "Low", "service": "ADV"})),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["error"]["code"], "PASSWORD_CHANGE_REQUIRED");

    let (status, me) = auth_me(&app, &token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["must_change_password"], true);

    soft_delete(&app, user).await;
}

#[tokio::test]
async fn change_password_unblocks_and_replaces_the_old_password() {
    let app = TestApp::new().await;
    let (user, token) = user_with_temporary_password(&app, Role::Agent).await;

    let (status, body) = change_password(&app, &token, TEMP_PASSWORD, "MonNouveauMdp!").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["must_change_password"], false);
    assert!(!body.to_string().contains("password_hash"));

    // Same token, now unblocked.
    let (status, _) = app
        .send_token(Method::GET, "/api/v1/tickets", Some(&token), None)
        .await;
    assert_eq!(status, StatusCode::OK);

    // Old password refused, new one accepted.
    assert_eq!(
        app.login(&user.email, TEMP_PASSWORD).await.0,
        StatusCode::UNAUTHORIZED
    );
    let (status, body) = app.login(&user.email, "MonNouveauMdp!").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["user"]["must_change_password"], false);

    soft_delete(&app, user).await;
}

#[tokio::test]
async fn change_password_rejects_bad_input_without_logging_out() {
    let app = TestApp::new().await;
    let (user, token) = user_with_temporary_password(&app, Role::Agent).await;

    // Wrong current password: 400, not 401 (the front logs out on 401).
    let (status, _) = change_password(&app, &token, "pas-le-bon", "MonNouveauMdp!").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // Too short.
    let (status, body) = change_password(&app, &token, TEMP_PASSWORD, "court").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"]["message"].as_str().unwrap().contains("8"));
    // Same as the current one.
    let (status, _) = change_password(&app, &token, TEMP_PASSWORD, TEMP_PASSWORD).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // Missing field / camelCase field names.
    let (status, _) = app
        .send_token(
            Method::POST,
            "/api/v1/auth/change-password",
            Some(&token),
            Some(json!({ "currentPassword": TEMP_PASSWORD, "newPassword": "MonNouveauMdp!" })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Still blocked: nothing was changed.
    let (_, me) = auth_me(&app, &token).await;
    assert_eq!(me["must_change_password"], true);

    soft_delete(&app, user).await;
}

#[tokio::test]
async fn change_password_requires_a_token() {
    let app = TestApp::new().await;
    let (status, _) = app
        .send_token(
            Method::POST,
            "/api/v1/auth/change-password",
            None,
            Some(json!({ "current_password": "a", "new_password": "bbbbbbbb" })),
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

// ---------- AdminUser extractor ----------
// No admin route exists yet (step 4), so the extractor is tested on a throwaway route.

async fn admin_only(AdminUser(user): AdminUser) -> String {
    user.email
}

async fn call_admin_route(app: &TestApp, token: &str) -> (StatusCode, Value) {
    use axum::{body::Body, http::Request, routing::get, Router};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    let router = Router::new()
        .route("/admin-only", get(admin_only))
        .with_state(app.state.clone());
    let req = Request::builder()
        .uri("/admin-only")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let res = router.oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn admin_user_extractor_checks_role_and_pending_password_change() {
    let app = TestApp::new().await;

    let agent = app.token_for(JULIEN_AGENT_T1).await;
    let (status, body) = call_admin_route(&app, &agent).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["error"]["code"], "forbidden");

    let admin = app.token_for(CLAIRE_ADMIN_T1).await;
    assert_eq!(call_admin_route(&app, &admin).await.0, StatusCode::OK);

    // An admin with a temporary password must change it first, like everyone.
    let (user, token) = user_with_temporary_password(&app, Role::Admin).await;
    let (status, body) = call_admin_route(&app, &token).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["error"]["code"], "PASSWORD_CHANGE_REQUIRED");
    soft_delete(&app, user).await;
}
