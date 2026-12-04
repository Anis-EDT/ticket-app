//! First admin account, created at server startup from `ADMIN_EMAIL` / `ADMIN_PASSWORD`
//! (there is no public sign-up, so someone has to exist before anyone can log in).
//!
//! Idempotent: if a user with that email already exists (active or not, whatever their
//! role), nothing happens. The env password is only used the very first time; changing
//! it later does NOT change the stored password.

use chrono::Utc;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{normalize_email, Role, Team, User},
    password,
    repo::RepoError,
    state::AppState,
};

/// Team given to the first admin when the database has no team at all
/// (every user belongs to exactly one team, decision D6).
pub const DEFAULT_TEAM_NAME: &str = "Administration";

pub struct AdminSeed {
    pub email: String,
    pub password: String,
}

impl AdminSeed {
    /// - both variables set: `Ok(Some(seed))`
    /// - neither set: `Ok(None)` (the caller logs a warning and starts anyway)
    /// - only one set, or an invalid value: `Err`, so a typo in `.env` is noticed at startup
    pub fn from_env() -> Result<Option<Self>, String> {
        // `.ok()` turns "variable missing" into `None`; `.filter` also treats "" as missing.
        let email = std::env::var("ADMIN_EMAIL")
            .ok()
            .filter(|v| !v.trim().is_empty());
        let password = std::env::var("ADMIN_PASSWORD")
            .ok()
            .filter(|v| !v.is_empty());
        match (email, password) {
            (None, None) => Ok(None),
            (Some(email), Some(password)) => {
                if !email.contains('@') {
                    return Err(format!("ADMIN_EMAIL is not an email address: '{email}'"));
                }
                password::validate_new_password(&password)
                    .map_err(|_| "ADMIN_PASSWORD must be at least 8 characters".to_string())?;
                Ok(Some(Self { email, password }))
            }
            _ => Err("set both ADMIN_EMAIL and ADMIN_PASSWORD (or neither)".into()),
        }
    }
}

/// What `ensure_admin` did, for the startup log.
#[derive(Debug, PartialEq, Eq)]
pub enum SeedOutcome {
    Created { email: String },
    AlreadyExists { email: String },
}

pub async fn ensure_admin(state: &AppState, seed: &AdminSeed) -> Result<SeedOutcome, AppError> {
    let email = normalize_email(&seed.email);
    if state.users.find_by_email(&email).await?.is_some() {
        return Ok(SeedOutcome::AlreadyExists { email });
    }

    let now = Utc::now();
    let user_id = Uuid::new_v4();

    // Join the first existing team (by name), or create one if the database is empty.
    // `min_by` over `iter()` gives a reference; `.map(|t| t.id)` copies the id out
    // (Uuid is `Copy`), so we don't keep borrowing `teams`.
    let teams = state.teams.list_all().await?;
    let team_id = match teams
        .iter()
        .min_by(|a, b| a.name.cmp(&b.name))
        .map(|t| t.id)
    {
        Some(id) => id,
        None => {
            let team = Team {
                id: Uuid::new_v4(),
                name: DEFAULT_TEAM_NAME.into(),
                description: "Équipe créée automatiquement pour le premier administrateur.".into(),
                admin_id: user_id,
                created_at: now,
                updated_at: now,
            };
            state.teams.insert(&team).await?;
            team.id
        }
    };

    let user = User {
        id: user_id,
        team_id,
        first_name: "Administrateur".into(),
        last_name: String::new(),
        email: email.clone(),
        business_role: "Administrateur".into(),
        role: Role::Admin,
        password_hash: password::hash_password(&seed.password)?,
        // Spec: the env-provided password is the admin's real password, no forced change.
        must_change_password: false,
        is_active: true,
        created_at: now,
        updated_at: now,
        deleted_at: None,
    };
    match state.users.insert(&user).await {
        Ok(()) => Ok(SeedOutcome::Created { email }),
        // Another server instance created it between our check and our insert.
        Err(RepoError::Duplicate) => Ok(SeedOutcome::AlreadyExists { email }),
        // `.into()` converts RepoError -> AppError through the `From` impl in error.rs.
        Err(e) => Err(e.into()),
    }
}
