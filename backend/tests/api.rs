//! End-to-end API tests against the real fixtures, without opening a port:
//! `oneshot` sends a single request straight into the router.
//! Fixture users referenced here are listed in docs/fixtures.md.
//!
//! Read-only tests. To run them against MongoDB, see `tests/common/mod.rs`:
//!   PowerShell: $env:TEST_REPO="mongo"; cargo test --tests; Remove-Item Env:TEST_REPO

mod common;

use axum::http::StatusCode;
use common::*;

// ---------- auth ----------

#[tokio::test]
async fn health_is_public() {
    let (status, body) = get("/api/v1/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
}

#[tokio::test]
async fn missing_invalid_unknown_or_inactive_user_is_401() {
    for user in [
        None,
        Some("not-a-uuid"),
        Some("20000000-0000-4000-8000-000000000999"),
        Some(THOMAS_INACTIVE_T1),
    ] {
        let (status, body) = get("/api/v1/me", user).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "user {user:?}");
        assert_eq!(body["error"]["code"], "unauthorized");
    }
}

#[tokio::test]
async fn me_returns_user_team_and_permissions() {
    let (status, body) = get("/api/v1/me", Some(JULIEN_AGENT_T1)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["full_name"], "Julien Bernard");
    assert_eq!(body["app_role"], "Agent");
    assert_eq!(body["team"]["id"], TEAM_1);
    assert_eq!(body["permissions"]["can_manage_team"], false);

    let (_, admin) = get("/api/v1/me", Some(CLAIRE_ADMIN_T1)).await;
    assert_eq!(admin["permissions"]["can_manage_team"], true);
}

// ---------- tickets: scoping ----------

#[tokio::test]
async fn ticket_list_is_scoped_to_own_team_and_excludes_deleted() {
    let (status, body) = get("/api/v1/tickets?page_size=100", Some(JULIEN_AGENT_T1)).await;
    assert_eq!(status, StatusCode::OK);
    let items = body["items"].as_array().unwrap();
    assert!(items.iter().all(|t| t["team"]["id"] == TEAM_1));
    assert!(items.iter().all(|t| t["id"] != TICKET_T1_DELETED));
    assert_eq!(body["total"], active_count(|t| t["team_id"] == TEAM_1));
}

