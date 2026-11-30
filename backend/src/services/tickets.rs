use std::collections::HashMap;

use chrono::Utc;
use uuid::Uuid;

use crate::{
    dto::{
        CreateTicketInput, Page, TeamSummary, TicketDto, TicketListQuery, UpdateTicketInput,
        UserSummary, DESCRIPTION_MAX, TITLE_MAX,
    },
    error::AppError,
    models::{Status, Team, Ticket, User},
    permissions,
    repo::{PageRequest, TicketFilter},
    state::AppState,
};

pub const DEFAULT_PAGE_SIZE: u64 = 20;
pub const MAX_PAGE_SIZE: u64 = 100;

/// GET /tickets: always scoped to the current user's team, whatever the query says.
pub async fn list(
    state: &AppState,
    me: &User,
    query: TicketListQuery,
) -> Result<Page<TicketDto>, AppError> {
    let page = query.page.unwrap_or(1);
    let page_size = query.page_size.unwrap_or(DEFAULT_PAGE_SIZE);
    if page == 0 {
        return Err(AppError::BadRequest("page doit être ≥ 1".into()));
    }
    if page_size == 0 || page_size > MAX_PAGE_SIZE {
        return Err(AppError::BadRequest(format!(
            "page_size doit être entre 1 et {MAX_PAGE_SIZE}"
        )));
    }

    let creator_id = if query.mine == Some(true) {
        Some(me.id)
    } else {
        query.creator_id
    };

    let filter = TicketFilter {
        team_id: Some(me.team_id), // the scoping rule, enforced server-side
        q: query.q,
        status: query.status,
        priority: query.priority,
        service: query.service,
        creator_id,
        sort: query.sort.unwrap_or_default(),
        order: query.order.unwrap_or_default(),
    };

    let (tickets, total) = state
        .tickets
        .search(&filter, PageRequest { page, page_size })
        .await?;

    Ok(Page {
        items: to_dtos(state, me, &tickets).await?,
        page,
        page_size,
        total,
    })
}

/// GET /tickets/:id. A ticket from another team answers 404, not 403, so we don't
/// reveal that the id exists.
pub async fn get(state: &AppState, me: &User, id: Uuid) -> Result<TicketDto, AppError> {
    let ticket = load_visible(state, me, id).await?;

    single_dto(state, me, ticket).await
}

