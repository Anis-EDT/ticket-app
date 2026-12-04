//! Shared application state, cloned into every request by Axum.
//!
//! Rust note: `Arc` = atomically reference-counted pointer. Cloning an `Arc` doesn't
//! copy the repo, it just bumps a counter, so cloning `AppState` per request is cheap.
//! `dyn TicketRepo` = "some type implementing TicketRepo, decided at runtime", which is
//! what lets us choose memory or MongoDB at startup without changing handlers.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::jwt::JwtKeys;
use crate::repo::{memory, mongo, RepoError, TeamRepo, TicketRepo, UserRepo};

#[derive(Clone)]
pub struct AppState {
    pub teams: Arc<dyn TeamRepo>,
    pub users: Arc<dyn UserRepo>,
    pub tickets: Arc<dyn TicketRepo>,
    /// Signs and verifies login tokens (cheap to clone: an `Arc` inside).
    pub jwt: JwtKeys,
}

impl AppState {
    pub fn from_fixtures(dir: &Path, jwt: JwtKeys) -> Result<Self, RepoError> {
        let (teams, users, tickets) = memory::load_fixtures(dir)?;
        Ok(Self {
            teams: Arc::new(teams),
            users: Arc::new(users),
            tickets: Arc::new(tickets),
            jwt,
        })
    }

    pub async fn from_mongo(uri: &str, db_name: &str, jwt: JwtKeys) -> Result<Self, RepoError> {
        let db = mongo::connect(uri, db_name).await?;
        mongo::ensure_indexes(&db).await?;
        let (teams, users, tickets) = mongo::repos(&db);
        Ok(Self {
            teams: Arc::new(teams),
            users: Arc::new(users),
            tickets: Arc::new(tickets),
            jwt,
        })
    }

    /// Picks the storage from environment variables (see `.env.example`):
    /// - `REPO=memory` (default): JSON fixtures from `FIXTURES_DIR` or `backend/fixtures`
    /// - `REPO=mongo`: needs `MONGODB_URI` and `MONGODB_DB`
    ///
    /// `JWT_SECRET` is required in both cases.
    /// Returns a human-readable description of what was chosen, for the startup log.
    pub async fn from_env() -> Result<(Self, String), String> {
        let jwt = JwtKeys::from_env()?;
        let repo = std::env::var("REPO").unwrap_or_else(|_| "memory".into());
        match repo.as_str() {
            "memory" => {
                let dir = fixtures_dir();
                let state = Self::from_fixtures(&dir, jwt).map_err(|e| e.to_string())?;
                Ok((state, format!("memory (fixtures: {})", dir.display())))
            }
            "mongo" => {
                let (uri, db) = mongo_env()?;
                let state = Self::from_mongo(&uri, &db, jwt)
                    .await
                    .map_err(|e| format!("MongoDB connection failed: {e}"))?;
                Ok((state, format!("mongo (database: {db})")))
            }
            other => Err(format!("REPO must be 'memory' or 'mongo', got '{other}'")),
        }
    }
}

pub fn fixtures_dir() -> PathBuf {
    std::env::var("FIXTURES_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures"))
}

/// Reads MONGODB_URI and MONGODB_DB, with a clear message if one is missing.
pub fn mongo_env() -> Result<(String, String), String> {
    let uri =
        std::env::var("MONGODB_URI").map_err(|_| "MONGODB_URI is not set (see .env.example)")?;
    let db = std::env::var("MONGODB_DB").map_err(|_| "MONGODB_DB is not set (see .env.example)")?;
    Ok((uri, db))
}
