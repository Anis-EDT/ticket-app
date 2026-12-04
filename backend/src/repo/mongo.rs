//! MongoDB implementation of the repository traits.
//!
//! Storage format (one collection per entity: `teams`, `users`, `tickets`):
//! - ids are stored as UUID **strings** in `_id` (readable in Compass/mongosh, easy to query)
//! - dates are stored as real BSON dates (sortable, usable in aggregations)
//! - enums are stored as strings ("Open", "ADV"...)
//! - tickets also store `priority_rank` / `status_rank` (numbers), because sorting the
//!   strings "Critical" < "High" < "Low" < "Normal" alphabetically would be wrong.
//!
//! Rust notes:
//! - The `*Doc` structs below are the exact shape stored in Mongo. Converting between them
//!   and the domain models keeps Mongo details (`_id`, `bson::DateTime`) out of the rest
//!   of the code.
//! - `TryFrom` is used for Doc -> model because parsing a UUID string can fail;
//!   `From` is used for model -> Doc because that direction can't fail.
//! - `Collection<T>` is cheap to clone (it's an `Arc` inside), so storing it is fine.

use std::str::FromStr;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use futures_util::TryStreamExt;
use mongodb::{
    bson::{self, doc, Bson, Document},
    options::{ClientOptions, IndexOptions},
    Client, Collection, Database, IndexModel,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use uuid::Uuid;

use super::{
    PageRequest, RepoError, RepoResult, SortField, SortOrder, TeamRepo, TicketFilter, TicketRepo,
    TicketStatsRaw, UserRepo,
};
use crate::models::{Priority, Role, Service, Status, Team, Ticket, User};

pub const TEAMS: &str = "teams";
pub const USERS: &str = "users";
pub const TICKETS: &str = "tickets";

// ---------------------------------------------------------------------------
// Errors and small conversion helpers
// ---------------------------------------------------------------------------

impl From<mongodb::error::Error> for RepoError {
    fn from(err: mongodb::error::Error) -> Self {
        RepoError::Backend(err.to_string())
    }
}

/// Like the `From` impl above, but recognizes a unique-index violation (server error
/// code 11000) and returns `RepoError::Duplicate` so the API can answer 409.
///
/// Rust note: `err.kind` is a `Box<ErrorKind>`; `.as_ref()` borrows what's inside the box
/// so we can pattern-match on it without moving it out.
fn write_error(err: mongodb::error::Error) -> RepoError {
    use mongodb::error::{ErrorKind, WriteFailure};
    if let ErrorKind::Write(WriteFailure::WriteError(e)) = err.kind.as_ref() {
        if e.code == 11000 {
            return RepoError::Duplicate;
        }
    }
    err.into()
}

fn parse_id(raw: &str) -> Result<Uuid, RepoError> {
    Uuid::from_str(raw).map_err(|e| RepoError::Backend(format!("invalid uuid '{raw}' in db: {e}")))
}

fn to_bson_date(dt: DateTime<Utc>) -> bson::DateTime {
    bson::DateTime::from_millis(dt.timestamp_millis())
}

fn from_bson_date(dt: bson::DateTime) -> Result<DateTime<Utc>, RepoError> {
    DateTime::from_timestamp_millis(dt.timestamp_millis())
        .ok_or_else(|| RepoError::Backend("date out of range in db".into()))
}

/// Serializes an enum (or any serde value) to the BSON value stored in Mongo,
/// e.g. `Status::Open` -> `"Open"`. Used to build filters.
fn enum_bson<T: Serialize>(value: &T) -> Result<Bson, RepoError> {
    bson::to_bson(value).map_err(|e| RepoError::Backend(e.to_string()))
}

/// Reads a whole cursor into a Vec. `try_collect` stops at the first error.
async fn collect<T>(cursor: mongodb::Cursor<T>) -> RepoResult<Vec<T>>
where
    T: DeserializeOwned + Send + Sync + Unpin,
{
    Ok(cursor.try_collect().await?)
}

// ---------------------------------------------------------------------------
// Stored document shapes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamDoc {
    #[serde(rename = "_id")]
    pub id: String,
    pub name: String,
    pub description: String,
    pub admin_id: String,
    pub created_at: bson::DateTime,
    pub updated_at: bson::DateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserDoc {
    #[serde(rename = "_id")]
    pub id: String,
    pub team_id: String,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub business_role: String,
    pub role: Role,
    pub password_hash: String,
    pub must_change_password: bool,
    pub is_active: bool,
    pub created_at: bson::DateTime,
    pub updated_at: bson::DateTime,
    pub deleted_at: Option<bson::DateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TicketDoc {
    #[serde(rename = "_id")]
    pub id: String,
    pub title: String,
    pub description: String,
    pub status: Status,
    pub status_rank: i32,
    pub priority: Priority,
    pub priority_rank: i32,
    pub service: Service,
    pub creator_id: String,
    pub team_id: String,
    pub created_at: bson::DateTime,
    pub updated_at: bson::DateTime,
    pub deleted_at: Option<bson::DateTime>,
}

impl From<&Team> for TeamDoc {
    fn from(t: &Team) -> Self {
        Self {
            id: t.id.to_string(),
            name: t.name.clone(),
            description: t.description.clone(),
            admin_id: t.admin_id.to_string(),
            created_at: to_bson_date(t.created_at),
            updated_at: to_bson_date(t.updated_at),
        }
    }
}

impl TryFrom<TeamDoc> for Team {
    type Error = RepoError;
    fn try_from(d: TeamDoc) -> Result<Self, RepoError> {
        Ok(Team {
            id: parse_id(&d.id)?,
            name: d.name,
            description: d.description,
            admin_id: parse_id(&d.admin_id)?,
            created_at: from_bson_date(d.created_at)?,
            updated_at: from_bson_date(d.updated_at)?,
        })
    }
}

impl From<&User> for UserDoc {
    fn from(u: &User) -> Self {
        Self {
            id: u.id.to_string(),
            team_id: u.team_id.to_string(),
            first_name: u.first_name.clone(),
            last_name: u.last_name.clone(),
            email: u.email.clone(),
            business_role: u.business_role.clone(),
            role: u.role,
            password_hash: u.password_hash.clone(),
            must_change_password: u.must_change_password,
            is_active: u.is_active,
            created_at: to_bson_date(u.created_at),
            updated_at: to_bson_date(u.updated_at),
            deleted_at: u.deleted_at.map(to_bson_date),
        }
    }
}

impl TryFrom<UserDoc> for User {
    type Error = RepoError;
    fn try_from(d: UserDoc) -> Result<Self, RepoError> {
        Ok(User {
            id: parse_id(&d.id)?,
            team_id: parse_id(&d.team_id)?,
            first_name: d.first_name,
            last_name: d.last_name,
            email: d.email,
            business_role: d.business_role,
            role: d.role,
            password_hash: d.password_hash,
            must_change_password: d.must_change_password,
            is_active: d.is_active,
            created_at: from_bson_date(d.created_at)?,
            updated_at: from_bson_date(d.updated_at)?,
            deleted_at: d.deleted_at.map(from_bson_date).transpose()?,
        })
    }
}

impl From<&Ticket> for TicketDoc {
    fn from(t: &Ticket) -> Self {
        Self {
            id: t.id.to_string(),
            title: t.title.clone(),
            description: t.description.clone(),
            status: t.status,
            // `as i32` on a fieldless enum gives its position: Open=0, InProgress=1, Done=2.
            status_rank: t.status as i32,
            priority: t.priority,
            priority_rank: t.priority as i32,
            service: t.service,
            creator_id: t.creator_id.to_string(),
            team_id: t.team_id.to_string(),
            created_at: to_bson_date(t.created_at),
            updated_at: to_bson_date(t.updated_at),
            deleted_at: t.deleted_at.map(to_bson_date),
        }
    }
}

impl TryFrom<TicketDoc> for Ticket {
    type Error = RepoError;
    fn try_from(d: TicketDoc) -> Result<Self, RepoError> {
        Ok(Ticket {
            id: parse_id(&d.id)?,
            title: d.title,
            description: d.description,
            status: d.status,
            priority: d.priority,
            service: d.service,
            creator_id: parse_id(&d.creator_id)?,
            team_id: parse_id(&d.team_id)?,
            created_at: from_bson_date(d.created_at)?,
            updated_at: from_bson_date(d.updated_at)?,
            deleted_at: d.deleted_at.map(from_bson_date).transpose()?,
        })
    }
}

/// Converts a Vec of docs into models, failing on the first invalid one.
fn convert_all<D, M>(docs: Vec<D>) -> RepoResult<Vec<M>>
where
    M: TryFrom<D, Error = RepoError>,
{
    docs.into_iter().map(M::try_from).collect()
}

// ---------------------------------------------------------------------------
// Connection
// ---------------------------------------------------------------------------

/// `{ deleted_at: null }` matches documents where the field is null OR missing.
fn alive() -> Document {
    doc! { "deleted_at": Bson::Null }
}

pub async fn connect(uri: &str, db_name: &str) -> RepoResult<Database> {
    let mut options = ClientOptions::parse(uri).await?;
    // Default is 30 s: too long to wait when the server simply isn't running.
    options.server_selection_timeout = Some(std::time::Duration::from_secs(5));
    options.app_name = Some("ticket-api".into());
    let client = Client::with_options(options)?;
    let db = client.database(db_name);
    // Fail fast at startup if Mongo is unreachable or credentials are wrong,
    // instead of failing on the first HTTP request.
    db.run_command(doc! { "ping": 1 }).await?;
    Ok(db)
}

/// Indexes matching the queries below. Safe to run repeatedly (Mongo ignores
/// an index that already exists with the same definition).
pub async fn ensure_indexes(db: &Database) -> RepoResult<()> {
    db.collection::<Document>(USERS)
        .create_index(
            IndexModel::builder()
                .keys(doc! { "email": 1 })
                .options(IndexOptions::builder().unique(true).build())
                .build(),
        )
        .await?;
    db.collection::<Document>(USERS)
        .create_index(IndexModel::builder().keys(doc! { "team_id": 1 }).build())
        .await?;
    db.collection::<Document>(TICKETS)
        .create_index(
            IndexModel::builder()
                .keys(doc! { "team_id": 1, "deleted_at": 1, "created_at": -1 })
                .build(),
        )
        .await?;
    db.collection::<Document>(TICKETS)
        .create_index(IndexModel::builder().keys(doc! { "creator_id": 1 }).build())
        .await?;
    Ok(())
}

pub struct MongoTeamRepo {
    coll: Collection<TeamDoc>,
}

pub struct MongoUserRepo {
    coll: Collection<UserDoc>,
}

pub struct MongoTicketRepo {
    coll: Collection<TicketDoc>,
}

pub fn repos(db: &Database) -> (MongoTeamRepo, MongoUserRepo, MongoTicketRepo) {
    (
        MongoTeamRepo {
            coll: db.collection(TEAMS),
        },
        MongoUserRepo {
            coll: db.collection(USERS),
        },
        MongoTicketRepo {
            coll: db.collection(TICKETS),
        },
    )
}

// ---------------------------------------------------------------------------
// Teams / users
// ---------------------------------------------------------------------------

#[async_trait]
impl TeamRepo for MongoTeamRepo {
    async fn find_by_id(&self, id: Uuid) -> RepoResult<Option<Team>> {
        let found = self.coll.find_one(doc! { "_id": id.to_string() }).await?;
        // Option<TeamDoc> -> Option<Result<Team>> -> Result<Option<Team>>
        found.map(Team::try_from).transpose()
    }

    async fn list_all(&self) -> RepoResult<Vec<Team>> {
        let cursor = self.coll.find(doc! {}).sort(doc! { "name": 1 }).await?;
        convert_all(collect(cursor).await?)
    }

    async fn insert(&self, team: &Team) -> RepoResult<()> {
        self.coll
            .insert_one(TeamDoc::from(team))
            .await
            .map_err(write_error)?;
        Ok(())
    }
}

#[async_trait]
impl UserRepo for MongoUserRepo {
    async fn find_by_id(&self, id: Uuid) -> RepoResult<Option<User>> {
        let mut filter = alive();
        filter.insert("_id", id.to_string());
        self.coll
            .find_one(filter)
            .await?
            .map(User::try_from)
            .transpose()
    }

    async fn find_by_ids(&self, ids: &[Uuid]) -> RepoResult<Vec<User>> {
        let ids: Vec<String> = ids.iter().map(Uuid::to_string).collect();
        let mut filter = alive();
        filter.insert("_id", doc! { "$in": ids });
        convert_all(collect(self.coll.find(filter).await?).await?)
    }

    async fn list_by_team(&self, team_id: Uuid) -> RepoResult<Vec<User>> {
        let mut filter = alive();
        filter.insert("team_id", team_id.to_string());
        convert_all(collect(self.coll.find(filter).await?).await?)
    }

    async fn list_all(&self) -> RepoResult<Vec<User>> {
        convert_all(collect(self.coll.find(alive()).await?).await?)
    }

    async fn find_by_email(&self, email: &str) -> RepoResult<Option<User>> {
        let mut filter = alive();
        filter.insert("email", email);
        self.coll
            .find_one(filter)
            .await?
            .map(User::try_from)
            .transpose()
    }

    async fn insert(&self, user: &User) -> RepoResult<()> {
        // The unique index on `email` does the duplicate check atomically.
        self.coll
            .insert_one(UserDoc::from(user))
            .await
            .map_err(write_error)?;
        Ok(())
    }

    async fn update(&self, user: &User) -> RepoResult<bool> {
        let result = self
            .coll
            .replace_one(doc! { "_id": user.id.to_string() }, UserDoc::from(user))
            .await
            .map_err(write_error)?;
        Ok(result.matched_count == 1)
    }
}

// ---------------------------------------------------------------------------
// Tickets
// ---------------------------------------------------------------------------

/// Escapes regex special characters so a search for "1+1" or "(urgent)" is literal.
fn escape_regex(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        if "\\^$.|?*+()[]{}/".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn ticket_filter(f: &TicketFilter) -> RepoResult<Document> {
    let mut filter = alive();
    if let Some(id) = f.team_id {
        filter.insert("team_id", id.to_string());
    }
    if let Some(s) = &f.status {
        filter.insert("status", enum_bson(s)?);
    }
    if let Some(p) = &f.priority {
        filter.insert("priority", enum_bson(p)?);
    }
    if let Some(s) = &f.service {
        filter.insert("service", enum_bson(s)?);
    }
    if let Some(id) = f.creator_id {
        filter.insert("creator_id", id.to_string());
    }
    if let Some(q) = f.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        let pattern = escape_regex(q);
        filter.insert(
            "$or",
            vec![
                doc! { "title": { "$regex": &pattern, "$options": "i" } },
                doc! { "description": { "$regex": &pattern, "$options": "i" } },
            ],
        );
    }
    Ok(filter)
}

fn ticket_sort(f: &TicketFilter) -> Document {
    let field = match f.sort {
        SortField::CreatedAt => "created_at",
        SortField::UpdatedAt => "updated_at",
        SortField::Priority => "priority_rank",
        SortField::Status => "status_rank",
        SortField::Title => "title",
    };
    let dir = match f.order {
        SortOrder::Asc => 1,
        SortOrder::Desc => -1,
    };
    // `_id` as tie-breaker keeps pagination stable, same as the in-memory repo.
    doc! { field: dir, "_id": dir }
}

/// Reads `[{ _id: <key>, n: <count> }, ...]` from one `$facet` branch.
fn read_counts<K>(
    facet: &Document,
    name: &str,
    parse: impl Fn(&Bson) -> RepoResult<K>,
) -> RepoResult<Vec<(K, u64)>> {
    let rows = facet
        .get_array(name)
        .map_err(|e| RepoError::Backend(format!("stats.{name}: {e}")))?;
    rows.iter()
        .map(|row| {
            let row = row
                .as_document()
                .ok_or_else(|| RepoError::Backend(format!("stats.{name}: not a document")))?;
            let key = parse(row.get("_id").unwrap_or(&Bson::Null))?;
            // $sum returns an int32 or int64 depending on size: accept both.
            let n = match row.get("n") {
                Some(Bson::Int32(n)) => *n as u64,
                Some(Bson::Int64(n)) => *n as u64,
                other => {
                    return Err(RepoError::Backend(format!(
                        "stats.{name}: bad count {other:?}"
                    )))
                }
            };
            Ok((key, n))
        })
        .collect()
}

fn parse_enum<T: DeserializeOwned>(b: &Bson) -> RepoResult<T> {
    bson::from_bson(b.clone()).map_err(|e| RepoError::Backend(e.to_string()))
}

fn parse_uuid(b: &Bson) -> RepoResult<Uuid> {
    b.as_str()
        .ok_or_else(|| RepoError::Backend("expected string id".into()))
        .and_then(parse_id)
}

fn parse_string(b: &Bson) -> RepoResult<String> {
    b.as_str()
        .map(str::to_owned)
        .ok_or_else(|| RepoError::Backend("expected string".into()))
}

/// Sorts by key, so the output order matches the in-memory repo (enum order, then ids/months).
fn sorted<K: Ord>(mut v: Vec<(K, u64)>) -> Vec<(K, u64)> {
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

#[async_trait]
impl TicketRepo for MongoTicketRepo {
    async fn find_by_id(&self, id: Uuid) -> RepoResult<Option<Ticket>> {
        let mut filter = alive();
        filter.insert("_id", id.to_string());
        self.coll
            .find_one(filter)
            .await?
            .map(Ticket::try_from)
            .transpose()
    }

    async fn search(
        &self,
        filter: &TicketFilter,
        page: PageRequest,
    ) -> RepoResult<(Vec<Ticket>, u64)> {
        let query = ticket_filter(filter)?;
        // Two round-trips (count + page). Fine at this scale; a $facet could merge them.
        let total = self.coll.count_documents(query.clone()).await?;
        let cursor = self
            .coll
            .find(query)
            .sort(ticket_sort(filter))
            .skip((page.page - 1) * page.page_size)
            .limit(page.page_size as i64)
            .await?;
        Ok((convert_all(collect(cursor).await?)?, total))
    }

    async fn insert(&self, ticket: &Ticket) -> RepoResult<()> {
        self.coll.insert_one(TicketDoc::from(ticket)).await?;
        Ok(())
    }

    async fn update(&self, ticket: &Ticket) -> RepoResult<bool> {
        // replace_one rewrites the whole document, ranks included (computed in `From`).
        let result = self
            .coll
            .replace_one(
                doc! { "_id": ticket.id.to_string() },
                TicketDoc::from(ticket),
            )
            .await?;
        Ok(result.matched_count == 1)
    }

    /// One aggregation, several counts computed in parallel with `$facet`.
    async fn stats(&self) -> RepoResult<TicketStatsRaw> {
        let group = |key: Bson| vec![doc! { "$group": { "_id": key, "n": { "$sum": 1 } } }];
        let pipeline = vec![
            doc! { "$match": alive() },
            doc! { "$facet": {
                "total": [ { "$count": "n" } ],
                "by_status": group(Bson::String("$status".into())),
                "by_priority": group(Bson::String("$priority".into())),
                "by_service": group(Bson::String("$service".into())),
                "by_team": group(Bson::String("$team_id".into())),
                "by_creator": group(Bson::String("$creator_id".into())),
                "by_month": group(Bson::Document(doc! {
                    "$dateToString": { "format": "%Y-%m", "date": "$created_at", "timezone": "UTC" }
                })),
            }},
        ];

        let mut cursor = self.coll.aggregate(pipeline).await?;
        let facet = cursor
            .try_next()
            .await?
            .ok_or_else(|| RepoError::Backend("stats aggregation returned nothing".into()))?;

        // `$count` returns an empty array when there are no documents.
        let total = facet
            .get_array("total")
            .ok()
            .and_then(|a| a.first())
            .and_then(Bson::as_document)
            .and_then(|d| d.get("n"))
            .map(|n| match n {
                Bson::Int32(n) => *n as u64,
                Bson::Int64(n) => *n as u64,
                _ => 0,
            })
            .unwrap_or(0);

        Ok(TicketStatsRaw {
            total,
            by_status: sorted(read_counts(&facet, "by_status", parse_enum::<Status>)?),
            by_priority: sorted(read_counts(&facet, "by_priority", parse_enum::<Priority>)?),
            by_service: sorted(read_counts(&facet, "by_service", parse_enum::<Service>)?),
            by_team: sorted(read_counts(&facet, "by_team", parse_uuid)?),
            by_creator: sorted(read_counts(&facet, "by_creator", parse_uuid)?),
            created_by_month: sorted(read_counts(&facet, "by_month", parse_string)?),
        })
    }
}

// ---------------------------------------------------------------------------
// Tests that don't need a running MongoDB: query building and conversions.
// The full behaviour against a real server is covered by `TEST_REPO=mongo cargo test --test api`.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_uses_the_variable_field_name_and_rank_fields() {
        let mut f = TicketFilter {
            sort: SortField::Priority,
            order: SortOrder::Desc,
            ..Default::default()
        };
        assert_eq!(ticket_sort(&f), doc! { "priority_rank": -1, "_id": -1 });
        f.sort = SortField::Title;
        f.order = SortOrder::Asc;
        assert_eq!(ticket_sort(&f), doc! { "title": 1, "_id": 1 });
    }

    #[test]
    fn filter_contains_scope_enums_and_escaped_search() {
        let team = Uuid::from_u128(1);
        let f = TicketFilter {
            team_id: Some(team),
            status: Some(Status::InProgress),
            service: Some(Service::Adv),
            q: Some("  (urgent)+ ".into()),
            ..Default::default()
        };
        let d = ticket_filter(&f).unwrap();
        assert_eq!(d.get("deleted_at"), Some(&Bson::Null));
        assert_eq!(d.get_str("team_id").unwrap(), team.to_string());
        assert_eq!(d.get_str("status").unwrap(), "InProgress");
        assert_eq!(d.get_str("service").unwrap(), "ADV");
        let or = d.get_array("$or").unwrap();
        let title = or[0].as_document().unwrap().get_document("title").unwrap();
        assert_eq!(title.get_str("$regex").unwrap(), r"\(urgent\)\+");
        assert_eq!(title.get_str("$options").unwrap(), "i");
    }

    #[test]
    fn empty_search_adds_no_or_clause() {
        let f = TicketFilter {
            q: Some("   ".into()),
            ..Default::default()
        };
        assert!(ticket_filter(&f).unwrap().get("$or").is_none());
    }

    #[test]
    fn ticket_roundtrips_through_bson() {
        let t = Ticket {
            id: Uuid::from_u128(42),
            title: "Titre".into(),
            description: "Desc".into(),
            status: Status::Done,
            priority: Priority::Critical,
            service: Service::Adp,
            creator_id: Uuid::from_u128(7),
            team_id: Uuid::from_u128(1),
            created_at: DateTime::from_timestamp_millis(1_760_000_000_000).unwrap(),
            updated_at: DateTime::from_timestamp_millis(1_760_000_500_000).unwrap(),
            deleted_at: None,
        };
        let stored = bson::to_document(&TicketDoc::from(&t)).unwrap();
        assert_eq!(stored.get_str("_id").unwrap(), t.id.to_string());
        assert_eq!(stored.get_i32("priority_rank").unwrap(), 3);
        assert_eq!(stored.get_i32("status_rank").unwrap(), 2);
        assert!(
            stored.get_datetime("created_at").is_ok(),
            "stored as a BSON date"
        );

        let back: TicketDoc = bson::from_document(stored).unwrap();
        let back = Ticket::try_from(back).unwrap();
        assert_eq!(back.id, t.id);
        assert_eq!(back.priority, t.priority);
        assert_eq!(back.created_at, t.created_at);
        assert_eq!(back.deleted_at, None);
    }

    #[test]
    fn missing_deleted_at_field_reads_as_none() {
        let d = doc! {
            "_id": Uuid::from_u128(5).to_string(), "team_id": Uuid::from_u128(1).to_string(),
            "first_name": "A", "last_name": "B", "email": "a@b.c", "business_role": "RH",
            "role": "agent", "password_hash": "$argon2id$x", "must_change_password": false,
            "is_active": true, "created_at": bson::DateTime::now(),
            "updated_at": bson::DateTime::now(),
        };
        let user = User::try_from(bson::from_document::<UserDoc>(d).unwrap()).unwrap();
        assert!(user.deleted_at.is_none());
    }

    #[test]
    fn invalid_uuid_in_db_is_an_error_not_a_panic() {
        let d = doc! {
            "_id": "not-a-uuid", "name": "T", "description": "", "admin_id": "x",
            "created_at": bson::DateTime::now(), "updated_at": bson::DateTime::now(),
        };
        assert!(Team::try_from(bson::from_document::<TeamDoc>(d).unwrap()).is_err());
    }

    #[test]
    fn stats_rows_accept_int32_and_int64_counts() {
        let facet = doc! { "by_status": [
            { "_id": "Done", "n": 3_i32 },
            { "_id": "Open", "n": 5_i64 },
        ]};
        let rows = sorted(read_counts(&facet, "by_status", parse_enum::<Status>).unwrap());
        assert_eq!(rows, vec![(Status::Open, 5), (Status::Done, 3)]);
    }
}
