//! HTTP API. Thin layer: decode the request, call a use case, encode the
//! result. No business rule lives here. The OpenAPI document (`ApiDoc`) is
//! the source of the TypeScript types used by the web and mobile apps.

pub mod assistant;
pub mod config;
pub mod teachers;

use axum::extract::{Path, Query, Request, State};
use axum::http::{Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use edt_application::AppError;
use edt_application::annual::{
    self, AbsenceDetail, AbsenceSummary, AnnualReport, CoverChoice, ExceptionalDay,
    HolidayConfirmation, PeriodRequest, VersionDiff,
};
use edt_application::use_cases::{
    self, GenerateOptions, GenerationReport, PlacementEdit, VersionView,
};
use edt_cache::Cache;
use edt_calendar::{DayKind, SchoolCalendar};
use edt_domain::repository::{RepositoryError, TimetableRepository};
use edt_domain::{AbsenceId, ClassId, Instance, LessonId, NewAbsence, VersionId, VersionInfo};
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
    /// Cache-aside for the heavy reads; cleared after every write.
    pub cache: Cache,
    /// The AI service, when configured (`ai_service_url`).
    pub assistant: Option<Arc<dyn edt_application::assistant::AssistantClient>>,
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
        version_diff,
        calendar,
        add_exceptional_day,
        confirm_holiday,
        annual,
        list_absences,
        declare_absence,
        absence,
        assign_cover,
        auto_cover,
        plan_period,
        assistant::list_constraints,
        assistant::add_constraint,
        assistant::delete_constraint,
        assistant::import_school,
        assistant::what_if,
        assistant::propose_constraint,
        assistant::explain_conflict,
        assistant::what_if_advice,
        assistant::substitute_advice,
        teachers::week,
        teachers::proposals,
        teachers::answer
    ),
    components(schemas(
        ApiErrorBody,
        // Contract of the Python AI service (payloads it receives and
        // answers it returns); its Pydantic models are generated from here.
        edt_application::assistant::ConstraintQuestion,
        edt_application::assistant::ConstraintDraft,
        edt_application::assistant::ConflictFacts,
        edt_application::assistant::CoverFacts,
        edt_application::assistant::WhatIfFacts,
        edt_application::assistant::WhatIfSummary
    ))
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
        .route("/timetables/{id}/diff", get(version_diff))
        .route("/calendar", get(calendar))
        .route("/calendar/exceptional-days", post(add_exceptional_day))
        .route("/calendar/holidays/confirm", post(confirm_holiday))
        .route("/calendar/annual", get(annual))
        .route("/absences", get(list_absences).post(declare_absence))
        .route("/absences/{id}", get(absence))
        .route("/absences/{id}/covers", put(assign_cover))
        .route("/absences/{id}/auto-cover", post(auto_cover))
        .route("/absences/{id}/period", post(plan_period))
        .route("/absences/{id}/advice", post(assistant::substitute_advice))
        .route("/teachers/{id}/week", get(teachers::week))
        .route("/teachers/{id}/proposals", get(teachers::proposals))
        .route("/teachers/{id}/proposals/answer", post(teachers::answer))
        .route(
            "/constraints",
            get(assistant::list_constraints).post(assistant::add_constraint),
        )
        .route("/constraints/{id}", delete(assistant::delete_constraint))
        .route("/instance/import", post(assistant::import_school))
        .route("/what-if", post(assistant::what_if))
        .route(
            "/assistant/propose-constraint",
            post(assistant::propose_constraint),
        )
        .route(
            "/assistant/explain-conflict",
            post(assistant::explain_conflict),
        )
        .route("/assistant/what-if", post(assistant::what_if_advice))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            invalidate_cache_on_write,
        ));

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
            AppError::Solve(SolveError::Unavailable { .. }) | AppError::Unavailable(_) => {
                StatusCode::SERVICE_UNAVAILABLE
            }
            AppError::Upstream(_) => StatusCode::BAD_GATEWAY,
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

pub(crate) type ApiResult<T> = Result<Json<T>, ApiError>;

/// Every successful write clears the cache: cached reads (calendar, annual
/// volumes, absences) depend on almost everything.
async fn invalidate_cache_on_write(
    State(s): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let write = !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    let res = next.run(req).await;
    if write && res.status().is_success() {
        s.cache.invalidate_all().await;
    }
    res
}

#[derive(Serialize, utoipa::ToSchema)]
struct Health {
    status: String,
    solver: String,
    /// `memory`, `redis` or `disabled`.
    cache: String,
    /// The AI assistant is configured.
    assistant: bool,
}

