//! HTTP API. Thin layer: decode the request, call a use case, encode the
//! result. No business rule lives here.

pub mod config;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use edt_application::{AppError, use_cases};
use edt_calendar::{DayKind, SchoolCalendar};
use edt_domain::VersionId;
use edt_domain::repository::{RepositoryError, TimetableRepository};
use edt_persistence::SqlStore;
use edt_solver::{SolveError, TimetableBackend};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

#[derive(Clone)]
pub struct AppState {
    pub store: SqlStore,
    pub backend: Arc<dyn TimetableBackend>,
    pub calendar: Arc<SchoolCalendar>,
}

pub fn router(state: AppState, web_dir: Option<PathBuf>) -> Router {
    let api = Router::new()
        .route("/instance", get(instance))
        .route("/timetables/generate", post(generate))
        .route("/timetables/latest", get(latest))
        .route("/timetables/{id}", get(version))
        .route("/calendar", get(calendar))
        .route("/calendar/annual", get(annual));

    let mut app = Router::new()
        .route(
            "/health",
            get(|| async { Json(serde_json::json!({ "status": "ok" })) }),
        )
        .nest("/api", api)
        .with_state(state)
        .layer(TraceLayer::new_for_http());

    // In production the same process can serve the React build.
    if let Some(dir) = web_dir {
        let index = dir.join("index.html");
        app = app.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)));
    }
    app
}

/// Maps application errors to HTTP responses with a JSON body.
pub struct ApiError(AppError);

impl From<AppError> for ApiError {
    fn from(e: AppError) -> Self {
        Self(e)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            AppError::NoVersion | AppError::Repository(RepositoryError::NotFound(_)) => {
                StatusCode::NOT_FOUND
            }
            AppError::Solve(SolveError::Infeasible { .. } | SolveError::InvalidInstance(_)) => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        if status.is_server_error() {
            tracing::error!(error = %self.0, "request failed");
        }
        let body = match &self.0 {
            AppError::Solve(e) => serde_json::json!({ "error": e.to_string(), "detail": e }),
            e => serde_json::json!({ "error": e.to_string() }),
        };
        (status, Json(body)).into_response()
    }
}

type ApiResult<T> = Result<Json<T>, ApiError>;

async fn instance(State(s): State<AppState>) -> ApiResult<edt_domain::Instance> {
    Ok(Json(use_cases::load_instance(&s.store).await?))
}

async fn generate(State(s): State<AppState>) -> ApiResult<use_cases::GenerationReport> {
    Ok(Json(
        use_cases::generate_weekly(&s.store, s.backend.clone()).await?,
    ))
}

async fn latest(State(s): State<AppState>) -> ApiResult<edt_domain::TimetableVersion> {
    Ok(Json(use_cases::latest_timetable(&s.store).await?))
}

async fn version(
    State(s): State<AppState>,
    Path(id): Path<u32>,
) -> ApiResult<edt_domain::TimetableVersion> {
    Ok(Json(
        s.store
            .version(VersionId(id))
            .await
            .map_err(AppError::from)?,
    ))
}

#[derive(Serialize)]
struct CalendarDay {
    date: chrono::NaiveDate,
    kind: DayKind,
    label: Option<String>,
}

#[derive(Serialize)]
struct CalendarView {
    name: String,
    first_day: chrono::NaiveDate,
    last_day: chrono::NaiveDate,
    days: Vec<CalendarDay>,
}

async fn calendar(State(s): State<AppState>) -> Json<CalendarView> {
    let cal = &s.calendar;
    let days = cal
        .days()
        .map(|(date, kind)| CalendarDay {
            date,
            kind,
            label: cal
                .entries
                .iter()
                .find(|e| e.contains(date))
                .map(|e| e.label.clone()),
        })
        .collect();
    Json(CalendarView {
        name: cal.name.clone(),
        first_day: cal.first_day,
        last_day: cal.last_day,
        days,
    })
}

async fn annual(State(s): State<AppState>) -> ApiResult<use_cases::AnnualReport> {
    // Annual targets come with the official hour grids (phase 2).
    let targets = BTreeMap::new();
    Ok(Json(
        use_cases::expand_calendar(&s.store, &s.calendar, &targets).await?,
    ))
}
