//! API response/request shapes. Kept separate from `models.rs` so the storage format
//! and the public API can evolve independently (e.g. we never expose `deleted_at`).
//! Mirror of `frontend/src/api/types.ts`: keep both in sync.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::{Priority, Role, Service, Status, Team, User};
use crate::repo::{SortField, SortOrder};

#[derive(Debug, Serialize)]
pub struct UserSummary {
    pub id: Uuid,
    pub full_name: String,
}

#[derive(Debug, Serialize)]
pub struct TeamSummary {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct UserDto {
    pub id: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub full_name: String,
    pub email: String,
    pub business_role: String,
    pub role: Role,
    pub must_change_password: bool,
    pub is_active: bool,
    pub team: TeamSummary,
}

impl UserDto {
    pub fn new(user: &User, team: &Team) -> Self {
        Self {
            id: user.id,
            first_name: user.first_name.clone(),
            last_name: user.last_name.clone(),
            full_name: user.full_name(),
            email: user.email.clone(),
            business_role: user.business_role.clone(),
            role: user.role,
            must_change_password: user.must_change_password,
            is_active: user.is_active,
            team: TeamSummary {
                id: team.id,
                name: team.name.clone(),
            },
        }
    }
}

#[derive(Debug, Serialize)]
pub struct MeDto {
    #[serde(flatten)]
    pub user: UserDto,
    pub permissions: MePermissions,
}

#[derive(Debug, Serialize)]
pub struct MePermissions {
    pub can_manage_team: bool,
}

/// Body of POST /auth/login.
/// No `Debug` derive on purpose: a `{:?}` in a log line would print the password.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoginInput {
    pub email: String,
    pub password: String,
}

/// Body of POST /auth/change-password. No `Debug`, same reason as `LoginInput`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangePasswordInput {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub token: String,
    /// When the token stops working (8 h after login). No refresh: log in again.
    pub expires_at: DateTime<Utc>,
    pub user: MeDto,
}

#[derive(Debug, Serialize)]
pub struct TicketDto {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub status: Status,
    pub priority: Priority,
    pub service: Service,
    pub creator: UserSummary,
    pub team: TeamSummary,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub can_edit: bool,
    pub can_delete: bool,
    /// Statuses the current user may move this ticket to (empty if they can't edit it).
    pub allowed_statuses: Vec<Status>,
}

pub const TITLE_MAX: usize = 150;
pub const DESCRIPTION_MAX: usize = 5000;

/// Body of POST /tickets. Creator, team, status (Open) and dates are set by the server.
/// `deny_unknown_fields`: a typo like `"titel"` is a 400, not silently ignored.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateTicketInput {
    pub title: String,
    pub description: String,
    pub priority: Priority,
    pub service: Service,
}

/// Body of PATCH /tickets/:id. Only the fields present are changed.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateTicketInput {
    pub title: Option<String>,
    pub description: Option<String>,
    pub priority: Option<Priority>,
    pub service: Option<Service>,
    pub status: Option<Status>,
}

impl UpdateTicketInput {
    pub fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.description.is_none()
            && self.priority.is_none()
            && self.service.is_none()
            && self.status.is_none()
    }
}

#[derive(Debug, Serialize)]
pub struct TeamDto {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub admin: UserSummary,
    pub member_count: usize,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub can_manage: bool,
}

#[derive(Debug, Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub page: u64,
    pub page_size: u64,
    pub total: u64,
}

/// Query string of GET /tickets. Every field is optional.
#[derive(Debug, Default, Deserialize)]
pub struct TicketListQuery {
    pub q: Option<String>,
    pub status: Option<Status>,
    pub priority: Option<Priority>,
    pub service: Option<Service>,
    pub creator_id: Option<Uuid>,
    /// `mine=true` is a shortcut for `creator_id=<current user>`.
    pub mine: Option<bool>,
    pub sort: Option<SortField>,
    pub order: Option<SortOrder>,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct CountItem<K: Serialize> {
    pub key: K,
    pub count: u64,
}

#[derive(Debug, Serialize)]
pub struct TeamCount {
    pub team_id: Uuid,
    pub team_name: String,
    pub count: u64,
}

#[derive(Debug, Serialize)]
pub struct AgentActivity {
    pub user_id: Uuid,
    pub full_name: String,
    pub team_name: String,
    pub tickets_created: u64,
}

#[derive(Debug, Serialize)]
pub struct StatusCounts {
    pub open: u64,
    pub in_progress: u64,
    pub done: u64,
}

#[derive(Debug, Serialize)]
pub struct DashboardStats {
    pub total: u64,
    pub by_status: StatusCounts,
    pub by_priority: Vec<CountItem<Priority>>,
    pub by_service: Vec<CountItem<Service>>,
    pub by_team: Vec<TeamCount>,
    pub agent_activity: Vec<AgentActivity>,
    pub created_by_month: Vec<CountItem<String>>,
}
