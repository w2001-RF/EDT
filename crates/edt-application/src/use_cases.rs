use crate::{AppError, AppResult, SchoolStore};
use edt_calendar::{SchoolCalendar, VolumeGap};
use edt_domain::{ClassId, Instance, SubjectId, Timetable, TimetableVersion, VersionId};
use edt_solver::{SolveParams, SolveStats, TimetableBackend};
use edt_validator::Violation;
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Loads the full problem instance from storage.
pub async fn load_instance<S: SchoolStore>(store: &S) -> AppResult<Instance> {
    Ok(Instance {
        grid: None,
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
pub struct GenerationReport {
    pub version: VersionId,
    pub label: String,
    pub stats: SolveStats,
    pub placed: usize,
    pub pinned_kept: usize,
    pub violations: Vec<Violation>,
}

/// `GenerateWeeklyTimetable`: solves the weekly timetable, keeping the
/// pinned placements of the latest version, validates it and saves it as a
/// new version.
pub async fn generate_weekly<S: SchoolStore>(
    store: &S,
    backend: Arc<dyn TimetableBackend>,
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
    let next_number = previous.as_ref().map_or(1, |v| v.id.0 + 1);
    let params = SolveParams {
        fixed,
        ..Default::default()
    };

    // Solving is CPU-bound: keep it off the async executor.
    let (solution, instance) = tokio::task::spawn_blocking(move || {
        let solution = backend.solve(&instance, &params);
        (solution, instance)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;
    let solution = solution?;

    let violations = edt_validator::validate(&instance, &solution.timetable);
    let label = format!("v{next_number}");
    let version = store
        .save_version(&label, solution.stats.backend, &solution.timetable)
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

#[derive(Debug, Clone, Serialize)]
pub struct VolumeLine {
    pub class: ClassId,
    pub subject: SubjectId,
    pub planned_minutes: u32,
}

#[derive(Debug, Clone, Serialize)]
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
        version: version.id,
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
