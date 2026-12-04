//! First admin seeded from ADMIN_EMAIL / ADMIN_PASSWORD, and the user writes it relies on.
//!
//! Runs on fixtures by default and on MongoDB with `TEST_REPO=mongo`. Users can't be
//! hard-deleted, so the tests use a random email each run and soft-delete what they create.

mod common;

use chrono::Utc;
use common::*;
use ticket_api::{
    bootstrap::{ensure_admin, AdminSeed, SeedOutcome, DEFAULT_TEAM_NAME},
    models::{Role, User},
    password::verify_password,
    repo::RepoError,
    state::AppState,
};
use uuid::Uuid;

fn random_email() -> String {
    format!("Admin.Test-{}@Exemple-Societe.fr", Uuid::new_v4().simple())
}

async fn soft_delete(state: &AppState, mut user: User) {
    user.deleted_at = Some(Utc::now());
    assert!(state.users.update(&user).await.unwrap());
}

#[tokio::test]
async fn creates_the_admin_once_then_does_nothing() {
    let state = test_state().await;
    let seed = AdminSeed {
        email: random_email(),
        password: "MotDePasse!42".into(),
    };
    let email = seed.email.to_lowercase();

    let first = ensure_admin(&state, &seed).await.unwrap();
    assert_eq!(
        first,
        SeedOutcome::Created {
            email: email.clone()
        }
    );

    let admin = state.users.find_by_email(&email).await.unwrap().unwrap();
    assert_eq!(admin.email, email, "stored in lowercase");
    assert_eq!(admin.role, Role::Admin);
    assert!(!admin.must_change_password);
    assert!(admin.is_active);
    assert!(admin.password_hash.starts_with("$argon2id$"));
    assert!(verify_password("MotDePasse!42", &admin.password_hash));
    // Joined an existing fixture team, no new team created.
    assert!(state
        .teams
        .find_by_id(admin.team_id)
        .await
        .unwrap()
        .is_some());
    assert_eq!(state.teams.list_all().await.unwrap().len(), 3);

    // Idempotent, and a different env password changes nothing.
    let again = AdminSeed {
        email: seed.email.clone(),
        password: "AutreMotDePasse".into(),
    };
    assert_eq!(
        ensure_admin(&state, &again).await.unwrap(),
        SeedOutcome::AlreadyExists {
            email: email.clone()
        }
    );
    let unchanged = state.users.find_by_email(&email).await.unwrap().unwrap();
    assert_eq!(unchanged.id, admin.id);
    assert_eq!(unchanged.password_hash, admin.password_hash);

    soft_delete(&state, admin).await;
}

#[tokio::test]
async fn existing_user_with_that_email_is_left_untouched() {
    let state = test_state().await;
    // Claire is a fixture admin. Upper case on purpose: emails are normalized.
    let seed = AdminSeed {
        email: "  CLAIRE.MARTIN@exemple-societe.fr ".into(),
        password: "MotDePasse!42".into(),
    };
    let before = state
        .users
        .find_by_email("claire.martin@exemple-societe.fr")
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        ensure_admin(&state, &seed).await.unwrap(),
        SeedOutcome::AlreadyExists { .. }
    ));
    let after = state
        .users
        .find_by_email("claire.martin@exemple-societe.fr")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(after.password_hash, before.password_hash);
}

#[tokio::test]
async fn duplicate_email_is_refused_by_the_repo() {
    let state = test_state().await;
    let mut fake = state
        .users
        .find_by_email("julien.bernard@exemple-societe.fr")
        .await
        .unwrap()
        .unwrap();
    fake.id = Uuid::new_v4();
    assert!(matches!(
        state.users.insert(&fake).await,
        Err(RepoError::Duplicate)
    ));
}

/// Always in memory: needs a database without any team.
#[tokio::test]
async fn empty_database_gets_a_default_team() {
    let dir = std::env::temp_dir().join(format!("ticket-empty-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    for file in ["teams.json", "users.json", "tickets.json"] {
        std::fs::write(dir.join(file), "[]").unwrap();
    }
    let state = AppState::from_fixtures(&dir, test_jwt()).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    let seed = AdminSeed {
        email: "admin@exemple-societe.fr".into(),
        password: "MotDePasse!42".into(),
    };
    ensure_admin(&state, &seed).await.unwrap();

    let teams = state.teams.list_all().await.unwrap();
    assert_eq!(teams.len(), 1);
    assert_eq!(teams[0].name, DEFAULT_TEAM_NAME);
    let admin = state
        .users
        .find_by_email("admin@exemple-societe.fr")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(admin.team_id, teams[0].id);
    assert_eq!(teams[0].admin_id, admin.id);
}

/// The only test touching ADMIN_* variables (env vars are process-wide, so keeping
/// them in one test avoids races between tests running in parallel).
#[test]
fn admin_seed_from_env() {
    // `set_var` is `unsafe` from edition 2024 on (not thread-safe); fine in edition 2021.
    let set = |email: Option<&str>, password: Option<&str>| {
        match email {
            Some(v) => std::env::set_var("ADMIN_EMAIL", v),
            None => std::env::remove_var("ADMIN_EMAIL"),
        }
        match password {
            Some(v) => std::env::set_var("ADMIN_PASSWORD", v),
            None => std::env::remove_var("ADMIN_PASSWORD"),
        }
    };
    set(None, None);
    assert!(AdminSeed::from_env().unwrap().is_none());
    set(Some("a@b.fr"), None);
    assert!(AdminSeed::from_env().is_err(), "only one of the two");
    set(Some("a@b.fr"), Some("court"));
    assert!(AdminSeed::from_env().is_err(), "password too short");
    set(Some("pas-un-email"), Some("assezlong"));
    assert!(AdminSeed::from_env().is_err());
    set(Some("a@b.fr"), Some("assezlong"));
    let seed = AdminSeed::from_env().unwrap().unwrap();
    assert_eq!(seed.email, "a@b.fr");
    set(None, None);
}