#[utoipa::path(get, path = "/health", responses((status = 200, body = Health)))]
async fn health(State(s): State<AppState>) -> Json<Health> {
    Json(Health {
        status: "ok".into(),
        solver: s.backend.name().into(),
        cache: s.cache.kind().into(),
        assistant: s.assistant.is_some(),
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
#[into_params(parameter_in = Query)]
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

#[derive(Serialize, Deserialize, utoipa::ToSchema)]
struct CalendarDay {
    date: chrono::NaiveDate,
    kind: DayKind,
    label: Option<String>,
}

#[derive(Serialize, Deserialize, utoipa::ToSchema)]
struct CalendarView {
    name: String,
    first_day: chrono::NaiveDate,
    last_day: chrono::NaiveDate,
    days: Vec<CalendarDay>,
    /// Lunar holidays still to confirm (labels).
    provisional: Vec<String>,
}

fn calendar_view(cal: &SchoolCalendar) -> CalendarView {
    // The timeline starts a few days before classes to show the staggered start.
    let from = cal
        .entries
        .iter()
        .map(|e| e.first)
        .filter(|d| *d < cal.first_day)
        .min()
        .unwrap_or(cal.first_day);
    // Most specific label first: a holiday inside a break shows its own name.
    let label = |date, kind: DayKind| {
        let wanted = match kind {
            DayKind::PublicHoliday => Some(edt_calendar::EntryKind::PublicHoliday),
            DayKind::ProvisionalHoliday => Some(edt_calendar::EntryKind::ProvisionalHoliday),
            DayKind::Exceptional => Some(edt_calendar::EntryKind::Exceptional),
            _ => None,
        };
        cal.entries
            .iter()
            .filter(|e| e.contains(date))
            .find(|e| wanted.is_none_or(|k| e.kind == k))
            .map(|e| e.label.clone())
    };
    CalendarView {
        name: cal.name.clone(),
        first_day: cal.first_day,
        last_day: cal.last_day,
        days: from
            .iter_days()
            .take_while(|d| *d <= cal.last_day)
            .map(|date| {
                let kind = cal.classify(date);
                CalendarDay {
                    date,
                    kind,
                    label: label(date, kind),
                }
            })
            .collect(),
        provisional: cal
            .entries
            .iter()
            .filter(|e| e.kind == edt_calendar::EntryKind::ProvisionalHoliday)
            .map(|e| e.label.clone())
            .collect(),
    }
}

/// Every day of the school year with its type (annual timeline).
#[utoipa::path(get, path = "/api/calendar", responses((status = 200, body = CalendarView)))]
async fn calendar(State(s): State<AppState>) -> ApiResult<CalendarView> {
    let view = s
        .cache
        .json("calendar", async {
            Ok::<_, AppError>(calendar_view(&annual::load_calendar(&s.store).await?))
        })
        .await?;
    Ok(Json(view))
}

/// "Ajouter un jour exceptionnel": a day off decided by the school.
#[utoipa::path(
    post,
    path = "/api/calendar/exceptional-days",
    request_body = ExceptionalDay,
    responses((status = 200, body = CalendarView), (status = 400, body = ApiErrorBody))
)]
async fn add_exceptional_day(
    State(s): State<AppState>,
    Json(day): Json<ExceptionalDay>,
) -> ApiResult<CalendarView> {
    let cal = annual::add_exceptional_day(&s.store, &day).await?;
    Ok(Json(calendar_view(&cal)))
}

/// Confirms a lunar holiday at its official date.
#[utoipa::path(
    post,
    path = "/api/calendar/holidays/confirm",
    request_body = HolidayConfirmation,
    responses((status = 200, body = CalendarView), (status = 400, body = ApiErrorBody))
)]
async fn confirm_holiday(
    State(s): State<AppState>,
    Json(c): Json<HolidayConfirmation>,
) -> ApiResult<CalendarView> {
    let cal = annual::confirm_holiday(&s.store, &c).await?;
    Ok(Json(calendar_view(&cal)))
}

/// Base week (and validated period versions) unfolded over the year:
/// volumes per class and subject, with lost hours by cause.
#[utoipa::path(
    get,
    path = "/api/calendar/annual",
    responses((status = 200, body = AnnualReport), (status = 404, body = ApiErrorBody))
)]
async fn annual(State(s): State<AppState>) -> ApiResult<AnnualReport> {
    // Official annual targets are not known yet (hour grids from the AREF):
    // the nominal volume of the week is the target meanwhile.
    let targets = BTreeMap::new();
    let report = s
        .cache
        .json("annual", annual::expand_calendar(&s.store, &targets))
        .await?;
    Ok(Json(report))
}

