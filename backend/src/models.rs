//! Domain model. These structs mirror the stored documents (JSON fixtures today,
//! MongoDB collections later). They are NOT what the API returns: see `dto.rs`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Ticket status. Deriving `PartialOrd, Ord` uses declaration order,
/// which gives us a natural sort Open < InProgress < Done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Status {
    Open,
    InProgress,
    Done,
}

impl Status {
    /// Ticket lifecycle (decision D1 in docs/decisions.md):
    /// Open -> InProgress -> Done, with InProgress -> Open and Done -> InProgress (reopen).
    /// No direct Open -> Done. Staying on the same status is always allowed.
    pub fn can_transition_to(self, next: Status) -> bool {
        use Status::*;
        // `matches!` checks a value against patterns; `|` means "or".
        self == next
            || matches!(
                (self, next),
                (Open, InProgress) | (InProgress, Open) | (InProgress, Done) | (Done, InProgress)
            )
    }

    /// French label, for error messages shown to users.
    pub fn label_fr(self) -> &'static str {
        match self {
            Status::Open => "Ouvert",
            Status::InProgress => "En cours",
            Status::Done => "Terminé",
        }
    }

    /// Statuses reachable in one step from this one (excluding itself).
    pub fn next_statuses(self) -> Vec<Status> {
        [Status::Open, Status::InProgress, Status::Done]
            .into_iter()
            .filter(|s| *s != self && self.can_transition_to(*s))
            .collect()
    }
}

/// Same trick: declaration order = severity order, so sorting by priority just works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Priority {
    Low,
    Normal,
    High,
    Critical,
}

/// Department that will handle the ticket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Service {
    #[serde(rename = "ADV")]
    Adv,
    #[serde(rename = "ADP")]
    Adp,
}

/// Application role: decides permissions. Distinct from the business role (free text).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppRole {
    TeamAdmin,
    Agent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Team {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub admin_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: Uuid,
    pub team_id: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    /// "Rôle métier" (RH, Ingénieur d'affaires...). Free text on purpose: it doesn't drive permissions.
    pub business_role: String,
    pub app_role: AppRole,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

impl User {
    pub fn full_name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ticket {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub status: Status,
    pub priority: Priority,
    pub service: Service,
    pub creator_id: Uuid,
    /// Team of the creator at creation time. Stored on the ticket so team-scoped
    /// queries don't need a join (cheap in Mongo, and stable if a user changes team).
    pub team_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Soft delete marker. `Some(_)` = deleted, never returned by normal reads.
    pub deleted_at: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::Status::*;

    #[test]
    fn lifecycle_transitions() {
        assert!(Open.can_transition_to(InProgress));
        assert!(InProgress.can_transition_to(Done));
        assert!(InProgress.can_transition_to(Open));
        assert!(Done.can_transition_to(InProgress));
        assert!(Open.can_transition_to(Open));
        assert!(!Open.can_transition_to(Done));
        assert!(!Done.can_transition_to(Open));
        assert_eq!(Open.next_statuses(), vec![InProgress]);
        assert_eq!(InProgress.next_statuses(), vec![Open, Done]);
        assert_eq!(Done.next_statuses(), vec![InProgress]);
    }
}
