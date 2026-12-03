//! Weekly timetable as a CP-SAT model.
//!
//! One Boolean per (lesson, start slot, compatible room). Hard rules: each
//! lesson exactly once; at most one lesson per class, teacher and room in
//! each slot. Each hard constraint entered by the school is guarded by an
//! assumption literal, so an infeasible model returns the conflicting ones.

use super::proto::{CpModelProto, ModelBuilder, PartialVariableAssignment};
use crate::{SolveError, SolveParams};
use edt_domain::{
    ClassId, ConstraintSpec, HalfDay, Instance, LessonId, Placement, RoomId, Slot, Strength,
    SubjectId, TeacherId, Timetable, Weekday,
};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Weights of the built-in soft preferences.
#[derive(Debug, Clone)]
pub struct Weights {
    /// Same subject more than once a day for a class (per extra session).
    pub same_subject_same_day: i64,
    /// Session in the afternoon (mornings are preferred).
    pub afternoon: i64,
    /// Session on Saturday.
    pub saturday: i64,
}

impl Default for Weights {
    fn default() -> Self {
        Self {
            same_subject_same_day: 20,
            afternoon: 1,
            saturday: 2,
        }
    }
}

struct Option_ {
    var: i32,
    lesson: LessonId,
    class: ClassId,
    subject: SubjectId,
    teacher: TeacherId,
    duration: u8,
    start: Slot,
    room: RoomId,
    slots: Vec<Slot>,
    pinned: bool,
}

pub struct BuiltModel {
    pub proto: CpModelProto,
    options: Vec<Option_>,
    /// Assumption literal -> index in `Instance::constraints`.
    assumptions: HashMap<i32, usize>,
}

impl BuiltModel {
    pub fn decode(&self, solution: &[i64]) -> Timetable {
        let placements = self
            .options
            .iter()
            .filter(|o| solution.get(o.var as usize).copied() == Some(1))
            .map(|o| Placement {
                lesson: o.lesson,
                start: o.start,
                room: o.room,
                pinned: o.pinned,
            })
            .collect();
        Timetable { placements }
    }

