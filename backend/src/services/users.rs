use std::collections::HashMap;

use crate::{
    dto::{MeDto, MePermissions, UserDto},
    error::AppError,
    models::User,
    permissions,
    state::AppState,
};

pub async fn me(state: &AppState, me: &User) -> Result<MeDto, AppError> {
    let team = state
        .teams
        .find_by_id(me.team_id)
        .await?
        .ok_or_else(|| AppError::Internal(format!("team {} missing", me.team_id)))?;
    Ok(MeDto {
        user: UserDto::new(me, &team),
        permissions: MePermissions {
            can_manage_team: permissions::can_manage_team(me, me.team_id),
        },
    })
}

/// DEV ONLY: lists every user for the front-end user switcher. Removed with real auth.
pub async fn list_for_dev(state: &AppState) -> Result<Vec<UserDto>, AppError> {
    let teams: HashMap<_, _> = state
        .teams
        .list_all()
        .await?
        .into_iter()
        .map(|t| (t.id, t))
        .collect();
    let mut users = state.users.list_all().await?;
    users.sort_by(|a, b| {
        let ta = teams.get(&a.team_id).map(|t| t.name.as_str());
        let tb = teams.get(&b.team_id).map(|t| t.name.as_str());
        ta.cmp(&tb).then(a.last_name.cmp(&b.last_name))
    });
    Ok(users
        .iter()
        .filter_map(|u| teams.get(&u.team_id).map(|t| UserDto::new(u, t)))
        .collect())
}
