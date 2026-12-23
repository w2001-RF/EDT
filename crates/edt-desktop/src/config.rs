//! Desktop configuration: defaults, then `edt-desktop.toml` (or the file
//! named by `EDT_DESKTOP_CONFIG`), then `EDT_DESKTOP_*` variables.

use crate::service::Mode;
use crate::texts::Lang;
use figment::Figment;
use figment::providers::{Env, Format, Serialized, Toml};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Mode at start-up: `standalone` (local database) or `connected`.
    pub mode: Mode,
    /// `fr` or `ar`.
    pub lang: Lang,
    /// Local database of the standalone mode.
    pub database_url: String,
    /// The school's server (the `edt-api` process), for the connected mode.
    pub server_url: String,
    /// Time limit of one request to the server, in seconds.
    pub server_timeout_s: u64,
    /// Local solver: `cpsat` (needs the runner, else greedy) or `greedy`.
    pub solver: String,
    pub cpsat_runner_dir: PathBuf,
    pub cpsat_runner_command: Option<Vec<String>>,
    /// Solver time limit, in seconds.
    pub time_limit_s: u64,
    /// `edt-data` command (python/data-pipelines) used to read and clean
    /// the Excel workbook; `check FILE --json OUT` is appended.
    pub import_command: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            mode: Mode::Standalone,
            lang: Lang::Fr,
            database_url: default_database_url(),
            server_url: "http://127.0.0.1:8080".into(),
            server_timeout_s: 30,
            solver: "cpsat".into(),
            cpsat_runner_dir: PathBuf::from("python/cpsat-runner"),
            cpsat_runner_command: None,
            time_limit_s: 60,
            import_command: [
                "uv",
                "run",
                "--project",
                "python/data-pipelines",
                "edt-data",
            ]
            .map(String::from)
            .to_vec(),
        }
    }
}

impl Config {
    pub fn load() -> Result<Self, Box<figment::Error>> {
        let file =
            std::env::var("EDT_DESKTOP_CONFIG").unwrap_or_else(|_| "edt-desktop.toml".into());
        Self::from_figment(
            Figment::from(Serialized::defaults(Config::default())).merge(Toml::file(file)),
        )
    }

    fn from_figment(f: Figment) -> Result<Self, Box<figment::Error>> {
        f.merge(Env::prefixed("EDT_DESKTOP_").ignore(&["CONFIG"]))
            .extract()
            .map_err(Box::new)
    }

    /// The local solver: CP-SAT when its runner is installed, else greedy.
    pub fn backend(&self) -> Arc<dyn edt_solver::TimetableBackend> {
        use edt_solver::cpsat::CpSatBackend;
        use edt_solver::greedy::GreedyBackend;
        if self.solver == "greedy" {
            return Arc::new(GreedyBackend);
        }
        let cpsat = match &self.cpsat_runner_command {
            Some(cmd) => CpSatBackend::new(cmd.clone()),
            None => CpSatBackend::from_runner_dir(&self.cpsat_runner_dir),
        };
        if cpsat.is_installed() {
            Arc::new(cpsat)
        } else {
            Arc::new(GreedyBackend)
        }
    }
}

/// Per-user data folder: `%APPDATA%\EDT`, `~/Library/Application
/// Support/EDT`, or `$XDG_DATA_HOME/edt` (`~/.local/share/edt`). An installed
/// app cannot write next to its executable.
pub fn data_dir() -> Option<PathBuf> {
    let env = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if cfg!(windows) {
        env("APPDATA").map(|d| d.join("EDT"))
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library/Application Support/EDT"))
    } else {
        env("XDG_DATA_HOME")
            .or_else(|| env("HOME").map(|h| h.join(".local/share")))
            .map(|d| d.join("edt"))
    }
}

/// `edt.sqlite` in the data folder (created if needed), else in the
/// current folder.
fn default_database_url() -> String {
    let file = data_dir()
        .filter(|d| std::fs::create_dir_all(d).is_ok())
        .map(|d| d.join("edt.sqlite"))
        .unwrap_or_else(|| PathBuf::from("edt.sqlite"));
    format!(
        "sqlite://{}?mode=rwc",
        file.display().to_string().replace('\\', "/")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::result_large_err)] // figment's own error type
    fn toml_then_environment() {
        figment::Jail::expect_with(|jail| {
            jail.create_file(
                "edt-desktop.toml",
                "mode = \"connected\"\nlang = \"ar\"\nserver_url = \"http://ecole:8080\"\n",
            )?;
            jail.set_env("EDT_DESKTOP_TIME_LIMIT_S", "5");
            let c = Config::load().map_err(|e| e.to_string())?;
            assert_eq!(c.mode, Mode::Connected);
            assert_eq!(c.lang, Lang::Ar);
            assert_eq!(c.server_url, "http://ecole:8080");
            assert_eq!(c.time_limit_s, 5);
            assert!(c.database_url.starts_with("sqlite://"));
            assert!(c.database_url.ends_with("edt.sqlite?mode=rwc"));
            assert!(!c.database_url.contains('\\'), "{}", c.database_url);
            Ok(())
        });
    }
}
