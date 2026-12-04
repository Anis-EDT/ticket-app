//! Data access layer.
//!
//! Handlers and services only ever see these traits. Two implementations:
//! - `memory.rs`: data loaded from the JSON fixtures (default, used by tests)
//! - `mongo.rs`: MongoDB (`REPO=mongo`)
//!
//! The choice is made once at startup in `state.rs`; nothing above this layer changes.
//!
//! Rust notes:
//! - `#[async_trait]` lets trait methods be `async` AND be used as trait objects
//!   (`Arc<dyn TicketRepo>`). Native `async fn` in traits exists, but isn't usable
//!   behind `dyn` yet, which is what we need to swap implementations at runtime.
//! - `Send + Sync` is required because Axum handles requests on many threads, and the
//!   repos are shared between them.

pub mod memory;
pub mod mongo;

use async_trait::async_trait;
use uuid::Uuid;

use crate::models::{Priority, Service, Status, Team, Ticket, User};

#[derive(Debug, thiserror::Error)]
pub enum RepoError {
    #[error("storage error: {0}")]
    Backend(String),
    /// A unique index refused the write (today: `users.email`).
    #[error("duplicate key")]
    Duplicate,
}

pub type RepoResult<T> = Result<T, RepoError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortField {
    #[default]
    CreatedAt,
    UpdatedAt,
    Priority,
    Status,
    Title,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortOrder {
    Asc,
    #[default]
    Desc,
}

/// Everything a ticket list query can filter/sort on. Built by the service layer.
#[derive(Debug, Clone, Default)]
pub struct TicketFilter {
    pub team_id: Option<Uuid>,
    pub q: Option<String>,
    pub status: Option<Status>,
    pub priority: Option<Priority>,
    pub service: Option<Service>,
    pub creator_id: Option<Uuid>,
    pub sort: SortField,
    pub order: SortOrder,
}

#[derive(Debug, Clone, Copy)]
pub struct PageRequest {
    pub page: u64,
    pub page_size: u64,
}

/// Raw aggregated counts. In Mongo this becomes one aggregation pipeline.
#[derive(Debug, Clone, Default)]
pub struct TicketStatsRaw {
    pub total: u64,
    pub by_status: Vec<(Status, u64)>,
    pub by_priority: Vec<(Priority, u64)>,
    pub by_service: Vec<(Service, u64)>,
    pub by_team: Vec<(Uuid, u64)>,
    pub by_creator: Vec<(Uuid, u64)>,
    /// ("2026-09", count), sorted by month.
    pub created_by_month: Vec<(String, u64)>,
}

#[async_trait]
pub trait TeamRepo: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> RepoResult<Option<Team>>;
    async fn list_all(&self) -> RepoResult<Vec<Team>>;
    async fn insert(&self, team: &Team) -> RepoResult<()>;
}

#[async_trait]
pub trait UserRepo: Send + Sync {
    /// Returns deactivated users too (callers decide), but never soft-deleted ones.
    async fn find_by_id(&self, id: Uuid) -> RepoResult<Option<User>>;
    async fn find_by_ids(&self, ids: &[Uuid]) -> RepoResult<Vec<User>>;
    async fn list_by_team(&self, team_id: Uuid) -> RepoResult<Vec<User>>;
    async fn list_all(&self) -> RepoResult<Vec<User>>;
    /// `email` must already be normalized (`models::normalize_email`).
    /// Returns deactivated users too, never soft-deleted ones.
    async fn find_by_email(&self, email: &str) -> RepoResult<Option<User>>;
    /// `Err(RepoError::Duplicate)` if the email is already taken.
    async fn insert(&self, user: &User) -> RepoResult<()>;
    /// Replaces the stored user with the same id. `false` if there is none.
    /// `Err(RepoError::Duplicate)` if the new email belongs to someone else.
    async fn update(&self, user: &User) -> RepoResult<bool>;
}

#[async_trait]
pub trait TicketRepo: Send + Sync {
    /// Never returns soft-deleted tickets.
    async fn find_by_id(&self, id: Uuid) -> RepoResult<Option<Ticket>>;
    /// Returns (page of tickets, total matching count). Soft-deleted excluded.
    async fn search(
        &self,
        filter: &TicketFilter,
        page: PageRequest,
    ) -> RepoResult<(Vec<Ticket>, u64)>;
    async fn stats(&self) -> RepoResult<TicketStatsRaw>;
    async fn insert(&self, ticket: &Ticket) -> RepoResult<()>;
    /// Replaces the stored ticket that has the same id (soft delete = save with
    /// `deleted_at` set). Returns `false` if no ticket has this id.
    async fn update(&self, ticket: &Ticket) -> RepoResult<bool>;
}
