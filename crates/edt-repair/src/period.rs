//! Long absences: a temporary teacher takes every lesson of the absent
//! teacher for a period, and the week is re-solved with minimal changes.

use crate::minimal::solve_minimal_change;
use edt_domain::{Instance, LessonId, Placement, TeacherId, TeacherOverride, Timetable};
use edt_solver::{SolveError, SolveStats, TimetableBackend};
use serde::Serialize;
use std::collections::HashSet;
use std::time::Duration;

/// How the period version was obtained, from least to most disruptive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ReplanStrategy {
    /// The substitute takes the same slots: nothing moves.
    SameSlots,
    /// Only the absent teacher's lessons moved; everything else was pinned.
    MovedAbsentLessons,
    /// Other lessons had to move too, with as few changes as possible.
    MinimalChange,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Replan {
    pub timetable: Timetable,
    /// Lessons of the absent teacher, now taught by the substitute.
    pub overrides: Vec<TeacherOverride>,
    pub strategy: ReplanStrategy,
    /// Solver statistics, when a solve was needed.
    pub stats: Option<SolveStats>,
}

/// Builds the week of the period during which `substitute` replaces
/// `absent`. `instance` and `base` are the week in effect; the substitute
/// must be one of `instance.teachers`.
///
/// Three attempts, the first that succeeds wins: same slots; re-solve with
/// every other session pinned; re-solve with only the user's pins kept and a
/// penalty per moved session.
pub fn replan_for_substitute(
    backend: &dyn TimetableBackend,
    instance: &Instance,
    base: &Timetable,
    absent: TeacherId,
    substitute: TeacherId,
    time_limit: Duration,
) -> Result<Replan, SolveError> {
    if instance.teacher(substitute).is_none() {
        return Err(SolveError::invalid(format!(
            "unknown substitute {substitute}"
        )));
    }
    let overrides: Vec<TeacherOverride> = instance
        .lessons
        .iter()
        .filter(|l| l.teacher == absent)
        .map(|l| TeacherOverride {
            lesson: l.id,
            teacher: substitute,
        })
        .collect();
    let moved: HashSet<LessonId> = overrides.iter().map(|o| o.lesson).collect();
    let period = instance.with_overrides(&overrides);

    if edt_validator::validate(&period, base).is_empty() {
        return Ok(Replan {
            timetable: base.clone(),
            overrides,
            strategy: ReplanStrategy::SameSlots,
            stats: None,
        });
    }

    let pin = |p: &Placement| Placement {
        pinned: true,
        ..p.clone()
    };
    let others_pinned = Timetable {
        placements: base
            .placements
            .iter()
            .filter(|p| !moved.contains(&p.lesson))
            .map(pin)
            .collect(),
    };
    let (timetable, stats, strategy) =
        match solve_minimal_change(backend, &period, base, others_pinned, time_limit) {
            Ok((t, s)) => (t, s, ReplanStrategy::MovedAbsentLessons),
            Err(SolveError::Infeasible { .. } | SolveError::Timeout) => {
                let user_pins = Timetable {
                    placements: base
                        .placements
                        .iter()
                        .filter(|p| p.pinned)
                        .cloned()
                        .collect(),
                };
                let (t, s) = solve_minimal_change(backend, &period, base, user_pins, time_limit)?;
                (t, s, ReplanStrategy::MinimalChange)
            }
            Err(e) => return Err(e),
        };
    Ok(Replan {
        timetable,
        overrides,
        strategy,
        stats: Some(stats),
    })
}
