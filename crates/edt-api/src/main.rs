//! `edt-api [serve|migrate|seed-demo|openapi]`

use edt_api::{AppState, config::Config, router};
use edt_persistence::SqlStore;
use std::process::ExitCode;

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
    if command == "openapi" {
        // Source of the generated TypeScript types (packages/api-client).
        use utoipa::OpenApi;
        println!(
            "{}",
            edt_api::ApiDoc::openapi()
                .to_pretty_json()
                .expect("serialisable spec")
        );
        return ExitCode::SUCCESS;
    }
    match run(&command, config).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!("{e}");
            ExitCode::FAILURE
        }
    }
}

async fn run(command: &str, config: Config) -> Result<(), Box<dyn std::error::Error>> {
    let store = SqlStore::connect(&config.database_url).await.map_err(|e| {
        format!(
            "cannot reach the database at {} ({e}). Is the server running and \
                 does the database exist? Set database_url in edt.toml or \
                 EDT_DATABASE_URL; sqlite://edt.sqlite?mode=rwc needs no server.",
            redact(&config.database_url)
        )
    })?;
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
                backend: config.backend(),
                cache: config.cache().await,
                assistant: config.assistant(),
            };
            let state_solver = state.backend.name();
            let state_cache = state.cache.kind();
            let state_assistant = state.assistant.is_some();
            let app = router(state, config.web_dir.clone());
            let listener = tokio::net::TcpListener::bind(&config.bind).await?;
            tracing::info!(
                solver = state_solver,
                cache = state_cache,
                assistant = state_assistant,
                "listening on http://{}",
                listener.local_addr()?
            );
            axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    let _ = tokio::signal::ctrl_c().await;
                })
                .await?;
        }
        other => {
            return Err(format!(
                "unknown command {other:?} (expected serve, migrate or seed-demo)"
            )
            .into());
        }
    }
    Ok(())
}

/// The database URL without its password, safe to log.
fn redact(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    match rest.split_once('@') {
        Some((user_info, host)) => {
            let user = user_info.split(':').next().unwrap_or_default();
            if user_info.contains(':') {
                format!("{scheme}://{user}:***@{host}")
            } else {
                url.to_owned()
            }
        }
        None => url.to_owned(),
    }
}
