//! Routes of phase 3: the school's constraints, spreadsheet import,
//! what-if scenarios and the AI assistant (forwarded to `ai-service`).

use crate::{ApiError, ApiErrorBody, ApiResult, AppState};
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use edt_application::assistant::{
    self, AssistantClient, ConstraintProposal, ExplainConflictRequest, Explanation, Lang,
    ProposeConstraintRequest, SubstituteAdvice, WhatIfAdvice, WhatIfQuestion,
};
use edt_application::school::{self, ImportReport, WhatIfRequest, WhatIfResult};
use edt_application::{AppError, AppResult};
use edt_domain::{AbsenceId, ConstraintId, RecordedConstraint, SchoolData, StoredConstraint};
use serde::Deserialize;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

// ---------------------------------------------------------------- client

/// Calls `POST {base}/v1/{tool}` on the AI service with a JSON payload.
pub struct HttpAssistant {
    base: String,
    http: reqwest::Client,
}

impl HttpAssistant {
    pub fn new(base: &str, timeout: Duration) -> Result<Self, reqwest::Error> {
        Ok(Self {
            base: base.trim_end_matches('/').to_owned(),
            http: reqwest::Client::builder().timeout(timeout).build()?,
        })
    }
}

impl AssistantClient for HttpAssistant {
    fn call(
        &self,
        tool: &'static str,
        payload: serde_json::Value,
    ) -> Pin<Box<dyn Future<Output = AppResult<serde_json::Value>> + Send + '_>> {
        Box::pin(async move {
            let url = format!("{}/v1/{tool}", self.base);
            let res = self
                .http
                .post(&url)
                .json(&payload)
                .send()
                .await
                .map_err(|e| AppError::Unavailable(format!("service IA injoignable : {e}")))?;
            let status = res.status();
            if !status.is_success() {
                // FastAPI puts the reason in `detail`.
                let body: serde_json::Value = res.json().await.unwrap_or_default();
                let detail = body
                    .get("detail")
                    .map(|d| d.as_str().map_or_else(|| d.to_string(), str::to_owned))
                    .unwrap_or_else(|| status.to_string());
                return Err(if status == reqwest::StatusCode::SERVICE_UNAVAILABLE {
                    AppError::Unavailable(detail)
                } else {
                    AppError::Upstream(detail)
                });
            }
            res.json()
                .await
                .map_err(|e| AppError::Upstream(format!("réponse illisible : {e}")))
        })
    }
}

fn ai(s: &AppState) -> Result<Arc<dyn AssistantClient>, ApiError> {
    s.assistant.clone().ok_or_else(|| {
        ApiError::from(AppError::Unavailable(
            "assistant IA non configuré (ai_service_url)".into(),
        ))
    })
}

// ----------------------------------------------------------- constraints

/// The school's constraints, in the order the solver sees them.
#[utoipa::path(
    get,
    path = "/api/constraints",
    responses((status = 200, body = Vec<StoredConstraint>))
)]
pub(crate) async fn list_constraints(
    State(s): State<AppState>,
) -> ApiResult<Vec<StoredConstraint>> {
    Ok(Json(school::list_constraints(&s.store).await?))
}

/// Records a constraint (typed by hand, or confirmed from the assistant
/// with `from_ai` and the original sentence in `source_text`).
#[utoipa::path(
    post,
    path = "/api/constraints",
    request_body = RecordedConstraint,
    responses((status = 200, body = StoredConstraint), (status = 400, body = ApiErrorBody))
)]
pub(crate) async fn add_constraint(
    State(s): State<AppState>,
    Json(c): Json<RecordedConstraint>,
) -> ApiResult<StoredConstraint> {
    Ok(Json(school::add_constraint(&s.store, c).await?))
}

