//! Every permission rule of the app lives here, as plain functions.
//! See docs/decisions.md for the matrix these implement.
//!
//! Keeping them pure (no I/O, no async) makes them trivial to unit test.

use uuid::Uuid;

use crate::models::{AppRole, Ticket, User};

/// Any member of a team can read all of that team's tickets.
pub fn can_read_ticket(user: &User, ticket: &Ticket) -> bool {
    ticket.team_id == user.team_id
}

/// Agents edit their own tickets; a Team Admin edits any ticket of their team.
pub fn can_edit_ticket(user: &User, ticket: &Ticket) -> bool {
    can_read_ticket(user, ticket)
        && (ticket.creator_id == user.id || user.app_role == AppRole::TeamAdmin)
}

/// Same rule as editing (decision D4).
pub fn can_delete_ticket(user: &User, ticket: &Ticket) -> bool {
    can_edit_ticket(user, ticket)
}

/// A user only sees their own team (info + members).
pub fn can_view_team(user: &User, team_id: Uuid) -> bool {
    user.team_id == team_id
}

/// Only the Team Admin of a team manages it (used from phase 2, exposed to the UI now).
pub fn can_manage_team(user: &User, team_id: Uuid) -> bool {
    user.team_id == team_id && user.app_role == AppRole::TeamAdmin
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Priority, Service, Status};
    use chrono::Utc;

    fn user(team: u128, id: u128, role: AppRole) -> User {
        User {
            id: Uuid::from_u128(id),
            team_id: Uuid::from_u128(team),
            first_name: "A".into(),
            last_name: "B".into(),
            email: "a@b.c".into(),
            business_role: "RH".into(),
            app_role: role,
            is_active: true,
            created_at: Utc::now(),
            deleted_at: None,
        }
    }

    fn ticket(team: u128, creator: u128) -> Ticket {
        Ticket {
            id: Uuid::from_u128(999),
            title: "t".into(),
            description: "d".into(),
            status: Status::Open,
            priority: Priority::Normal,
            service: Service::Adv,
            creator_id: Uuid::from_u128(creator),
            team_id: Uuid::from_u128(team),
            created_at: Utc::now(),
            updated_at: Utc::now(),
            deleted_at: None,
        }
    }

    #[test]
    fn agent_reads_team_tickets_but_edits_only_own() {
        let agent = user(1, 10, AppRole::Agent);
        let own = ticket(1, 10);
        let colleague = ticket(1, 11);
        assert!(can_read_ticket(&agent, &own));
        assert!(can_read_ticket(&agent, &colleague));
        assert!(can_edit_ticket(&agent, &own));
        assert!(!can_edit_ticket(&agent, &colleague));
        assert!(can_delete_ticket(&agent, &own));
        assert!(!can_delete_ticket(&agent, &colleague));
    }

    #[test]
    fn nobody_reads_other_teams_tickets() {
        let agent = user(1, 10, AppRole::Agent);
        let admin = user(1, 1, AppRole::TeamAdmin);
        let other = ticket(2, 20);
        assert!(!can_read_ticket(&agent, &other));
        assert!(!can_read_ticket(&admin, &other));
        assert!(!can_edit_ticket(&admin, &other));
    }

    #[test]
    fn team_admin_edits_any_ticket_of_own_team() {
        let admin = user(1, 1, AppRole::TeamAdmin);
        assert!(can_edit_ticket(&admin, &ticket(1, 11)));
        assert!(can_delete_ticket(&admin, &ticket(1, 11)));
    }

    #[test]
    fn team_visibility_and_management() {
        let agent = user(1, 10, AppRole::Agent);
        let admin = user(1, 1, AppRole::TeamAdmin);
        assert!(can_view_team(&agent, Uuid::from_u128(1)));
        assert!(!can_view_team(&agent, Uuid::from_u128(2)));
        assert!(!can_manage_team(&agent, Uuid::from_u128(1)));
        assert!(can_manage_team(&admin, Uuid::from_u128(1)));
        assert!(!can_manage_team(&admin, Uuid::from_u128(2)));
    }
}
