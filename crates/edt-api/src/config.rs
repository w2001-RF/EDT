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
}

impl Default for Config {
    fn default() -> Self {
        Self {
            database_url: "sqlite://edt.sqlite?mode=rwc".into(),
            bind: "127.0.0.1:8080".into(),
            web_dir: None,
            auto_migrate: true,
            log: "info".into(),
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
