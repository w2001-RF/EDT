//! Readable difference between two timetable versions, reviewed by a human
//! before a new version is validated.

use crate::ids::{LessonId, RoomId, TeacherId};
use crate::time::Slot;
use crate::timetable::{Instance, Timetable};
use serde::Serialize;
use std::collections::BTreeMap;

/// Where, when and by whom a session is taught in one version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SessionAt {
    pub start: Slot,
    pub room: RoomId,
    pub teacher: TeacherId,
}

/// One lesson that differs. `before` is `None` for an added session,
/// `after` is `None` for a removed one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PlacementChange {
    pub lesson: LessonId,
    pub before: Option<SessionAt>,
    pub after: Option<SessionAt>,
}

impl PlacementChange {
    /// Time or room changed.
    pub fn is_move(&self) -> bool {
        matches!((self.before, self.after), (Some(b), Some(a)) if (b.start, b.room) != (a.start, a.room))
    }

    pub fn is_teacher_change(&self) -> bool {
        matches!((self.before, self.after), (Some(b), Some(a)) if b.teacher != a.teacher)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TimetableDiff {
    /// Changed lessons, by lesson id.
    pub changes: Vec<PlacementChange>,
    /// Sessions whose time or room changed.
    pub moved: usize,
    /// Sessions taught by another teacher.
    pub teacher_changed: usize,
    pub added: usize,
    pub removed: usize,
    pub unchanged: usize,
}

impl TimetableDiff {
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }
}

fn sessions(instance: &Instance, tt: &Timetable) -> BTreeMap<LessonId, SessionAt> {
    tt.placements
        .iter()
        .filter_map(|p| {
            let teacher = instance.lesson(p.lesson)?.teacher;
            Some((
                p.lesson,
                SessionAt {
                    start: p.start,
                    room: p.room,
                    teacher,
                },
            ))
        })
        .collect()
}

/// Compares two versions. Each side comes with its instance, so teacher
/// overrides of period versions show up as teacher changes. Pin flags are
/// ignored.
pub fn diff(before: (&Instance, &Timetable), after: (&Instance, &Timetable)) -> TimetableDiff {
    let old = sessions(before.0, before.1);
    let new = sessions(after.0, after.1);
    let mut out = TimetableDiff::default();
    let lessons: std::collections::BTreeSet<LessonId> =
        old.keys().chain(new.keys()).copied().collect();
    for lesson in lessons {
        let change = PlacementChange {
            lesson,
            before: old.get(&lesson).copied(),
            after: new.get(&lesson).copied(),
        };
        match (change.before, change.after) {
            (Some(b), Some(a)) if b == a => {
                out.unchanged += 1;
                continue;
            }
            (None, _) => out.added += 1,
            (_, None) => out.removed += 1,
            _ => {
                out.moved += usize::from(change.is_move());
                out.teacher_changed += usize::from(change.is_teacher_change());
            }
        }
        out.changes.push(change);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::Lesson;
    use crate::ids::{ClassId, SubjectId};
    use crate::time::Weekday;
    use crate::timetable::{Placement, TeacherOverride};

    fn lesson(id: u32, teacher: u32) -> Lesson {
        Lesson {
            id: LessonId(id),
            class: ClassId(1),
            subject: SubjectId(1),
            teacher: TeacherId(teacher),
            duration: 1,
        }
    }

    fn at(lesson: u32, day: Weekday, index: u8) -> Placement {
        Placement {
            lesson: LessonId(lesson),
            start: Slot::new(day, index),
            room: RoomId(1),
            pinned: false,
        }
    }

    #[test]
    fn counts_moves_teacher_changes_and_unchanged_sessions() {
        let instance = Instance {
            lessons: vec![lesson(1, 1), lesson(2, 1), lesson(3, 2), lesson(4, 2)],
            ..Instance::default()
        };
        let before = Timetable {
            placements: vec![
                at(1, Weekday::Mon, 0),
                at(2, Weekday::Mon, 1),
                at(3, Weekday::Tue, 0),
                at(4, Weekday::Tue, 1),
            ],
        };
        let mut after = before.clone();
        after.placements[0] = at(1, Weekday::Fri, 2);
        after.placements[1].pinned = true; // pin flags do not count
        after.placements.pop(); // lesson 4 removed
        let overridden = instance.with_overrides(&[TeacherOverride {
            lesson: LessonId(3),
            teacher: TeacherId(9),
        }]);

        let d = diff((&instance, &before), (&overridden, &after));
        assert_eq!((d.moved, d.teacher_changed), (1, 1));
        assert_eq!((d.added, d.removed, d.unchanged), (0, 1, 1));
        assert_eq!(
            d.changes.iter().map(|c| c.lesson.0).collect::<Vec<_>>(),
            [1, 3, 4]
        );
        assert!(diff((&instance, &before), (&instance, &before)).is_empty());
    }
}
