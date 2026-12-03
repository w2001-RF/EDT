//! Long absences: a temporary teacher takes every lesson of the absent
//! teacher for a period, and the week is re-solved with minimal changes.

use edt_domain::{Instance, LessonId, Placement, TeacherId, TeacherOverride, Timetable};
use edt_solver::{SolveError, SolveParams, SolveStats, TimetableBackend};
use serde::Serialize;
use std::collections::HashSet;
use std::time::Duration;

/// Penalty per moved session in the minimal-change re-solve. Far above the
/// built-in preferences, so moving one session is never worth a better
/// spread.
pub const CHANGE_PENALTY: u32 = 1_000;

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
    let others_pinned = SolveParams {
        time_limit,
        fixed: Timetable {
            placements: base
                .placements
                .iter()
                .filter(|p| !moved.contains(&p.lesson))
                .map(pin)
                .collect(),
        },
        hint: base.clone(),
        change_penalty: CHANGE_PENALTY,
    };
    let attempt = match backend.solve(&period, &others_pinned) {
        Ok(s) => Some((s, ReplanStrategy::MovedAbsentLessons)),
        Err(SolveError::Infeasible { .. } | SolveError::Timeout) => None,
        Err(e) => return Err(e),
    };
    let (solution, strategy) = match attempt {
        Some(found) => found,
        None => {
            let minimal = SolveParams {
                fixed: Timetable {
                    placements: base
                        .placements
                        .iter()
                        .filter(|p| p.pinned)
                        .cloned()
                        .collect(),
                },
                ..others_pinned
            };
            (
                backend.solve(&period, &minimal)?,
                ReplanStrategy::MinimalChange,
            )
        }
    };

    // Keep the user's pins; the pins added for the solve are not theirs.
    let user_pins: HashSet<LessonId> = base
        .placements
        .iter()
        .filter(|p| p.pinned)
        .map(|p| p.lesson)
        .collect();
    let timetable = Timetable {
        placements: solution
            .timetable
            .placements
            .into_iter()
            .map(|p| Placement {
                pinned: user_pins.contains(&p.lesson),
                ..p
            })
            .collect(),
    };
    // Report the school's soft penalty only, without the change penalties
    // added for this solve (CP-SAT counts them in its objective).
    let moved_count = timetable
        .placements
        .iter()
        .filter(|p| {
            !base
                .placements
                .iter()
                .any(|b| b.lesson == p.lesson && b.start == p.start && b.room == p.room)
        })
        .count() as u64;
    let mut stats = solution.stats;
    stats.soft_penalty = stats
        .soft_penalty
        .saturating_sub(moved_count * u64::from(CHANGE_PENALTY));
    Ok(Replan {
        timetable,
        overrides,
        strategy,
        stats: Some(stats),
    })
}
