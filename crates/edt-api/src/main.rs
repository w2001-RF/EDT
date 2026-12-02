//! `edt-api [serve|migrate|seed-demo]`

use edt_api::{AppState, config::Config, router};
use edt_persistence::SqlStore;
use edt_solver::greedy::GreedyBackend;
use std::process::ExitCode;
use std::sync::Arc;

#[tokio::main]
async fn main() -> ExitCode {
    let config = match Config::load() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("configuration error: {e}");
            return ExitCode::FAILURE;
        }
    };
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(&config.log))
        .init();

    let command = std::env::args().nth(1).unwrap_or_else(|| "serve".into());
    match run(&command, config).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!("{e}");
            ExitCode::FAILURE
        }
    }
}

async fn run(command: &str, config: Config) -> Result<(), Box<dyn std::error::Error>> {
    let store = SqlStore::connect(&config.database_url).await?;
    match command {
        "migrate" => {
            store.migrate().await?;
            tracing::info!("migrations applied");
        }
        "seed-demo" => {
            store.reset().await?;
            edt_application::demo::seed(&store).await?;
            tracing::info!("database reset and demo data loaded");
        }
        "serve" => {
            if config.auto_migrate {
                store.migrate().await?;
            }
            let state = AppState {
                store,
                backend: Arc::new(GreedyBackend),
                calendar: Arc::new(edt_calendar::presets::ecole_plus_2026_2027()),
            };
            let app = router(state, config.web_dir.clone());
            let listener = tokio::net::TcpListener::bind(&config.bind).await?;
            tracing::info!("listening on http://{}", listener.local_addr()?);
            axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    let _ = tokio::signal::ctrl_c().await;
                })
                .await?;
        }
        other => {
            return Err(
                format!("unknown command {other:?} (expected serve, migrate or seed-demo)").into(),
            );
        }
    }
    Ok(())
}