/// Enriches tickets with creator/team names and per-ticket permission flags.
/// Fetches all referenced users in one call instead of one call per ticket (N+1).
async fn to_dtos(
    state: &AppState,
    me: &User,
    tickets: &[Ticket],
) -> Result<Vec<TicketDto>, AppError> {
    let creator_ids: Vec<Uuid> = tickets.iter().map(|t| t.creator_id).collect();
    let users: HashMap<Uuid, User> = state
        .users
        .find_by_ids(&creator_ids)
        .await?
        .into_iter()
        .map(|u| (u.id, u))
        .collect();
    let teams: HashMap<Uuid, Team> = state
        .teams
        .list_all()
        .await?
        .into_iter()
        .map(|t| (t.id, t))
        .collect();

    Ok(tickets
        .iter()
        .map(|t| TicketDto {
            id: t.id,
            title: t.title.clone(),
            description: t.description.clone(),
            status: t.status,
            priority: t.priority,
            service: t.service,
            creator: UserSummary {
                id: t.creator_id,
                full_name: users
                    .get(&t.creator_id)
                    .map(User::full_name)
                    .unwrap_or_else(|| "Utilisateur supprimé".into()),
            },
            team: TeamSummary {
                id: t.team_id,
                name: teams
                    .get(&t.team_id)
                    .map(|team| team.name.clone())
                    .unwrap_or_default(),
            },
            created_at: t.created_at,
            updated_at: t.updated_at,
            can_edit: permissions::can_edit_ticket(me, t),
            can_delete: permissions::can_delete_ticket(me, t),
            allowed_statuses: if permissions::can_edit_ticket(me, t) {
                t.status.next_statuses()
            } else {
                Vec::new()
            },
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Writes
// ---------------------------------------------------------------------------

/// Trims and checks a text field. Returns the cleaned value.
fn clean_text(field: &str, value: &str, max: usize) -> Result<String, AppError> {
    let v = value.trim();
    if v.is_empty() {
        return Err(AppError::BadRequest(format!("{field} est obligatoire")));
    }
    // `.chars().count()` counts characters; `.len()` would count UTF-8 bytes ("é" = 2).
    if v.chars().count() > max {
        return Err(AppError::BadRequest(format!(
            "{field} ne doit pas dépasser {max} caractères"
        )));
    }
    Ok(v.to_owned())
}

/// POST /tickets: any active user can create a ticket for their own team.
pub async fn create(
    state: &AppState,
    me: &User,
    input: CreateTicketInput,
) -> Result<TicketDto, AppError> {
    let now = Utc::now();
    let ticket = Ticket {
        id: Uuid::new_v4(),
        title: clean_text("Le titre", &input.title, TITLE_MAX)?,
        description: clean_text("La description", &input.description, DESCRIPTION_MAX)?,
        status: Status::Open,
        priority: input.priority,
        service: input.service,
        creator_id: me.id,
        team_id: me.team_id,
        created_at: now,
        updated_at: now,
        deleted_at: None,
    };
    state.tickets.insert(&ticket).await?;
    single_dto(state, me, ticket).await
}

/// Loads a ticket the user can see, else 404 (same rule as GET).
async fn load_visible(state: &AppState, me: &User, id: Uuid) -> Result<Ticket, AppError> {
    state
        .tickets
        .find_by_id(id)
        .await?
        .filter(|t| permissions::can_read_ticket(me, t))
        .ok_or(AppError::NotFound)
}

/// PATCH /tickets/:id: creator or Team Admin; status changes follow the lifecycle (D1/D2).
pub async fn update(
    state: &AppState,
    me: &User,
    id: Uuid,
    input: UpdateTicketInput,
) -> Result<TicketDto, AppError> {
    if input.is_empty() {
        return Err(AppError::BadRequest("aucun champ à modifier".into()));
    }
    // `mut` because we modify our copy before saving it.
    let mut ticket = load_visible(state, me, id).await?;
    if !permissions::can_edit_ticket(me, &ticket) {
        return Err(AppError::Forbidden(
            "seuls le créateur du ticket et l'admin d'équipe peuvent le modifier".into(),
        ));
    }

    if let Some(next) = input.status {
        if !ticket.status.can_transition_to(next) {
            return Err(AppError::Conflict(format!(
                "passage de « {} » à « {} » non autorisé",
                ticket.status.label_fr(),
                next.label_fr()
            )));
        }
        ticket.status = next;
    }
    if let Some(title) = &input.title {
        ticket.title = clean_text("Le titre", title, TITLE_MAX)?;
    }
    if let Some(description) = &input.description {
        ticket.description = clean_text("La description", description, DESCRIPTION_MAX)?;
    }
    if let Some(priority) = input.priority {
        ticket.priority = priority;
    }
    if let Some(service) = input.service {
        ticket.service = service;
    }
    ticket.updated_at = Utc::now();

    if !state.tickets.update(&ticket).await? {
        return Err(AppError::NotFound); // deleted between our read and our write
    }
    single_dto(state, me, ticket).await
}

/// DELETE /tickets/:id: soft delete, same rights as editing (D4).
pub async fn delete(state: &AppState, me: &User, id: Uuid) -> Result<(), AppError> {
    let mut ticket = load_visible(state, me, id).await?;
    if !permissions::can_delete_ticket(me, &ticket) {
        return Err(AppError::Forbidden(
            "seuls le créateur du ticket et l'admin d'équipe peuvent le supprimer".into(),
        ));
    }
    let now = Utc::now();
    ticket.deleted_at = Some(now);
    ticket.updated_at = now;
    if !state.tickets.update(&ticket).await? {
        return Err(AppError::NotFound);
    }
    Ok(())
}

/// Builds the DTO for one ticket. `pop()` takes the single element out of the Vec by value.
async fn single_dto(state: &AppState, me: &User, ticket: Ticket) -> Result<TicketDto, AppError> {
    to_dtos(state, me, std::slice::from_ref(&ticket))
        .await?
        .pop()
        .ok_or_else(|| AppError::Internal("ticket dto missing".into()))
}
