//! The school's constraints, spreadsheet import and what-if scenarios.

use crate::use_cases::load_instance;
use crate::{AppError, AppResult, SchoolStore};
use edt_domain::{
    ConstraintId, ConstraintSpec, Instance, LessonId, RecordedConstraint, SchoolData,
    StoredConstraint, Timetable, TimetableDiff, VersionStatus,
};
use edt_solver::{SolveError, SolveStats, TimetableBackend};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;

// ------------------------------------------------------------- constraints

pub async fn list_constraints<S: SchoolStore>(store: &S) -> AppResult<Vec<StoredConstraint>> {
    Ok(store.all_constraints().await?)
}

/// References of `spec` that do not exist in `instance`, in French.
pub fn constraint_problems(instance: &Instance, spec: &ConstraintSpec) -> Vec<String> {
    let mut out = Vec::new();
    let mut teacher = |t| {
        if instance.teacher(t).is_none() {
            out.push(format!("enseignant inconnu {t}"));
        }
    };
    match spec {
        ConstraintSpec::TeacherUnavailable { teacher: t, .. }
        | ConstraintSpec::TeacherMaxGaps { teacher: t, .. } => teacher(*t),
        ConstraintSpec::SubjectInMorning { subject, .. } => {
            if instance.subject(*subject).is_none() {
                out.push(format!("matière inconnue {subject}"));
            }
        }
        ConstraintSpec::MaxDailyHours { class, subject, .. } => {
            if instance.class(*class).is_none() {
                out.push(format!("classe inconnue {class}"));
            }
            if instance.subject(*subject).is_none() {
                out.push(format!("matière inconnue {subject}"));
            }
        }
    }
    out
}

/// Records a constraint (typed by hand or confirmed from the assistant),
/// after checking that everything it names exists.
pub async fn add_constraint<S: SchoolStore>(
    store: &S,
    constraint: RecordedConstraint,
) -> AppResult<StoredConstraint> {
    let instance = load_instance(store).await?;
    let problems = constraint_problems(&instance, &constraint.spec);
    if !problems.is_empty() {
        return Err(AppError::BadRequest(problems.join("; ")));
    }
    let id = store.add_constraint(&constraint).await?;
    Ok(StoredConstraint { id, constraint })
}

pub async fn delete_constraint<S: SchoolStore>(store: &S, id: ConstraintId) -> AppResult<()> {
    Ok(store.delete_constraint(id).await?)
}

// ------------------------------------------------------------------ import

/// What an import wrote.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ImportReport {
    pub teachers: usize,
    pub rooms: usize,
    pub classes: usize,
    pub subjects: usize,
    pub lessons: usize,
    pub constraints: usize,
    /// Timetable versions and absences removed with the old data.
    pub versions_removed: usize,
    pub absences_removed: usize,
}

/// Replaces the school with `data` (spreadsheet import). Refused when the
/// data is inconsistent, and when a validated version exists unless
/// `replace` is set: the published timetables would be lost.
pub async fn import_school<S: SchoolStore>(
    store: &S,
    data: &SchoolData,
    replace: bool,
) -> AppResult<ImportReport> {
    let problems = data.problems();
    if !problems.is_empty() {
        return Err(AppError::BadRequest(format!(
            "{} problème(s) : {}",
            problems.len(),
            problems.join("; ")
        )));
    }
    let versions = store.list_versions().await?;
    if !replace
        && versions
            .iter()
            .any(|v| v.status == VersionStatus::Validated)
    {
        return Err(AppError::Conflict(
            "des versions validées existent : relancer l'import avec replace=true pour les \
             supprimer"
                .into(),
        ));
    }
    let absences = store.all_absences().await?.len();
    store.replace_school_data(data).await?;
    Ok(ImportReport {
        teachers: data.teachers.len(),
        rooms: data.rooms.len(),
        classes: data.classes.len(),
        subjects: data.subjects.len(),
        lessons: data.lessons.len(),
        constraints: data.constraints.len(),
        versions_removed: versions.len(),
        absences_removed: absences,
    })
}

