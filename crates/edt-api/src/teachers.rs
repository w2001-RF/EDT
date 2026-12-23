//! Routes of the mobile app (phase 5): one teacher's week, the covers
//! proposed to them, and their answer.
//!
//! There is no sign-in yet: the teacher id comes from the path, so anyone
//! who can reach the API can answer for any teacher. Fine on the school's
//! network for a pilot; authentication is needed before wider use.

use crate::{ApiErrorBody, ApiResult, AppState};
use axum::Json;
use axum::extract::{Path, Query, State};
use edt_application::teacher::{self, Proposal, ProposalAnswer, ProposalOutcome, TeacherWeek};
use edt_domain::TeacherId;
use serde::Deserialize;

#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct WeekQuery {
    /// Any day of the week wanted (`2026-09-14`).
    date: chrono::NaiveDate,
}

/// "Ma journée" and "Semaine": the teacher's sessions from Monday to
/// Saturday of the week containing `date`, with covers and absences.
#[utoipa::path(
    get,
    path = "/api/teachers/{id}/week",
    params(("id" = u32, Path, description = "Teacher id"), WeekQuery),
    responses((status = 200, body = TeacherWeek), (status = 404, body = ApiErrorBody))
)]
pub async fn week(
    State(s): State<AppState>,
    Path(id): Path<u32>,
    Query(q): Query<WeekQuery>,
) -> ApiResult<TeacherWeek> {
    Ok(Json(
        teacher::teacher_week(&s.store, TeacherId(id), q.date).await?,
    ))
}

#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ProposalsQuery {
    /// Only sessions from this date (default: all).
    from: Option<chrono::NaiveDate>,
}

/// Covers proposed to the teacher and not answered yet, with why they were
/// chosen and the absent teacher's instructions.
#[utoipa::path(
    get,
    path = "/api/teachers/{id}/proposals",
    params(("id" = u32, Path, description = "Teacher id"), ProposalsQuery),
    responses((status = 200, body = Vec<Proposal>), (status = 404, body = ApiErrorBody))
)]
pub async fn proposals(
    State(s): State<AppState>,
    Path(id): Path<u32>,
    Query(q): Query<ProposalsQuery>,
) -> ApiResult<Vec<Proposal>> {
    Ok(Json(
        teacher::proposals(&s.store, TeacherId(id), q.from).await?,
    ))
}

/// "Accepter le remplacement" or "Je ne peux pas". Declining proposes the
/// session to the next option.
#[utoipa::path(
    post,
    path = "/api/teachers/{id}/proposals/answer",
    params(("id" = u32, Path, description = "Teacher id")),
    request_body = ProposalAnswer,
    responses(
        (status = 200, body = ProposalOutcome),
        (status = 409, description = "Not proposed to this teacher, or already accepted", body = ApiErrorBody)
    )
)]
pub async fn answer(
    State(s): State<AppState>,
    Path(id): Path<u32>,
    Json(answer): Json<ProposalAnswer>,
) -> ApiResult<ProposalOutcome> {
    Ok(Json(
        teacher::answer_proposal(&s.store, TeacherId(id), &answer).await?,
    ))
}