    pub fn constraints_in_core(&self, core: &[i32]) -> Vec<usize> {
        let mut out: Vec<usize> = core
            .iter()
            .filter_map(|lit| self.assumptions.get(lit).copied())
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// Enforcement literals for a hard school constraint: an assumption literal
/// when explaining, nothing (always enforced) otherwise.
fn guard(
    m: &mut ModelBuilder,
    assumptions: &mut HashMap<i32, usize>,
    aux_hint: &mut Vec<(i32, i64)>,
    index: usize,
    explain: bool,
) -> Vec<i32> {
    if explain {
        let a = m.new_bool();
        assumptions.insert(a, index);
        aux_hint.push((a, 1));
        vec![a]
    } else {
        Vec::new()
    }
}

fn touches(
    grid_half: impl Fn(Slot) -> HalfDay,
    slots: &[Slot],
    day: Weekday,
    half: Option<HalfDay>,
) -> bool {
    slots
        .iter()
        .any(|s| s.day == day && half.is_none_or(|h| grid_half(*s) == h))
}

/// `explain`: guard each hard school constraint with an assumption literal.
/// Assumptions slow presolve down a lot, so the first solve runs without
/// them; they are only added to explain an infeasible result.
pub fn build(
    instance: &Instance,
    params: &SolveParams,
    weights: &Weights,
    explain: bool,
) -> Result<BuiltModel, SolveError> {
    let grid = instance.grid();
    let mut m = ModelBuilder::default();
    let mut options: Vec<Option_> = Vec::new();
    let pinned: HashMap<LessonId, &Placement> = params
        .fixed
        .placements
        .iter()
        .map(|p| (p.lesson, p))
        .collect();
    let hinted: HashSet<(LessonId, Slot, RoomId)> = params
        .hint
        .placements
        .iter()
        .map(|p| (p.lesson, p.start, p.room))
        .collect();
    let hinted_lessons: HashSet<LessonId> = hinted.iter().map(|h| h.0).collect();
    // Hint values of auxiliary variables, so the hint is complete.
    let mut aux_hint: Vec<(i32, i64)> = Vec::new();

    // 1. Decision variables, and "exactly one option per lesson".
    let mut no_option = Vec::new();
    for lesson in &instance.lessons {
        if instance.class(lesson.class).is_none() || instance.teacher(lesson.teacher).is_none() {
            return Err(SolveError::invalid(format!(
                "{} refers to an unknown class or teacher",
                lesson.id
            )));
        }
        let first = options.len();
        if let Some(p) = pinned.get(&lesson.id) {
            let slots = grid.block(p.start, lesson.duration).ok_or_else(|| {
                SolveError::invalid(format!("pinned {} is outside the grid", lesson.id))
            })?;
            let var = m.new_var(1, 1);
            options.push(Option_ {
                var,
                lesson: lesson.id,
                class: lesson.class,
                subject: lesson.subject,
                teacher: lesson.teacher,
                duration: lesson.duration,
                start: p.start,
                room: p.room,
                slots,
                pinned: true,
            });
        } else {
            let rooms: Vec<RoomId> = instance
                .compatible_rooms(lesson)
                .iter()
                .map(|r| r.id)
                .collect();
            for start in grid.open_slots() {
                let Some(slots) = grid.block(start, lesson.duration) else {
                    continue;
                };
                for &room in &rooms {
                    options.push(Option_ {
                        var: m.new_bool(),
                        lesson: lesson.id,
                        class: lesson.class,
                        subject: lesson.subject,
                        teacher: lesson.teacher,
                        duration: lesson.duration,
                        start,
                        room,
                        slots: slots.clone(),
                        pinned: false,
                    });
                }
            }
        }
        if options.len() == first {
            no_option.push(lesson.id);
        } else {
            m.exactly_one(options[first..].iter().map(|o| o.var).collect());
        }
    }
    if !no_option.is_empty() {
        return Err(SolveError::Infeasible {
            reason: format!(
                "{} lesson(s) have no compatible room (type or capacity)",
                no_option.len()
            ),
            lessons: no_option,
            constraints: Vec::new(),
        });
    }

    // 2. No overlap for classes, teachers and rooms.
    let mut by_class: BTreeMap<(ClassId, Slot), Vec<i32>> = BTreeMap::new();
    let mut by_teacher: BTreeMap<(TeacherId, Slot), Vec<i32>> = BTreeMap::new();
    let mut by_room: BTreeMap<(RoomId, Slot), Vec<i32>> = BTreeMap::new();
    for o in &options {
        for &s in &o.slots {
            by_class.entry((o.class, s)).or_default().push(o.var);
            by_teacher.entry((o.teacher, s)).or_default().push(o.var);
            by_room.entry((o.room, s)).or_default().push(o.var);
        }
    }
    for vars in by_class
        .into_values()
        .chain(by_teacher.into_values())
        .chain(by_room.into_values())
    {
        m.at_most_one(vars);
    }

    // 3. School constraints: hard ones behind assumption literals, soft ones in the objective.
    let mut assumptions = HashMap::new();
    let half = |s: Slot| grid.half_day(s);
    for (index, c) in instance.constraints.iter().enumerate() {
        match c {
            ConstraintSpec::TeacherUnavailable {
                teacher,
                day,
                half_day,
                strength,
            } => {
                let blocked: Vec<i32> = options
                    .iter()
                    .filter(|o| o.teacher == *teacher && touches(half, &o.slots, *day, *half_day))
                    .map(|o| o.var)
                    .collect();
                match strength {
                    Strength::Hard => {
                        let guard = guard(&mut m, &mut assumptions, &mut aux_hint, index, explain);
                        let terms: Vec<(i32, i64)> = blocked.iter().map(|v| (*v, 1)).collect();
                        m.linear(&terms, 0, 0, guard);
                    }
                    Strength::Soft { weight } => {
                        for v in blocked {
                            m.minimize_term(v, i64::from(*weight));
                        }
                    }
                }
            }
            ConstraintSpec::SubjectInMorning { subject, strength } => {
                let afternoon = options.iter().filter(|o| {
                    o.subject == *subject && grid.half_day(o.start) == HalfDay::Afternoon
                });
                match strength {
                    Strength::Hard => {
                        let guard = guard(&mut m, &mut assumptions, &mut aux_hint, index, explain);
                        let terms: Vec<(i32, i64)> = afternoon.map(|o| (o.var, 1)).collect();
                        m.linear(&terms, 0, 0, guard);
                    }
                    Strength::Soft { weight } => {
                        for o in afternoon {
                            m.minimize_term(o.var, i64::from(*weight));
                        }
                    }
                }
            }
            ConstraintSpec::MaxDailyHours {
                class,
                subject,
                max,
                strength,
            } => {
                let hard_guard = matches!(strength, Strength::Hard)
                    .then(|| guard(&mut m, &mut assumptions, &mut aux_hint, index, explain));
                for day in Weekday::ALL {
                    let terms: Vec<(i32, i64)> = options
                        .iter()
                        .filter(|o| {
                            o.class == *class && o.subject == *subject && o.start.day == day
                        })
                        .map(|o| (o.var, i64::from(o.duration)))
                        .collect();
                    if terms.is_empty() {
                        continue;
                    }
                    match (strength, &hard_guard) {
                        (Strength::Soft { weight }, _) => {
                            let hinted_hours: i64 = options
                                .iter()
                                .filter(|o| {
                                    o.class == *class
                                        && o.subject == *subject
                                        && o.start.day == day
                                        && hinted.contains(&(o.lesson, o.start, o.room))
                                })
                                .map(|o| i64::from(o.duration))
                                .sum();
                            let excess = m.new_var(0, 16);
                            aux_hint.push((excess, (hinted_hours - i64::from(*max)).clamp(0, 16)));
                            let mut t = terms;
                            t.push((excess, -1));
                            m.linear(&t, i64::MIN / 4, i64::from(*max), vec![]);
                            m.minimize_term(excess, i64::from(*weight));
                        }
                        (Strength::Hard, Some(g)) => {
                            m.linear(&terms, 0, i64::from(*max), g.clone())
                        }
                        (Strength::Hard, None) => unreachable!(),
                    }
                }
            }
            ConstraintSpec::TeacherMaxGaps {
                strength: Strength::Hard,
                ..
            } => {
                return Err(SolveError::invalid(
                    "TeacherMaxGaps cannot be a hard constraint yet: make it soft",
                ));
            }
            // Gap minimisation lands with the local-search improvement (roadmap phase 6).
            ConstraintSpec::TeacherMaxGaps { .. } => {}
        }
    }
    m.proto.assumptions = {
        let mut a: Vec<i32> = assumptions.keys().copied().collect();
        a.sort_unstable();
        a
    };

    // 4. Built-in preferences.
    let mut per_day: BTreeMap<(ClassId, SubjectId, Weekday), Vec<i32>> = BTreeMap::new();
    for o in &options {
        per_day
            .entry((o.class, o.subject, o.start.day))
            .or_default()
            .push(o.var);
        let mut cost = 0;
        if grid.half_day(o.start) == HalfDay::Afternoon {
            cost += weights.afternoon;
        }
        if o.start.day == Weekday::Sat {
            cost += weights.saturday;
        }
        let moved =
            hinted_lessons.contains(&o.lesson) && !hinted.contains(&(o.lesson, o.start, o.room));
        let change = if moved {
            i64::from(params.change_penalty)
        } else {
            0
        };
        if !o.pinned {
            m.minimize_term(o.var, cost * i64::from(o.duration) + change);
        }
    }
    let hinted_var: HashSet<i32> = options
        .iter()
        .filter(|o| hinted.contains(&(o.lesson, o.start, o.room)))
        .map(|o| o.var)
        .collect();
    if weights.same_subject_same_day > 0 {
        for vars in per_day.into_values().filter(|v| v.len() > 1) {
            // extra >= sessions_that_day - 1
            let extra = m.new_var(0, vars.len() as i64);
            let hinted_count = vars.iter().filter(|v| hinted_var.contains(v)).count() as i64;
            aux_hint.push((extra, (hinted_count - 1).max(0)));
            let mut terms: Vec<(i32, i64)> = vars.iter().map(|v| (*v, 1)).collect();
            terms.push((extra, -1));
            m.linear(&terms, i64::MIN / 4, 1, vec![]);
            m.minimize_term(extra, weights.same_subject_same_day);
        }
    }

    // 5. Previous solution as a complete hint (stability, faster solves).
    if !hinted.is_empty() {
        let mut hint = PartialVariableAssignment::default();
        for o in options.iter().filter(|o| !o.pinned) {
            hint.vars.push(o.var);
            hint.values.push(i64::from(hinted_var.contains(&o.var)));
        }
        for (var, value) in aux_hint {
            hint.vars.push(var);
            hint.values.push(value);
        }
        m.proto.solution_hint = Some(hint);
    }

    Ok(BuiltModel {
        proto: m.build(),
        options,
        assumptions,
    })
}