// ----------------------------------------------------------------- what-if

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct WhatIfRequest {
    /// Constraints added for the scenario (not recorded).
    #[serde(default)]
    pub add: Vec<ConstraintSpec>,
    /// Recorded constraints left out of the scenario.
    #[serde(default)]
    pub remove: Vec<ConstraintId>,
    /// Solver time limit in seconds (default 30).
    pub time_limit_s: Option<u64>,
}

/// Why a scenario has no timetable.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Conflict {
    pub reason: String,
    /// Lessons that cannot all be placed together.
    pub lessons: Vec<LessonId>,
    /// Indexes in `WhatIfResult::constraints` of the constraints involved.
    pub constraints: Vec<usize>,
}

/// Result of a scenario, compared with the latest base version. Nothing is
/// saved.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct WhatIfResult {
    pub feasible: bool,
    /// Constraints of the scenario, in the order the solver saw them.
    pub constraints: Vec<ConstraintSpec>,
    pub stats: Option<SolveStats>,
    /// Changes from the latest base version (none when there is no version).
    pub diff: Option<TimetableDiff>,
    pub timetable: Option<Timetable>,
    pub conflict: Option<Conflict>,
}

/// `run_what_if`: solves the week with the scenario's constraints and as
/// few changes as possible from the timetable in use, without saving.
pub async fn what_if<S: SchoolStore>(
    store: &S,
    backend: Arc<dyn TimetableBackend>,
    request: &WhatIfRequest,
) -> AppResult<WhatIfResult> {
    let mut instance = load_instance(store).await?;
    for spec in &request.add {
        let problems = constraint_problems(&instance, spec);
        if !problems.is_empty() {
            return Err(AppError::BadRequest(problems.join("; ")));
        }
    }
    let stored = store.all_constraints().await?;
    for id in &request.remove {
        if !stored.iter().any(|c| c.id == *id) {
            return Err(AppError::BadRequest(format!("contrainte inconnue {id}")));
        }
    }
    instance.constraints = stored
        .into_iter()
        .filter(|c| !request.remove.contains(&c.id))
        .map(|c| c.constraint.spec)
        .chain(request.add.iter().cloned())
        .collect();

    let base = store.latest_version().await?;
    let base_tt = base
        .as_ref()
        .map(|v| v.timetable.clone())
        .unwrap_or_default();
    let base_instance = match &base {
        Some(v) => instance.with_overrides(&v.overrides),
        None => instance.clone(),
    };
    let user_pins = Timetable {
        placements: base_tt
            .placements
            .iter()
            .filter(|p| p.pinned)
            .cloned()
            .collect(),
    };
    let time_limit = Duration::from_secs(request.time_limit_s.unwrap_or(30).clamp(1, 600));

    let scenario = base_instance.clone();
    let hint = base_tt.clone();
    let solved = tokio::task::spawn_blocking(move || {
        edt_repair::solve_minimal_change(backend.as_ref(), &scenario, &hint, user_pins, time_limit)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;

    let constraints = base_instance.constraints.clone();
    match solved {
        Ok((timetable, stats)) => {
            let diff = base.as_ref().map(|_| {
                edt_domain::diff::diff((&base_instance, &base_tt), (&base_instance, &timetable))
            });
            Ok(WhatIfResult {
                feasible: true,
                constraints,
                stats: Some(stats),
                diff,
                timetable: Some(timetable),
                conflict: None,
            })
        }
        Err(SolveError::Infeasible {
            reason,
            lessons,
            constraints: core,
        }) => Ok(WhatIfResult {
            feasible: false,
            constraints,
            stats: None,
            diff: None,
            timetable: None,
            conflict: Some(Conflict {
                reason,
                lessons,
                constraints: core,
            }),
        }),
        Err(SolveError::Timeout) => Ok(WhatIfResult {
            feasible: false,
            constraints,
            stats: None,
            diff: None,
            timetable: None,
            conflict: Some(Conflict {
                reason: "aucune solution trouvée dans le temps imparti".into(),
                lessons: vec![],
                constraints: vec![],
            }),
        }),
        Err(e) => Err(e.into()),
    }
}
