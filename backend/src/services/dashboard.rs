//! Dashboard stats: identical for every user (spec 6.5), aggregated only,
//! never any ticket content.

use std::collections::HashMap;

use crate::{
    dto::{AgentActivity, CountItem, DashboardStats, StatusCounts, TeamCount},
    error::AppError,
    models::Status,
    state::AppState,
};

pub async fn stats(state: &AppState) -> Result<DashboardStats, AppError> {
    let raw = state.tickets.stats().await?;
    let teams: HashMap<_, _> = state
        .teams
        .list_all()
        .await?
        .into_iter()
        .map(|t| (t.id, t.name))
        .collect();
    let users: HashMap<_, _> = state
        .users
        .list_all()
        .await?
        .into_iter()
        .map(|u| (u.id, u))
        .collect();

    let count_status = |s: Status| {
        raw.by_status
            .iter()
            .find(|(k, _)| *k == s)
            .map_or(0, |(_, c)| *c)
    };

    // Every team appears, even with 0 tickets.
    let mut by_team: Vec<TeamCount> = teams
        .iter()
        .map(|(id, name)| TeamCount {
            team_id: *id,
            team_name: name.clone(),
            count: raw
                .by_team
                .iter()
                .find(|(k, _)| k == id)
                .map_or(0, |(_, c)| *c),
        })
        .collect();
    by_team.sort_by(|a, b| b.count.cmp(&a.count).then(a.team_name.cmp(&b.team_name)));

    let mut agent_activity: Vec<AgentActivity> = raw
        .by_creator
        .iter()
        .filter_map(|(id, count)| {
            let u = users.get(id)?;
            Some(AgentActivity {
                user_id: *id,
                full_name: u.full_name(),
                team_name: teams.get(&u.team_id).cloned().unwrap_or_default(),
                tickets_created: *count,
            })
        })
        .collect();
    agent_activity.sort_by(|a, b| {
        b.tickets_created
            .cmp(&a.tickets_created)
            .then(a.full_name.cmp(&b.full_name))
    });

    Ok(DashboardStats {
        total: raw.total,
        by_status: StatusCounts {
            open: count_status(Status::Open),
            in_progress: count_status(Status::InProgress),
            done: count_status(Status::Done),
        },
        by_priority: raw
            .by_priority
            .into_iter()
            .map(|(key, count)| CountItem { key, count })
            .collect(),
        by_service: raw
            .by_service
            .into_iter()
            .map(|(key, count)| CountItem { key, count })
            .collect(),
        by_team,
        agent_activity,
        created_by_month: raw
            .created_by_month
            .into_iter()
            .map(|(key, count)| CountItem { key, count })
            .collect(),
    })
}
