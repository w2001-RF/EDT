//! Configuration: defaults, then a TOML file (`EDT_CONFIG`, default
//! `edt.toml`), then `EDT_*` environment variables. Same file with or without
//! Docker.

use figment::Figment;
use figment::providers::{Env, Format, Serialized, Toml};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// `postgres://…`, `mysql://…` or `sqlite://edt.sqlite?mode=rwc`.
    pub database_url: String,
    pub bind: String,
    /// Directory of the React build to serve, if any.
    pub web_dir: Option<PathBuf>,
    /// Apply pending migrations at startup.
    pub auto_migrate: bool,
    /// `tracing` filter, e.g. `info,edt_api=debug`.
    pub log: String,
    /// `cpsat` (default) or `greedy`.
    pub solver: String,
    /// Directory of the CP-SAT runner (`uv sync` done in it).
    pub cpsat_runner_dir: PathBuf,
    /// Explicit runner command; overrides `cpsat_runner_dir` when set.
    pub cpsat_runner_command: Option<Vec<String>>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            database_url: "sqlite://edt.sqlite?mode=rwc".into(),
            bind: "127.0.0.1:8080".into(),
            web_dir: None,
            auto_migrate: true,
            log: "info".into(),
            solver: "cpsat".into(),
            cpsat_runner_dir: PathBuf::from("python/cpsat-runner"),
            cpsat_runner_command: None,
        }
    }
}

impl Config {
    pub fn load() -> Result<Self, Box<figment::Error>> {
        let file = std::env::var("EDT_CONFIG").unwrap_or_else(|_| "edt.toml".into());
        Figment::from(Serialized::defaults(Config::default()))
            .merge(Toml::file(file))
            .merge(Env::prefixed("EDT_").ignore(&["CONFIG"]))
            .extract()
            .map_err(Box::new)
    }
}

impl Config {
    /// Builds the configured solver. Falls back to the greedy baseline, with a
    /// warning, when CP-SAT is configured but its runner is not installed.
    pub fn backend(&self) -> std::sync::Arc<dyn edt_solver::TimetableBackend> {
        use edt_solver::cpsat::CpSatBackend;
        use edt_solver::greedy::GreedyBackend;
        match self.solver.as_str() {
            "greedy" => std::sync::Arc::new(GreedyBackend),
            other => {
                if other != "cpsat" {
                    tracing::warn!(solver = other, "unknown solver, using cpsat");
                }
                let cpsat = match &self.cpsat_runner_command {
                    Some(cmd) => CpSatBackend::new(cmd.clone()),
                    None => CpSatBackend::from_runner_dir(&self.cpsat_runner_dir),
                };
                if cpsat.is_installed() {
                    std::sync::Arc::new(cpsat)
                } else {
                    tracing::warn!(
                        runner = ?cpsat.command,
                        "CP-SAT runner not found (run `uv sync` in python/cpsat-runner): using the greedy solver"
                    );
                    std::sync::Arc::new(GreedyBackend)
                }
            }
        }
    }
}
