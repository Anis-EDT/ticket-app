use uuid::Uuid;

use crate::{
    dto::{TeamDto, UserDto, UserSummary},
    error::AppError,
    models::{Team, User},
    permissions,
    state::AppState,
};

async fn visible_team(state: &AppState, me: &User, id: Uuid) -> Result<Team, AppError> {
    if !permissions::can_view_team(me, id) {
        return Err(AppError::NotFound);
    }
    state.teams.find_by_id(id).await?.ok_or(AppError::NotFound)
}

pub async fn get(state: &AppState, me: &User, id: Uuid) -> Result<TeamDto, AppError> {
    let team = visible_team(state, me, id).await?;
    let members = state.users.list_by_team(team.id).await?;
    let admin_name = members
        .iter()
        .find(|u| u.id == team.admin_id)
        .map(User::full_name)
        .unwrap_or_default();

    Ok(TeamDto {
        id: team.id,
        name: team.name.clone(),
        description: team.description.clone(),
        admin: UserSummary {
            id: team.admin_id,
            full_name: admin_name,
        },
        member_count: members.len(),
        created_at: team.created_at,
        updated_at: team.updated_at,
        can_manage: permissions::can_manage_team(me, team.id),
    })
}

/// Members sorted: Team Admin first, then by last name. Deactivated users are
/// included (flagged `is_active: false`) so the admin can see them.
pub async fn members(state: &AppState, me: &User, id: Uuid) -> Result<Vec<UserDto>, AppError> {
    let team = visible_team(state, me, id).await?;
    let mut members = state.users.list_by_team(team.id).await?;
    members.sort_by_key(|u| (u.id != team.admin_id, u.last_name.clone()));
    Ok(members.iter().map(|u| UserDto::new(u, &team)).collect())
}
