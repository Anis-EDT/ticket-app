//! Loads the JSON fixtures into MongoDB.
//!
//!   cargo run --bin seed            refuses if the collections already contain data
//!   cargo run --bin seed -- --reset deletes teams/users/tickets first, then reloads
//!
//! Uses MONGODB_URI and MONGODB_DB from the environment or backend/.env.

use mongodb::bson::{doc, Document};
use ticket_api::{
    repo::{
        memory::read_fixtures,
        mongo::{self, TeamDoc, TicketDoc, UserDoc, TEAMS, TICKETS, USERS},
    },
    state::{fixtures_dir, mongo_env},
};

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("seed failed: {e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let reset = std::env::args().any(|a| a == "--reset");
    let (uri, db_name) = mongo_env()?;

    let db = mongo::connect(&uri, &db_name).await?;
    println!("connected to database '{db_name}'");

    // Safety: never silently mix fixtures with existing data.
    for name in [TEAMS, USERS, TICKETS] {
        let count = db
            .collection::<Document>(name)
            .count_documents(doc! {})
            .await?;
        if count > 0 && !reset {
            return Err(format!(
                "collection '{name}' already has {count} document(s). \
                 Re-run with `cargo run --bin seed -- --reset` to replace teams, users and tickets."
            )
            .into());
        }
    }

    if reset {
        for name in [TEAMS, USERS, TICKETS] {
            let deleted = db
                .collection::<Document>(name)
                .delete_many(doc! {})
                .await?
                .deleted_count;
            println!("reset: removed {deleted} document(s) from '{name}'");
        }
    }

    let fixtures = read_fixtures(&fixtures_dir())?;

    // `.iter().map(TeamDoc::from)` uses the `From<&Team>` impl from repo/mongo.rs.
    let teams: Vec<TeamDoc> = fixtures.teams.iter().map(TeamDoc::from).collect();
    let users: Vec<UserDoc> = fixtures.users.iter().map(UserDoc::from).collect();
    let tickets: Vec<TicketDoc> = fixtures.tickets.iter().map(TicketDoc::from).collect();

    db.collection::<TeamDoc>(TEAMS).insert_many(&teams).await?;
    db.collection::<UserDoc>(USERS).insert_many(&users).await?;
    db.collection::<TicketDoc>(TICKETS)
        .insert_many(&tickets)
        .await?;
    mongo::ensure_indexes(&db).await?;

    println!(
        "inserted {} teams, {} users, {} tickets; indexes created",
        teams.len(),
        users.len(),
        tickets.len()
    );
    Ok(())
}
