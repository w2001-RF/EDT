//! `TimetableService`: what the desktop ViewModel needs, with two adapters.
//! `InProcessService` runs the use cases on this machine (SQLite, local
//! solver, works offline); `HttpService` calls the school's API. The
//! ViewModel never knows which one is active.

use async_trait::async_trait;
use edt_application::school::ImportReport;
use edt_application::use_cases::{self, GenerateOptions};
use edt_application::{AppError, SchoolStore};
use edt_domain::{Instance, SchoolData, TimetableVersion};
use edt_persistence::SqlStore;
use edt_solver::TimetableBackend;
use serde::Deserialize;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Local SQLite database and solver: works offline.
    Standalone,
    /// The school's server, through its HTTP API.
    Connected,
}

#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    /// The server (connected mode) cannot be reached.
    #[error("server unreachable: {0}")]
    Offline(String),
    /// Validated versions exist: the import must be confirmed to replace them.
    #[error("{0}")]
    NeedsReplace(String),
    #[error("{0}")]
    Failed(String),
}

pub type ServiceResult<T> = Result<T, ServiceError>;

impl From<AppError> for ServiceError {
    fn from(e: AppError) -> Self {
        match e {
            AppError::Conflict(m) => Self::NeedsReplace(m),
            e => Self::Failed(e.to_string()),
        }
    }
}

/// The school and its latest timetable, as shown in the main window.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub instance: Instance,
    pub version: Option<TimetableVersion>,
    /// Hard-constraint violations of `version`.
    pub violations: usize,
}

/// Outcome of "Résoudre".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolveSummary {
    pub label: String,
    pub backend: String,
    pub elapsed_ms: u64,
    pub placed: usize,
    pub violations: usize,
}

#[async_trait]
pub trait TimetableService: Send + Sync {
    fn mode(&self) -> Mode;
    /// Where the data lives: the SQLite file or the server URL.
    fn location(&self) -> String;
    /// Solver used by "Résoudre" (`cpsat`, `greedy`, or `server`).
    fn solver(&self) -> String;
    async fn snapshot(&self) -> ServiceResult<Snapshot>;
    async fn solve(&self, time_limit_s: u64) -> ServiceResult<SolveSummary>;
    async fn import_school(&self, data: &SchoolData, replace: bool) -> ServiceResult<ImportReport>;
}

// ------------------------------------------------------------- in process

/// Application, domain and persistence layers embedded in the app.
pub struct InProcessService {
    store: SqlStore,
    backend: Arc<dyn TimetableBackend>,
    location: String,
}

impl InProcessService {
    /// Opens (and migrates) the local database.
    pub async fn open(
        database_url: &str,
        backend: Arc<dyn TimetableBackend>,
    ) -> ServiceResult<Self> {
        let store = SqlStore::connect(database_url)
            .await
            .map_err(|e| ServiceError::Failed(format!("{database_url}: {e}")))?;
        store
            .migrate()
            .await
            .map_err(|e| ServiceError::Failed(e.to_string()))?;
        Ok(Self::new(store, backend, database_file(database_url)))
    }

    pub fn new(store: SqlStore, backend: Arc<dyn TimetableBackend>, location: String) -> Self {
        Self {
            store,
            backend,
            location,
        }
    }

    pub fn store(&self) -> &SqlStore {
        &self.store
    }
}

/// `sqlite://C:/data/edt.sqlite?mode=rwc` -> `edt.sqlite` (status bar).
pub fn database_file(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let path = rest.split('?').next().unwrap_or(rest);
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned()
}

#[async_trait]
impl TimetableService for InProcessService {
    fn mode(&self) -> Mode {
        Mode::Standalone
    }

    fn location(&self) -> String {
        self.location.clone()
    }

    fn solver(&self) -> String {
        self.backend.name().to_owned()
    }

    async fn snapshot(&self) -> ServiceResult<Snapshot> {
        snapshot_of(&self.store).await
    }

    async fn solve(&self, time_limit_s: u64) -> ServiceResult<SolveSummary> {
        let options = GenerateOptions {
            time_limit_s: Some(time_limit_s),
        };
        let r = use_cases::generate_weekly(&self.store, self.backend.clone(), &options).await?;
        Ok(SolveSummary {
            label: r.label,
            backend: r.stats.backend.to_owned(),
            elapsed_ms: r.stats.elapsed_ms,
            placed: r.placed,
            violations: r.violations.len(),
        })
    }

