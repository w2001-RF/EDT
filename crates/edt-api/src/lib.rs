//! HTTP API. Thin layer: decode the request, call a use case, encode the
//! result. No business rule lives here. The OpenAPI document (`ApiDoc`) is
//! the source of the TypeScript types used by the web and mobile apps.

pub mod config;

use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use edt_application::AppError;
use edt_application::use_cases::{
    self, AnnualReport, GenerateOptions, GenerationReport, PlacementEdit, VersionView,
};
use edt_calendar::{DayKind, SchoolCalendar};
use edt_domain::repository::{RepositoryError, TimetableRepository};
use edt_domain::{ClassId, Instance, LessonId, VersionId, VersionInfo};
use edt_persistence::SqlStore;
use edt_solver::{SolveError, TimetableBackend};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;
use utoipa::OpenApi;

#[derive(Clone)]
pub struct AppState {
    pub store: SqlStore,
    pub backend: Arc<dyn TimetableBackend>,
    pub calendar: Arc<SchoolCalendar>,
}

#[derive(OpenApi)]
#[openapi(
    info(title = "EDT École Plus API", version = "0.1.0"),
    paths(
        health,
        instance,
        list_versions,
        generate,
        latest,
        version,
        edit_placement,
        validate_version,
        export_csv,
        export_fet,
        calendar,
        annual
    ),
    components(schemas(ApiErrorBody))
)]
pub struct ApiDoc;

pub fn router(state: AppState, web_dir: Option<PathBuf>) -> Router {
    let api = Router::new()
        .route("/openapi.json", get(|| async { Json(ApiDoc::openapi()) }))
        .route("/instance", get(instance))
        .route("/instance/export.fet", get(export_fet))
        .route("/timetables", get(list_versions))
        .route("/timetables/generate", post(generate))
        .route("/timetables/latest", get(latest))
        .route("/timetables/{id}", get(version))
        .route(
            "/timetables/{id}/placements/{lesson}",
            patch(edit_placement),
        )
        .route("/timetables/{id}/validate", post(validate_version))
        .route("/timetables/{id}/export.csv", get(export_csv))
        .route("/calendar", get(calendar))
        .route("/calendar/annual", get(annual));

    let mut app = Router::new()
        .route("/health", get(health))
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

/// Error body of every failed request.
#[derive(Serialize, utoipa::ToSchema)]
pub struct ApiErrorBody {
    pub error: String,
    /// Structured detail for solver errors (conflicting lessons and constraints).
    #[schema(value_type = Option<Object>)]
    pub detail: Option<serde_json::Value>,
}

/// Maps application errors to HTTP responses with a JSON body.
pub struct ApiError(AppError);

impl From<AppError> for ApiError {
    fn from(e: AppError) -> Self {
        Self(e)
    }
}

impl From<RepositoryError> for ApiError {
    fn from(e: RepositoryError) -> Self {
        Self(AppError::from(e))
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            AppError::NoVersion | AppError::Repository(RepositoryError::NotFound(_)) => {
                StatusCode::NOT_FOUND
            }
            AppError::Conflict(_) => StatusCode::CONFLICT,
            AppError::BadRequest(_) => StatusCode::BAD_REQUEST,
            AppError::Solve(SolveError::Infeasible { .. } | SolveError::InvalidInstance { .. }) => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            AppError::Solve(SolveError::Timeout) => StatusCode::GATEWAY_TIMEOUT,
            AppError::Solve(SolveError::Unavailable { .. }) => StatusCode::SERVICE_UNAVAILABLE,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        if status.is_server_error() {
            tracing::error!(error = %self.0, "request failed");
        }
        let detail = match &self.0 {
            AppError::Solve(e) => serde_json::to_value(e).ok(),
            _ => None,
        };
        (
            status,
            Json(ApiErrorBody {
                error: self.0.to_string(),
                detail,
            }),
        )
            .into_response()
    }
}

type ApiResult<T> = Result<Json<T>, ApiError>;

#[derive(Serialize, utoipa::ToSchema)]
struct Health {
    status: String,
    solver: String,
}

#[utoipa::path(get, path = "/health", responses((status = 200, body = Health)))]
async fn health(State(s): State<AppState>) -> Json<Health> {
    Json(Health {
        status: "ok".into(),
        solver: s.backend.name().into(),
    })
}

/// Full problem instance: teachers, rooms, classes, subjects, lessons, constraints.
#[utoipa::path(get, path = "/api/instance", responses((status = 200, body = Instance)))]
async fn instance(State(s): State<AppState>) -> ApiResult<Instance> {
    Ok(Json(use_cases::load_instance(&s.store).await?))
}

/// All timetable versions, newest first.
#[utoipa::path(get, path = "/api/timetables", responses((status = 200, body = Vec<VersionInfo>)))]
async fn list_versions(State(s): State<AppState>) -> ApiResult<Vec<VersionInfo>> {
    Ok(Json(s.store.list_versions().await?))
}

/// Solves the weekly timetable and saves it as a new draft version.
#[utoipa::path(
    post,
    path = "/api/timetables/generate",
    request_body(content = Option<GenerateOptions>),
    responses(
        (status = 200, body = GenerationReport),
        (status = 422, description = "Infeasible: see detail", body = ApiErrorBody),
        (status = 503, description = "Solver unavailable", body = ApiErrorBody),
        (status = 504, description = "No solution within the time limit", body = ApiErrorBody)
    )
)]
async fn generate(
    State(s): State<AppState>,
    body: Option<Json<GenerateOptions>>,
) -> ApiResult<GenerationReport> {
    let options = body.map(|Json(o)| o).unwrap_or_default();
    Ok(Json(
        use_cases::generate_weekly(&s.store, s.backend.clone(), &options).await?,
    ))
}