#[utoipa::path(
    delete,
    path = "/api/constraints/{id}",
    params(("id" = u32, Path, description = "Constraint id")),
    responses((status = 204), (status = 404, body = ApiErrorBody))
)]
pub(crate) async fn delete_constraint(
    State(s): State<AppState>,
    Path(id): Path<u32>,
) -> Result<StatusCode, ApiError> {
    school::delete_constraint(&s.store, ConstraintId(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- import

#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ImportQuery {
    /// Also delete validated versions (default false: refused with 409).
    #[serde(default)]
    replace: bool,
}

/// Replaces the school's data (teachers, rooms, classes, subjects, lessons,
/// constraints) with an import from `data-pipelines`. Timetable versions
/// and absences are deleted; the calendar is kept.
#[utoipa::path(
    post,
    path = "/api/instance/import",
    params(ImportQuery),
    request_body = SchoolData,
    responses(
        (status = 200, body = ImportReport),
        (status = 400, description = "Inconsistent data", body = ApiErrorBody),
        (status = 409, description = "Validated versions exist", body = ApiErrorBody)
    )
)]
pub(crate) async fn import_school(
    State(s): State<AppState>,
    Query(q): Query<ImportQuery>,
    Json(data): Json<SchoolData>,
) -> ApiResult<ImportReport> {
    Ok(Json(
        school::import_school(&s.store, &data, q.replace).await?,
    ))
}

// --------------------------------------------------------------- what-if

/// Solves a modified scenario without saving it, with as few changes as
/// possible from the latest base version.
#[utoipa::path(
    post,
    path = "/api/what-if",
    request_body = WhatIfRequest,
    responses((status = 200, body = WhatIfResult), (status = 400, body = ApiErrorBody))
)]
pub(crate) async fn what_if(
    State(s): State<AppState>,
    Json(req): Json<WhatIfRequest>,
) -> ApiResult<WhatIfResult> {
    Ok(Json(
        school::what_if(&s.store, s.backend.clone(), &req).await?,
    ))
}

// ------------------------------------------------------------- assistant

/// Plain sentence -> typed constraint, shown for confirmation (not recorded).
#[utoipa::path(
    post,
    path = "/api/assistant/propose-constraint",
    request_body = ProposeConstraintRequest,
    responses(
        (status = 200, body = ConstraintProposal),
        (status = 502, description = "Unusable answer from the AI service", body = ApiErrorBody),
        (status = 503, description = "Assistant not configured or unreachable", body = ApiErrorBody)
    )
)]
pub(crate) async fn propose_constraint(
    State(s): State<AppState>,
    Json(req): Json<ProposeConstraintRequest>,
) -> ApiResult<ConstraintProposal> {
    let ai = ai(&s)?;
    Ok(Json(
        assistant::propose_constraint(&s.store, ai.as_ref(), &req).await?,
    ))
}

/// Why the solver found no timetable, in plain words.
#[utoipa::path(
    post,
    path = "/api/assistant/explain-conflict",
    request_body = ExplainConflictRequest,
    responses((status = 200, body = Explanation), (status = 503, body = ApiErrorBody))
)]
pub(crate) async fn explain_conflict(
    State(s): State<AppState>,
    Json(req): Json<ExplainConflictRequest>,
) -> ApiResult<Explanation> {
    let ai = ai(&s)?;
    Ok(Json(
        assistant::explain_conflict(&s.store, ai.as_ref(), &req).await?,
    ))
}

/// Runs a what-if scenario and summarises the differences.
#[utoipa::path(
    post,
    path = "/api/assistant/what-if",
    request_body = WhatIfQuestion,
    responses((status = 200, body = WhatIfAdvice), (status = 503, body = ApiErrorBody))
)]
pub(crate) async fn what_if_advice(
    State(s): State<AppState>,
    Json(q): Json<WhatIfQuestion>,
) -> ApiResult<WhatIfAdvice> {
    let ai = ai(&s)?;
    Ok(Json(
        assistant::run_what_if(&s.store, s.backend.clone(), ai.as_ref(), &q).await?,
    ))
}

#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct LangQuery {
    /// `fr` (default) or `ar`.
    #[serde(default)]
    #[param(inline)]
    lang: Lang,
}

/// Recommendation on the covers of a short absence, with draft
/// notifications. The reason of the absence is never sent to the AI.
#[utoipa::path(
    post,
    path = "/api/absences/{id}/advice",
    params(("id" = u32, Path, description = "Absence id"), LangQuery),
    responses(
        (status = 200, body = SubstituteAdvice),
        (status = 400, body = ApiErrorBody),
        (status = 503, body = ApiErrorBody)
    )
)]
pub(crate) async fn substitute_advice(
    State(s): State<AppState>,
    Path(id): Path<u32>,
    Query(q): Query<LangQuery>,
) -> ApiResult<SubstituteAdvice> {
    let ai = ai(&s)?;
    Ok(Json(
        assistant::suggest_substitutes(&s.store, ai.as_ref(), AbsenceId(id), q.lang).await?,
    ))
}
