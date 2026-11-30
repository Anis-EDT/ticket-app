//! Write tests: POST / PATCH / DELETE on tickets.
//!
//! Every test creates its OWN ticket and soft-deletes it at the end, and never modifies
//! fixture tickets, so the suite can also run against a seeded MongoDB
//! (`TEST_REPO=mongo`, see tests/common/mod.rs) without changing the counts the
//! read tests rely on.

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{json, Value};

fn new_ticket(title: &str) -> Value {
    json!({
        "title": title,
        "description": "Ticket créé par les tests automatiques.",
        "priority": "Normal",
        "service": "ADV",
    })
}

/// Creates a ticket as `user`, asserts 201, returns its id.
async fn create(app: &TestApp, user: &str, title: &str) -> String {
    let (status, body) = app
        .send(
            Method::POST,
            "/api/v1/tickets",
            Some(user),
            Some(new_ticket(title)),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_str().unwrap().to_owned()
}

async fn patch(app: &TestApp, user: &str, id: &str, body: Value) -> (StatusCode, Value) {
    app.send(
        Method::PATCH,
        &format!("/api/v1/tickets/{id}"),
        Some(user),
        Some(body),
    )
    .await
}

async fn delete(app: &TestApp, user: &str, id: &str) -> StatusCode {
    app.send(
        Method::DELETE,
        &format!("/api/v1/tickets/{id}"),
        Some(user),
        None,
    )
    .await
    .0
}

// ---------- POST ----------

#[tokio::test]
async fn create_sets_server_fields_and_is_scoped_to_the_team() {
    let app = TestApp::new().await;
    let (status, t) = app
        .send(
            Method::POST,
            "/api/v1/tickets",
            Some(JULIEN_AGENT_T1),
            Some(json!({
                "title": "  Test création  ",
                "description": "Détail",
                "priority": "High",
                "service": "ADP",
            })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{t}");
    assert_eq!(t["title"], "Test création", "title is trimmed");
    assert_eq!(t["status"], "Open");
    assert_eq!(t["priority"], "High");
    assert_eq!(t["service"], "ADP");
    assert_eq!(t["creator"]["id"], JULIEN_AGENT_T1);
    assert_eq!(t["team"]["id"], TEAM_1);
    assert_eq!(t["created_at"], t["updated_at"]);
    assert_eq!(t["can_edit"], true);
    assert_eq!(t["allowed_statuses"], json!(["InProgress"]));
    let id = t["id"].as_str().unwrap();

    // Visible to the team (read-only for a colleague), invisible to other teams.
    let (status, seen) = app
        .get(&format!("/api/v1/tickets/{id}"), Some(SOPHIE_AGENT_T1))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(seen["can_edit"], false);
    assert_eq!(seen["allowed_statuses"], json!([]));
    let (status, _) = app
        .get(&format!("/api/v1/tickets/{id}"), Some(NICOLAS_ADMIN_T2))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Shows up in "my tickets".
    let (_, mine) = app
        .get(
            "/api/v1/tickets?mine=true&page_size=100",
            Some(JULIEN_AGENT_T1),
        )
        .await;
    assert!(mine["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x["id"] == id));

    assert_eq!(
        delete(&app, JULIEN_AGENT_T1, id).await,
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn create_rejects_invalid_bodies_with_json_errors() {
    let app = TestApp::new().await;
    let long_title = "x".repeat(151);
    let cases = [
        json!({"title": "   ", "description": "d", "priority": "Low", "service": "ADV"}),
        json!({"title": long_title, "description": "d", "priority": "Low", "service": "ADV"}),
        json!({"title": "t", "description": "", "priority": "Low", "service": "ADV"}),
        json!({"title": "t", "description": "d", "priority": "Urgent", "service": "ADV"}),
        json!({"title": "t", "description": "d", "priority": "Low"}),
        json!({"title": "t", "description": "d", "priority": "Low", "service": "ADV", "status": "Done"}),
    ];
    for body in cases {
        let (status, err) = app
            .send(
                Method::POST,
                "/api/v1/tickets",
                Some(JULIEN_AGENT_T1),
                Some(body.clone()),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(err["error"]["code"], "bad_request", "{body}");
    }

    let (status, _) = app
        .send(Method::POST, "/api/v1/tickets", None, Some(new_ticket("t")))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = app
        .send(
            Method::POST,
            "/api/v1/tickets",
            Some(THOMAS_INACTIVE_T1),
            Some(new_ticket("t")),
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

// ---------- PATCH ----------

#[tokio::test]
async fn patch_changes_only_given_fields() {
    let app = TestApp::new().await;
    let id = create(&app, JULIEN_AGENT_T1, "Avant").await;

    let (status, t) = patch(
        &app,
        JULIEN_AGENT_T1,
        &id,
        json!({"title": " Après ", "priority": "Critical"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{t}");
    assert_eq!(t["title"], "Après");
    assert_eq!(t["priority"], "Critical");
    assert_eq!(t["description"], "Ticket créé par les tests automatiques.");
    assert_eq!(t["service"], "ADV");
    assert!(t["updated_at"].as_str() >= t["created_at"].as_str());

    // Persisted, not just echoed.
    let (_, again) = app
        .get(&format!("/api/v1/tickets/{id}"), Some(JULIEN_AGENT_T1))
        .await;
    assert_eq!(again["title"], "Après");

    for bad in [json!({}), json!({"title": ""}), json!({"titel": "typo"})] {
        let (status, _) = patch(&app, JULIEN_AGENT_T1, &id, bad.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
    }

    assert_eq!(
        delete(&app, JULIEN_AGENT_T1, &id).await,
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn status_follows_the_lifecycle() {
    let app = TestApp::new().await;
    let id = create(&app, JULIEN_AGENT_T1, "Cycle de vie").await;

    // (target status, expected HTTP status, expected allowed_statuses after a success)
    let steps = [
        ("Done", StatusCode::CONFLICT, None),
        ("InProgress", StatusCode::OK, Some(json!(["Open", "Done"]))),
        ("Done", StatusCode::OK, Some(json!(["InProgress"]))),
        ("Open", StatusCode::CONFLICT, None),
        ("InProgress", StatusCode::OK, Some(json!(["Open", "Done"]))),
        ("Open", StatusCode::OK, Some(json!(["InProgress"]))),
    ];
    for (target, expected, allowed) in steps {
        let (status, body) = patch(&app, JULIEN_AGENT_T1, &id, json!({ "status": target })).await;
        assert_eq!(status, expected, "-> {target}: {body}");
        if let Some(allowed) = allowed {
            assert_eq!(body["status"], target);
            assert_eq!(body["allowed_statuses"], allowed);
        } else {
            assert_eq!(body["error"]["code"], "conflict");
        }
    }

    assert_eq!(
        delete(&app, JULIEN_AGENT_T1, &id).await,
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn agent_cannot_change_a_colleague_ticket() {
    let app = TestApp::new().await;
    // Fixture ticket of a colleague: readable, so 403 (not 404). Nothing is modified.
    let (status, err) = patch(
        &app,
        JULIEN_AGENT_T1,
        TICKET_T1_OTHER,
        json!({"title": "Hack"}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(err["error"]["code"], "forbidden");
    assert_eq!(
        delete(&app, JULIEN_AGENT_T1, TICKET_T1_OTHER).await,
        StatusCode::FORBIDDEN
    );

    // Other team or already deleted: 404, as for reads.
    for id in [TICKET_T2, TICKET_T1_DELETED] {
        let (status, _) = patch(&app, JULIEN_AGENT_T1, id, json!({"title": "x"})).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "patch {id}");
        assert_eq!(
            delete(&app, JULIEN_AGENT_T1, id).await,
            StatusCode::NOT_FOUND,
            "delete {id}"
        );
    }
    // A Team Admin can't touch another team's tickets either.
    let (status, _) = patch(&app, NICOLAS_ADMIN_T2, TICKET_JULIEN, json!({"title": "x"})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (_, unchanged) = app
        .get(
            &format!("/api/v1/tickets/{TICKET_T1_OTHER}"),
            Some(JULIEN_AGENT_T1),
        )
        .await;
    assert_ne!(unchanged["title"], "Hack");
}

// ---------- DELETE ----------

#[tokio::test]
async fn team_admin_can_edit_and_delete_an_agent_ticket() {
    let app = TestApp::new().await;
    let id = create(&app, JULIEN_AGENT_T1, "Pour l'admin").await;

    let (status, t) = patch(&app, CLAIRE_ADMIN_T1, &id, json!({"status": "InProgress"})).await;
    assert_eq!(status, StatusCode::OK, "{t}");
    assert_eq!(t["creator"]["id"], JULIEN_AGENT_T1, "creator unchanged");

    assert_eq!(
        delete(&app, CLAIRE_ADMIN_T1, &id).await,
        StatusCode::NO_CONTENT
    );

    // Gone everywhere for everyone, and a second delete is a 404.
    let (status, _) = app
        .get(&format!("/api/v1/tickets/{id}"), Some(JULIEN_AGENT_T1))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, list) = app
        .get("/api/v1/tickets?page_size=100", Some(CLAIRE_ADMIN_T1))
        .await;
    assert!(list["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|x| x["id"] != id));
    assert_eq!(
        delete(&app, CLAIRE_ADMIN_T1, &id).await,
        StatusCode::NOT_FOUND
    );
    let (status, _) = patch(&app, CLAIRE_ADMIN_T1, &id, json!({"title": "x"})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn dashboard_counts_follow_writes() {
    // Memory only: in Mongo mode other tests run in parallel against the same database,
    // so global counts aren't stable while this test runs.
    if std::env::var("TEST_REPO").as_deref() == Ok("mongo") {
        return;
    }
    let app = TestApp::new().await;
    let total = |s: &Value| s["total"].as_u64().unwrap();
    let (_, before) = app
        .get("/api/v1/dashboard/stats", Some(JULIEN_AGENT_T1))
        .await;

    let id = create(&app, JULIEN_AGENT_T1, "Compté").await;
    let (_, during) = app
        .get("/api/v1/dashboard/stats", Some(JULIEN_AGENT_T1))
        .await;
    assert_eq!(total(&during), total(&before) + 1);
    assert_eq!(
        during["by_status"]["open"].as_u64().unwrap(),
        before["by_status"]["open"].as_u64().unwrap() + 1
    );

    assert_eq!(
        delete(&app, JULIEN_AGENT_T1, &id).await,
        StatusCode::NO_CONTENT
    );
    let (_, after) = app
        .get("/api/v1/dashboard/stats", Some(JULIEN_AGENT_T1))
        .await;
    assert_eq!(total(&after), total(&before));
}
