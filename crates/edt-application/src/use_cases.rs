use crate::{AppError, AppResult, SchoolStore};
use edt_calendar::{SchoolCalendar, VolumeGap};
use edt_domain::{
    ClassId, Instance, LessonId, NewVersion, Placement, RoomId, Slot, SubjectId, Timetable,
    TimetableVersion, VersionId, VersionStatus,
};
use edt_solver::{SolveParams, SolveStats, TimetableBackend};
use edt_validator::Violation;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

/// Loads the full problem instance from storage.
pub async fn load_instance<S: SchoolStore>(store: &S) -> AppResult<Instance> {
    Ok(Instance {
        // Clients draw the grid from this (times, closed afternoons).
        grid: Some(edt_domain::SlotGrid::ecole_plus()),
        teachers: store.all_teachers().await?,
        rooms: store.all_rooms().await?,
        classes: store.all_classes().await?,
        subjects: store.all_subjects().await?,
        lessons: store.all_lessons().await?,
        constraints: store
            .all_constraints()
            .await?
            .into_iter()
            .map(|c| c.spec)
            .collect(),
    })
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct GenerationReport {
    pub version: VersionId,
    pub label: String,
    pub stats: SolveStats,
    pub placed: usize,
    pub pinned_kept: usize,
    pub violations: Vec<Violation>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct GenerateOptions {
    /// Solver time limit in seconds (default 60).
    pub time_limit_s: Option<u64>,
}

/// `GenerateWeeklyTimetable`: solves the weekly timetable, keeping the
/// pinned placements of the latest version and using it as a hint, then
/// validates the result and saves it as a new draft version.
pub async fn generate_weekly<S: SchoolStore>(
    store: &S,
    backend: Arc<dyn TimetableBackend>,
    options: &GenerateOptions,
) -> AppResult<GenerationReport> {
    let instance = load_instance(store).await?;
    let previous = store.latest_version().await?;
    let fixed = Timetable {
        placements: previous
            .iter()
            .flat_map(|v| v.timetable.placements.iter().filter(|p| p.pinned).cloned())
            .collect(),
    };
    let pinned_kept = fixed.placements.len();
    let hint = previous.map(|v| v.timetable).unwrap_or_default();
    let label = format!("v{}", store.list_versions().await?.len() + 1);
    let params = SolveParams {
        time_limit: Duration::from_secs(options.time_limit_s.unwrap_or(60).clamp(1, 3600)),
        fixed,
        hint,
    };

    // Solving is CPU-bound (or waits on the runner): keep it off the async executor.
    let (solution, instance) = tokio::task::spawn_blocking(move || {
        let solution = backend.solve(&instance, &params);
        (solution, instance)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;
    let solution = solution?;

    let violations = edt_validator::validate(&instance, &solution.timetable);
    let version = store
        .save_version(
            &NewVersion {
                label: label.clone(),
                backend: solution.stats.backend.to_owned(),
                solve_ms: Some(solution.stats.elapsed_ms),
                soft_penalty: Some(solution.stats.soft_penalty),
            },
            &solution.timetable,
        )
        .await?;
    Ok(GenerationReport {
        version,
        label,
        placed: solution.timetable.placements.len(),
        stats: solution.stats,
        pinned_kept,
        violations,
    })
}

/// Latest saved timetable version.
pub async fn latest_timetable<S: SchoolStore>(store: &S) -> AppResult<TimetableVersion> {
    store.latest_version().await?.ok_or(AppError::NoVersion)
}

/// A version with its hard-constraint check, as shown in "Semaine type".
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VersionView {
    pub version: TimetableVersion,
    pub violations: Vec<Violation>,
}

pub async fn version_view<S: SchoolStore>(
    store: &S,
    id: Option<VersionId>,
) -> AppResult<VersionView> {
    let version = match id {
        Some(id) => store.version(id).await?,
        None => latest_timetable(store).await?,
    };
    let instance = load_instance(store).await?;
    let violations = edt_validator::validate(&instance, &version.timetable);
    Ok(VersionView {
        version,
        violations,
    })
}

/// A manual change to one session of a draft.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlacementEdit {
    /// New start slot (unchanged if absent).
    pub start: Option<Slot>,
    /// New room (unchanged if absent).
    pub room: Option<RoomId>,
    /// Pin or unpin (unchanged if absent).
    pub pinned: Option<bool>,
}

/// Moves and/or pins a session of a draft version. The change is saved even
/// if it breaks a hard constraint, so the user sees the violations and can
/// fix them; validation of the version is then refused.
pub async fn edit_placement<S: SchoolStore>(
    store: &S,
    id: VersionId,
    lesson: LessonId,
    edit: &PlacementEdit,
) -> AppResult<VersionView> {
    let version = store.version(id).await?;
    if version.info.status != VersionStatus::Draft {
        return Err(AppError::Conflict(format!(
            "{} is validated and can no longer be edited",
            version.info.label
        )));
    }
    let current = version
        .timetable
        .placements
        .iter()
        .find(|p| p.lesson == lesson)
        .ok_or_else(|| {
            AppError::BadRequest(format!("{lesson} is not in {}", version.info.label))
        })?;
    let updated = Placement {
        lesson,
        start: edit.start.unwrap_or(current.start),
        room: edit.room.unwrap_or(current.room),
        pinned: edit.pinned.unwrap_or(current.pinned),
    };
    store.update_placement(id, &updated).await?;
    version_view(store, Some(id)).await
}

/// Freezes a draft. Refused while hard constraints are violated.
pub async fn validate_version<S: SchoolStore>(store: &S, id: VersionId) -> AppResult<VersionView> {
    let view = version_view(store, Some(id)).await?;
    if !view.violations.is_empty() {
        return Err(AppError::Conflict(format!(
            "{} still violates {} hard constraint(s)",
            view.version.info.label,
            view.violations.len()
        )));
    }
    store.set_status(id, VersionStatus::Validated).await?;
    version_view(store, Some(id)).await
}

/// The school as a FET file (pinned sessions of the latest version locked),
/// to compare our engine with FET run from the command line.
pub async fn export_fet<S: SchoolStore>(store: &S) -> AppResult<String> {
    let instance = load_instance(store).await?;
    let latest = store.latest_version().await?;
    Ok(crate::fet::to_fet(
        &instance,
        "École Plus",
        latest.as_ref().map(|v| &v.timetable),
    ))
}

/// CSV export of one class's week (semicolon-separated, opens in Excel FR).
pub async fn export_class_csv<S: SchoolStore>(
    store: &S,
    id: VersionId,
    class: ClassId,
) -> AppResult<String> {
    let version = store.version(id).await?;
    let instance = load_instance(store).await?;
    let grid = instance.grid();
    let class_code = instance
        .class(class)
        .map(|c| c.code.clone())
        .ok_or_else(|| AppError::BadRequest(format!("unknown {class}")))?;
    let mut rows: Vec<_> = version
        .timetable
        .placements
        .iter()
        .filter_map(|p| Some((p, instance.lesson(p.lesson).filter(|l| l.class == class)?)))
        .collect();
    rows.sort_by_key(|(p, _)| p.start);
    let mut out =
        String::from("\u{feff}Classe;Jour;Début;Durée (h);Matière;Enseignant;Salle;Épinglée\n");
    for (p, l) in rows {
        let day = ["Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi"]
            [usize::from(p.start.day.index())];
        let _ = writeln!(
            out,
            "{};{};{};{};{};{};{};{}",
            class_code,
            day,
            grid.start_label(p.start).unwrap_or_default(),
            l.duration,
            instance.subject(l.subject).map_or("?", |s| s.name.as_str()),
            instance.teacher(l.teacher).map_or("?", |t| t.name.as_str()),
            instance.room(p.room).map_or("?", |r| r.name.as_str()),
            if p.pinned { "oui" } else { "non" },
        );
    }
    Ok(out)
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VolumeLine {
    pub class: ClassId,
    pub subject: SubjectId,
    pub planned_minutes: u32,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AnnualReport {
    pub version: VersionId,
    pub teaching_days: usize,
    pub sessions: usize,
    pub volumes: Vec<VolumeLine>,
    pub deficits: Vec<VolumeGap>,
}

/// `ExpandCalendar`: unfolds the latest weekly timetable over the year and
/// compares the volumes with the targets (minutes per class and subject).
pub async fn expand_calendar<S: SchoolStore>(
    store: &S,
    calendar: &SchoolCalendar,
    targets: &BTreeMap<(ClassId, SubjectId), u32>,
) -> AppResult<AnnualReport> {
    let instance = load_instance(store).await?;
    let version = latest_timetable(store).await?;
    let sessions = edt_calendar::expand(calendar, &instance, &version.timetable);
    let volume = edt_calendar::annual_volume(&instance, &sessions);
    Ok(AnnualReport {
        version: version.info.id,
        teaching_days: calendar.days().filter(|(_, k)| k.is_teaching()).count(),
        sessions: sessions.len(),
        deficits: edt_calendar::deficits(targets, &volume),
        volumes: volume
            .into_iter()
            .map(|((class, subject), planned_minutes)| VolumeLine {
                class,
                subject,
                planned_minutes,
            })
            .collect(),
    })
}