#[tokio::test]
async fn agent_can_edit_only_own_tickets_admin_can_edit_all_team_tickets() {
    let (_, body) = get("/api/v1/tickets?page_size=100", Some(JULIEN_AGENT_T1)).await;
    for t in body["items"].as_array().unwrap() {
        let own = t["creator"]["id"] == JULIEN_AGENT_T1;
        assert_eq!(t["can_edit"], own, "ticket {}", t["id"]);
        assert_eq!(t["can_delete"], own, "ticket {}", t["id"]);
    }

    let (_, body) = get("/api/v1/tickets?page_size=100", Some(CLAIRE_ADMIN_T1)).await;
    assert!(body["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|t| t["can_edit"] == true));
}

#[tokio::test]
async fn ticket_detail_respects_team_scope() {
    let (status, body) = get(
        &format!("/api/v1/tickets/{TICKET_JULIEN}"),
        Some(JULIEN_AGENT_T1),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["can_edit"], true);

    let (status, body) = get(
        &format!("/api/v1/tickets/{TICKET_T1_OTHER}"),
        Some(JULIEN_AGENT_T1),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "colleague's ticket is readable");
    assert_eq!(body["can_edit"], false, "...but read-only");

    // Other team's ticket and soft-deleted ticket: both 404.
    for id in [TICKET_T2, TICKET_T1_DELETED] {
        let (status, _) = get(&format!("/api/v1/tickets/{id}"), Some(JULIEN_AGENT_T1)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "ticket {id}");
    }

    // Team 2 admin can't read team 1 tickets either.
    let (status, _) = get(
        &format!("/api/v1/tickets/{TICKET_JULIEN}"),
        Some(NICOLAS_ADMIN_T2),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

// ---------- tickets: filters, sort, pagination ----------

#[tokio::test]
async fn mine_filter_returns_only_own_tickets() {
    let (_, body) = get(
        "/api/v1/tickets?mine=true&page_size=100",
        Some(JULIEN_AGENT_T1),
    )
    .await;
    let items = body["items"].as_array().unwrap();
    assert!(!items.is_empty());
    assert!(items.iter().all(|t| t["creator"]["id"] == JULIEN_AGENT_T1));
    assert_eq!(
        body["total"],
        active_count(|t| t["creator_id"] == JULIEN_AGENT_T1)
    );
}

#[tokio::test]
async fn filters_combine() {
    let (_, body) = get(
        "/api/v1/tickets?status=Open&service=ADV&page_size=100",
        Some(CLAIRE_ADMIN_T1),
    )
    .await;
    for t in body["items"].as_array().unwrap() {
        assert_eq!(t["status"], "Open");
        assert_eq!(t["service"], "ADV");
    }
    assert_eq!(
        body["total"],
        active_count(|t| t["team_id"] == TEAM_1 && t["status"] == "Open" && t["service"] == "ADV")
    );
}

#[tokio::test]
async fn search_is_case_insensitive_on_title_and_description() {
    let (_, body) = get(
        "/api/v1/tickets?q=FACTURE&page_size=100",
        Some(CLAIRE_ADMIN_T1),
    )
    .await;
    let items = body["items"].as_array().unwrap();
    assert!(!items.is_empty());
    for t in items {
        let text = format!("{} {}", t["title"], t["description"]).to_lowercase();
        assert!(text.contains("facture"));
    }
}

#[tokio::test]
async fn sort_by_priority_desc_puts_critical_first() {
    let (_, body) = get(
        "/api/v1/tickets?sort=priority&order=desc&page_size=100",
        Some(CLAIRE_ADMIN_T1),
    )
    .await;
    let rank = |p: &str| {
        ["Low", "Normal", "High", "Critical"]
            .iter()
            .position(|x| *x == p)
    };
    let ranks: Vec<_> = body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| rank(t["priority"].as_str().unwrap()))
        .collect();
    assert!(ranks.windows(2).all(|w| w[0] >= w[1]));
}

#[tokio::test]
async fn pagination_splits_results_without_overlap() {
    let (_, p1) = get("/api/v1/tickets?page=1&page_size=5", Some(CLAIRE_ADMIN_T1)).await;
    let (_, p2) = get("/api/v1/tickets?page=2&page_size=5", Some(CLAIRE_ADMIN_T1)).await;
    assert_eq!(p1["items"].as_array().unwrap().len(), 5);
    assert_eq!(p1["total"], p2["total"]);
    let ids1: Vec<_> = p1["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| &t["id"])
        .collect();
    assert!(p2["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|t| !ids1.contains(&&t["id"])));
}

#[tokio::test]
async fn invalid_query_params_are_400() {
    for uri in [
        "/api/v1/tickets?page=0",
        "/api/v1/tickets?page_size=1000",
        "/api/v1/tickets?status=Unknown",
    ] {
        let (status, _) = get(uri, Some(CLAIRE_ADMIN_T1)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
    }
}

// ---------- teams ----------

#[tokio::test]
async fn team_and_members_visible_only_to_own_team() {
    let (status, team) = get(&format!("/api/v1/teams/{TEAM_1}"), Some(JULIEN_AGENT_T1)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(team["admin"]["id"], CLAIRE_ADMIN_T1);
    assert_eq!(team["can_manage"], false);

    let (status, members) = get(
        &format!("/api/v1/teams/{TEAM_1}/members"),
        Some(JULIEN_AGENT_T1),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let members = members.as_array().unwrap();
    assert_eq!(members[0]["id"], CLAIRE_ADMIN_T1, "admin listed first");
    assert!(members.iter().any(|m| m["is_active"] == false));

    for uri in [
        format!("/api/v1/teams/{TEAM_2}"),
        format!("/api/v1/teams/{TEAM_2}/members"),
    ] {
        let (status, _) = get(&uri, Some(JULIEN_AGENT_T1)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
    }
}

// ---------- dashboard ----------

#[tokio::test]
async fn dashboard_is_identical_for_everyone_and_has_no_ticket_content() {
    let (s1, a) = get("/api/v1/dashboard/stats", Some(JULIEN_AGENT_T1)).await;
    let (s2, b) = get("/api/v1/dashboard/stats", Some(NICOLAS_ADMIN_T2)).await;
    assert_eq!(s1, StatusCode::OK);
    assert_eq!(s2, StatusCode::OK);
    assert_eq!(a, b);

    assert_eq!(a["total"], active_count(|_| true));
    let s = &a["by_status"];
    assert_eq!(
        s["open"].as_u64().unwrap()
            + s["in_progress"].as_u64().unwrap()
            + s["done"].as_u64().unwrap(),
        a["total"].as_u64().unwrap()
    );
    assert_eq!(a["by_team"].as_array().unwrap().len(), 3);

    let text = a.to_string();
    assert!(!text.contains("\"title\"") && !text.contains("\"description\""));
}

#[tokio::test]
async fn dashboard_requires_a_user() {
    let (status, _) = get("/api/v1/dashboard/stats", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

// ---------- dev ----------

#[tokio::test]
async fn dev_users_lists_everyone_for_the_switcher() {
    let (status, body) = get("/api/v1/dev/users", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 12);
}