/// Latest version with its hard-constraint violations.
#[utoipa::path(
    get,
    path = "/api/timetables/latest",
    responses((status = 200, body = VersionView), (status = 404, body = ApiErrorBody))
)]
async fn latest(State(s): State<AppState>) -> ApiResult<VersionView> {
    Ok(Json(use_cases::version_view(&s.store, None).await?))
}

#[utoipa::path(
    get,
    path = "/api/timetables/{id}",
    params(("id" = u32, Path, description = "Version id")),
    responses((status = 200, body = VersionView), (status = 404, body = ApiErrorBody))
)]
async fn version(State(s): State<AppState>, Path(id): Path<u32>) -> ApiResult<VersionView> {
    Ok(Json(
        use_cases::version_view(&s.store, Some(VersionId(id))).await?,
    ))
}

/// Moves and/or pins a session of a draft version.
#[utoipa::path(
    patch,
    path = "/api/timetables/{id}/placements/{lesson}",
    params(("id" = u32, Path, description = "Version id"), ("lesson" = u32, Path, description = "Lesson id")),
    request_body = PlacementEdit,
    responses(
        (status = 200, body = VersionView),
        (status = 409, description = "Version already validated", body = ApiErrorBody)
    )
)]
async fn edit_placement(
    State(s): State<AppState>,
    Path((id, lesson)): Path<(u32, u32)>,
    Json(edit): Json<PlacementEdit>,
) -> ApiResult<VersionView> {
    Ok(Json(
        use_cases::edit_placement(&s.store, VersionId(id), LessonId(lesson), &edit).await?,
    ))
}

/// Freezes a draft version (refused while hard constraints are violated).
#[utoipa::path(
    post,
    path = "/api/timetables/{id}/validate",
    params(("id" = u32, Path, description = "Version id")),
    responses((status = 200, body = VersionView), (status = 409, body = ApiErrorBody))
)]
async fn validate_version(
    State(s): State<AppState>,
    Path(id): Path<u32>,
) -> ApiResult<VersionView> {
    Ok(Json(
        use_cases::validate_version(&s.store, VersionId(id)).await?,
    ))
}

#[derive(Deserialize, utoipa::IntoParams)]
struct ExportQuery {
    /// Class id.
    class: u32,
}

/// CSV export of one class's week (UTF-8 with BOM, semicolon-separated).
#[utoipa::path(
    get,
    path = "/api/timetables/{id}/export.csv",
    params(("id" = u32, Path, description = "Version id"), ExportQuery),
    responses((status = 200, content_type = "text/csv", body = String))
)]
async fn export_csv(
    State(s): State<AppState>,
    Path(id): Path<u32>,
    Query(q): Query<ExportQuery>,
) -> Result<Response, ApiError> {
    let csv = use_cases::export_class_csv(&s.store, VersionId(id), ClassId(q.class)).await?;
    let filename = format!("attachment; filename=\"edt-v{id}-classe-{}.csv\"", q.class);
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_owned()),
            (header::CONTENT_DISPOSITION, filename),
        ],
        csv,
    )
        .into_response())
}

#[derive(Serialize, utoipa::ToSchema)]
struct CalendarDay {
    date: chrono::NaiveDate,
    kind: DayKind,
    label: Option<String>,
}

#[derive(Serialize, utoipa::ToSchema)]
struct CalendarView {
    name: String,
    first_day: chrono::NaiveDate,
    last_day: chrono::NaiveDate,
    days: Vec<CalendarDay>,
}

/// Every day of the school year with its type (annual timeline).
#[utoipa::path(get, path = "/api/calendar", responses((status = 200, body = CalendarView)))]
async fn calendar(State(s): State<AppState>) -> Json<CalendarView> {
    let cal = &s.calendar;
    // The timeline starts a few days before classes to show the staggered start.
    let from = cal
        .entries
        .iter()
        .map(|e| e.first)
        .filter(|d| *d < cal.first_day)
        .min()
        .unwrap_or(cal.first_day);
    let days = from
        .iter_days()
        .take_while(|d| *d <= cal.last_day)
        .map(|date| CalendarDay {
            date,
            kind: cal.classify(date),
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

/// Latest timetable unfolded over the year: sessions and volumes per subject.
#[utoipa::path(
    get,
    path = "/api/calendar/annual",
    responses((status = 200, body = AnnualReport), (status = 404, body = ApiErrorBody))
)]
async fn annual(State(s): State<AppState>) -> ApiResult<AnnualReport> {
    // Annual targets come with the official hour grids (phase 2).
    let targets = BTreeMap::new();
    Ok(Json(
        use_cases::expand_calendar(&s.store, &s.calendar, &targets).await?,
    ))
}

/// The school as a FET file, to benchmark against FET (`fet-cl`).
#[utoipa::path(
    get,
    path = "/api/instance/export.fet",
    responses((status = 200, content_type = "application/xml", body = String))
)]
async fn export_fet(State(s): State<AppState>) -> Result<Response, ApiError> {
    let xml = use_cases::export_fet(&s.store).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/xml; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"ecole-plus.fet\"",
            ),
        ],
        xml,
    )
        .into_response())
}
