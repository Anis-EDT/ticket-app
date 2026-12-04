use ticket_api::{
    bootstrap::{self, AdminSeed, SeedOutcome},
    build_app,
    state::AppState,
};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    // Loads backend/.env if present. Real environment variables win over the file.
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,tower_http=info".into()),
        )
        .init();

    // Startup is the one place where crashing on error is the right call.
    let (state, storage) = match AppState::from_env().await {
        Ok(ok) => ok,
        Err(e) => {
            tracing::error!("{e}");
            std::process::exit(1);
        }
    };

    // First admin from ADMIN_EMAIL / ADMIN_PASSWORD (see bootstrap.rs).
    match AdminSeed::from_env() {
        Ok(Some(seed)) => match bootstrap::ensure_admin(&state, &seed).await {
            Ok(SeedOutcome::Created { email }) => tracing::info!("first admin created: {email}"),
            Ok(SeedOutcome::AlreadyExists { email }) => {
                tracing::info!("admin seed: {email} already exists, nothing to do")
            }
            Err(e) => {
                tracing::error!("admin seed failed: {e:?}");
                std::process::exit(1);
            }
        },
        Ok(None) => tracing::warn!("ADMIN_EMAIL / ADMIN_PASSWORD not set: no admin seeded"),
        Err(e) => {
            tracing::error!("{e}");
            std::process::exit(1);
        }
    }

    let port = std::env::var("PORT").unwrap_or_else(|_| "3001".into());
    let addr = format!("0.0.0.0:{port}");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("failed to bind port");
    tracing::info!("API listening on http://{addr}/api/v1 · storage: {storage}");

    axum::serve(listener, build_app(state))
        .await
        .expect("server error");
}