    async fn import_school(&self, data: &SchoolData, replace: bool) -> ServiceResult<ImportReport> {
        Ok(edt_application::school::import_school(&self.store, data, replace).await?)
    }
}

async fn snapshot_of<S: SchoolStore>(store: &S) -> ServiceResult<Snapshot> {
    let instance = use_cases::load_instance(store).await?;
    let (version, violations) = match use_cases::version_view(store, None).await {
        Ok(v) => (Some(v.version), v.violations.len()),
        Err(AppError::NoVersion) => (None, 0),
        Err(e) => return Err(e.into()),
    };
    Ok(Snapshot {
        instance,
        version,
        violations,
    })
}

// ------------------------------------------------------------------- HTTP

/// The school's server, through the same API as the web app.
pub struct HttpService {
    base: String,
    http: reqwest::Client,
}

#[derive(Deserialize)]
struct ErrorBody {
    error: String,
}

#[derive(Deserialize)]
struct VersionViewDto {
    version: TimetableVersion,
    violations: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct StatsDto {
    backend: String,
    elapsed_ms: u64,
}

#[derive(Deserialize)]
struct ReportDto {
    label: String,
    stats: StatsDto,
    placed: usize,
    violations: Vec<serde_json::Value>,
}

impl HttpService {
    pub fn new(base_url: &str, timeout: Duration) -> ServiceResult<Self> {
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .connect_timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| ServiceError::Failed(e.to_string()))?;
        Ok(Self {
            base: base_url.trim_end_matches('/').to_owned(),
            http,
        })
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    /// Sends a request; `None` for a 404 (no version yet).
    async fn send<T: serde::de::DeserializeOwned>(
        &self,
        request: reqwest::RequestBuilder,
    ) -> ServiceResult<Option<T>> {
        let response = request.send().await.map_err(|e| {
            if e.is_connect() || e.is_timeout() {
                ServiceError::Offline(format!("{} ({e})", self.base))
            } else {
                ServiceError::Failed(e.to_string())
            }
        })?;
        let status = response.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !status.is_success() {
            let message = match response.json::<ErrorBody>().await {
                Ok(b) => b.error,
                Err(_) => status.to_string(),
            };
            return Err(if status == reqwest::StatusCode::CONFLICT {
                ServiceError::NeedsReplace(message)
            } else {
                ServiceError::Failed(format!("{}: {message}", status.as_u16()))
            });
        }
        response
            .json::<T>()
            .await
            .map(Some)
            .map_err(|e| ServiceError::Failed(format!("réponse illisible du serveur : {e}")))
    }

    async fn need<T: serde::de::DeserializeOwned>(
        &self,
        request: reqwest::RequestBuilder,
        what: &str,
    ) -> ServiceResult<T> {
        self.send(request)
            .await?
            .ok_or_else(|| ServiceError::Failed(format!("{what} : introuvable sur le serveur")))
    }
}

#[async_trait]
impl TimetableService for HttpService {
    fn mode(&self) -> Mode {
        Mode::Connected
    }

    fn location(&self) -> String {
        self.base.clone()
    }

    fn solver(&self) -> String {
        "server".into()
    }

    async fn snapshot(&self) -> ServiceResult<Snapshot> {
        let instance: Instance = self
            .need(self.http.get(self.url("/api/instance")), "école")
            .await?;
        let view: Option<VersionViewDto> = self
            .send(self.http.get(self.url("/api/timetables/latest")))
            .await?;
        Ok(Snapshot {
            instance,
            violations: view.as_ref().map_or(0, |v| v.violations.len()),
            version: view.map(|v| v.version),
        })
    }

    async fn solve(&self, time_limit_s: u64) -> ServiceResult<SolveSummary> {
        let body = serde_json::json!({ "time_limit_s": time_limit_s });
        let r: ReportDto = self
            .need(
                self.http
                    .post(self.url("/api/timetables/generate"))
                    .json(&body)
                    .timeout(Duration::from_secs(time_limit_s + 60)),
                "résolution",
            )
            .await?;
        Ok(SolveSummary {
            label: r.label,
            backend: r.stats.backend,
            elapsed_ms: r.stats.elapsed_ms,
            placed: r.placed,
            violations: r.violations.len(),
        })
    }

    async fn import_school(&self, data: &SchoolData, replace: bool) -> ServiceResult<ImportReport> {
        self.need(
            self.http
                .post(self.url("/api/instance/import"))
                .query(&[("replace", replace)])
                .json(data),
            "import",
        )
        .await
    }
}
