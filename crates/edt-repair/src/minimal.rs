//! Re-solving a week while changing as little as possible of a timetable
//! already in use (long absences, what-if scenarios).

use edt_domain::{Instance, LessonId, Placement, Timetable};
use edt_solver::{SolveError, SolveParams, SolveStats, TimetableBackend};
use std::collections::HashSet;
use std::time::Duration;

/// Penalty per moved session in the minimal-change re-solve. Far above the
/// built-in preferences, so moving one session is never worth a better
/// spread.
pub const CHANGE_PENALTY: u32 = 1_000;

/// Solves `instance` starting from `base`, with `fixed` placements kept
/// and a penalty per session that leaves its `base` slot or room.
///
/// The returned timetable keeps the pins of `base` only (the pins in
/// `fixed` are the caller's solving device, not the user's), and the
/// returned soft penalty excludes the change penalties.
pub fn solve_minimal_change(
    backend: &dyn TimetableBackend,
    instance: &Instance,
    base: &Timetable,
    fixed: Timetable,
    time_limit: Duration,
) -> Result<(Timetable, SolveStats), SolveError> {
    let params = SolveParams {
        time_limit,
        fixed,
        hint: base.clone(),
        change_penalty: CHANGE_PENALTY,
    };
    let solution = backend.solve(instance, &params)?;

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
    let moved = moved_count(base, &timetable);
    let mut stats = solution.stats;
    stats.soft_penalty = stats
        .soft_penalty
        .saturating_sub(moved * u64::from(CHANGE_PENALTY));
    Ok((timetable, stats))
}

/// Sessions of `after` not at the same slot and room in `before`.
pub fn moved_count(before: &Timetable, after: &Timetable) -> u64 {
    after
        .placements
        .iter()
        .filter(|p| {
            !before
                .placements
                .iter()
                .any(|b| b.lesson == p.lesson && b.start == p.start && b.room == p.room)
        })
        .count() as u64
}
