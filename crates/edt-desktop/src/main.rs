//! `edt-desktop [seed-demo]`: the desktop app. `seed-demo` resets the
//! local database with the demo school (standalone mode), then opens.

// Release builds are a GUI app on Windows: no console window next to it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use edt_desktop::config::Config;
use edt_desktop::service::InProcessService;
use std::process::ExitCode;

fn main() -> ExitCode {
    let config = match Config::load() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("configuration error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let rt = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("cannot start the runtime: {e}");
            return ExitCode::FAILURE;
        }
    };
    if std::env::args().nth(1).as_deref() == Some("seed-demo") {
        let seeded = rt.block_on(async {
            let service = InProcessService::open(&config.database_url, config.backend()).await?;
            service.store().reset().await.map_err(|e| e.to_string())?;
            edt_application::demo::seed(service.store())
                .await
                .map_err(|e| e.to_string())?;
            Ok::<_, Box<dyn std::error::Error>>(())
        });
        if let Err(e) = seeded {
            eprintln!("seed-demo: {e}");
            return ExitCode::FAILURE;
        }
    }
    match edt_desktop::ui::run(config, rt.handle().clone()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("cannot open the window: {e}");
            ExitCode::FAILURE
        }
    }
}