#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
struct DiffQuery {
    /// Version to compare with (default: the parent, else the previous one).
    against: Option<u32>,
}

/// What changed between two versions (moved sessions, teacher changes).
#[utoipa::path(
    get,
    path = "/api/timetables/{id}/diff",
    params(("id" = u32, Path, description = "Version id"), DiffQuery),
    responses((status = 200, body = VersionDiff), (status = 404, body = ApiErrorBody))
)]
async fn version_diff(
    State(s): State<AppState>,
    Path(id): Path<u32>,
    Query(q): Query<DiffQuery>,
) -> ApiResult<VersionDiff> {
    Ok(Json(
        annual::version_diff(&s.store, VersionId(id), q.against.map(VersionId)).await?,
    ))
}

/// All absences with their cover progress, most recent first.
#[utoipa::path(get, path = "/api/absences", responses((status = 200, body = Vec<AbsenceSummary>)))]
async fn list_absences(State(s): State<AppState>) -> ApiResult<Vec<AbsenceSummary>> {
    let list = s
        .cache
        .json("absences", annual::list_absences(&s.store))
        .await?;
    Ok(Json(list))
}

/// Declares an absence; it starts "to cover".
#[utoipa::path(
    post,
    path = "/api/absences",
    request_body = NewAbsence,
    responses((status = 200, body = AbsenceDetail), (status = 400, body = ApiErrorBody))
)]
async fn declare_absence(
    State(s): State<AppState>,
    Json(new): Json<NewAbsence>,
) -> ApiResult<AbsenceDetail> {
    Ok(Json(annual::declare_absence(&s.store, &new).await?))
}

/// Sessions to cover with their best options, or the period version.
#[utoipa::path(
    get,
    path = "/api/absences/{id}",
    params(("id" = u32, Path, description = "Absence id")),
    responses((status = 200, body = AbsenceDetail), (status = 404, body = ApiErrorBody))
)]
async fn absence(State(s): State<AppState>, Path(id): Path<u32>) -> ApiResult<AbsenceDetail> {
    Ok(Json(annual::absence_detail(&s.store, AbsenceId(id)).await?))
}

/// "Affecter": records who covers one session.
#[utoipa::path(
    put,
    path = "/api/absences/{id}/covers",
    params(("id" = u32, Path, description = "Absence id")),
    request_body = CoverChoice,
    responses(
        (status = 200, body = AbsenceDetail),
        (status = 400, body = ApiErrorBody),
        (status = 409, description = "Teacher not free, or absence covered by a period", body = ApiErrorBody)
    )
)]
async fn assign_cover(
    State(s): State<AppState>,
    Path(id): Path<u32>,
    Json(choice): Json<CoverChoice>,
) -> ApiResult<AbsenceDetail> {
    Ok(Json(
        annual::assign_cover(&s.store, AbsenceId(id), &choice).await?,
    ))
}

/// Gives every session still without a cover its best option.
#[utoipa::path(
    post,
    path = "/api/absences/{id}/auto-cover",
    params(("id" = u32, Path, description = "Absence id")),
    responses((status = 200, body = AbsenceDetail), (status = 409, body = ApiErrorBody))
)]
async fn auto_cover(State(s): State<AppState>, Path(id): Path<u32>) -> ApiResult<AbsenceDetail> {
    Ok(Json(annual::auto_cover(&s.store, AbsenceId(id)).await?))
}

/// Long absence: a substitute takes the lessons in a draft period version,
/// re-solved with minimal changes. Review the diff, then validate it.
#[utoipa::path(
    post,
    path = "/api/absences/{id}/period",
    params(("id" = u32, Path, description = "Absence id")),
    request_body = PeriodRequest,
    responses(
        (status = 200, body = AbsenceDetail),
        (status = 409, body = ApiErrorBody),
        (status = 422, description = "Infeasible: see detail", body = ApiErrorBody)
    )
)]
async fn plan_period(
    State(s): State<AppState>,
    Path(id): Path<u32>,
    Json(req): Json<PeriodRequest>,
) -> ApiResult<AbsenceDetail> {
    Ok(Json(
        annual::plan_long_absence(&s.store, s.backend.clone(), AbsenceId(id), &req).await?,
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
