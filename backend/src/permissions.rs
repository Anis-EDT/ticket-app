//! Every permission rule of the app lives here, as plain functions.
//! See docs/decisions.md for the matrix these implement.
//!
//! Keeping them pure (no I/O, no async) makes them trivial to unit test.

use uuid::Uuid;

use crate::models::{Role, Ticket, User};

/// Any member of a team can read all of that team's tickets.
pub fn can_read_ticket(user: &User, ticket: &Ticket) -> bool {
    ticket.team_id == user.team_id
}

/// Agents edit their own tickets; an admin edits any ticket of their team.
/// (Temporary: step 5 of the auth work opens every ticket to every logged-in user.)
pub fn can_edit_ticket(user: &User, ticket: &Ticket) -> bool {
    can_read_ticket(user, ticket) && (ticket.creator_id == user.id || user.role == Role::Admin)
}

/// Same rule as editing (decision D4).
pub fn can_delete_ticket(user: &User, ticket: &Ticket) -> bool {
    can_edit_ticket(user, ticket)
}

/// A user only sees their own team (info + members).
pub fn can_view_team(user: &User, team_id: Uuid) -> bool {
    user.team_id == team_id
}

/// Only an admin of a team manages it (used from phase 2, exposed to the UI now).
pub fn can_manage_team(user: &User, team_id: Uuid) -> bool {
    user.team_id == team_id && user.role == Role::Admin
}

/// User management (/users routes) is for admins only.
pub fn can_manage_users(user: &User) -> bool {
    user.role == Role::Admin
}

/// A user with a temporary password may only see who they are and change it.
pub fn must_change_password_first(user: &User) -> bool {
    user.must_change_password
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Priority, Service, Status};
    use chrono::Utc;

    fn user(team: u128, id: u128, role: Role) -> User {
        User {
            id: Uuid::from_u128(id),
            team_id: Uuid::from_u128(team),
            first_name: "A".into(),
            last_name: "B".into(),
            email: "a@b.c".into(),
            business_role: "RH".into(),
            role,
            password_hash: String::new(),
            must_change_password: false,
            is_active: true,
            created_at: Utc::now(),
            updated_at: Utc::now(),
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
        let agent = user(1, 10, Role::Agent);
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
        let agent = user(1, 10, Role::Agent);
        let admin = user(1, 1, Role::Admin);
        let other = ticket(2, 20);
        assert!(!can_read_ticket(&agent, &other));
        assert!(!can_read_ticket(&admin, &other));
        assert!(!can_edit_ticket(&admin, &other));
    }

    #[test]
    fn team_admin_edits_any_ticket_of_own_team() {
        let admin = user(1, 1, Role::Admin);
        assert!(can_edit_ticket(&admin, &ticket(1, 11)));
        assert!(can_delete_ticket(&admin, &ticket(1, 11)));
    }

    #[test]
    fn team_visibility_and_management() {
        let agent = user(1, 10, Role::Agent);
        let admin = user(1, 1, Role::Admin);
        assert!(can_view_team(&agent, Uuid::from_u128(1)));
        assert!(!can_view_team(&agent, Uuid::from_u128(2)));
        assert!(!can_manage_team(&agent, Uuid::from_u128(1)));
        assert!(can_manage_team(&admin, Uuid::from_u128(1)));
        assert!(!can_manage_team(&admin, Uuid::from_u128(2)));
    }

    #[test]
    fn only_admins_manage_users() {
        assert!(can_manage_users(&user(1, 1, Role::Admin)));
        assert!(!can_manage_users(&user(1, 10, Role::Agent)));
    }

    #[test]
    fn temporary_password_blocks_until_changed() {
        let mut u = user(1, 10, Role::Agent);
        assert!(!must_change_password_first(&u));
        u.must_change_password = true;
        assert!(must_change_password_first(&u));
    }
}
