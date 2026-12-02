//! Checks a weekly timetable against the hard constraints.
//!
//! Kept free of I/O and heavy dependencies so it compiles to WASM: the
//! drag-and-drop grid validates each move with exactly this code.

use edt_domain::{
    ClassId, ConstraintSpec, HalfDay, Instance, LessonId, RoomId, Slot, TeacherId, Timetable,
};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type")]
pub enum Violation {
    UnknownLesson {
        lesson: LessonId,
    },
    UnknownRoom {
        lesson: LessonId,
        room: RoomId,
    },
    NotPlaced {
        lesson: LessonId,
    },
    PlacedTwice {
        lesson: LessonId,
    },
    OutsideGrid {
        lesson: LessonId,
        start: Slot,
    },
    ClassClash {
        class: ClassId,
        slot: Slot,
        lessons: [LessonId; 2],
    },
    TeacherClash {
        teacher: TeacherId,
        slot: Slot,
        lessons: [LessonId; 2],
    },
    RoomClash {
        room: RoomId,
        slot: Slot,
        lessons: [LessonId; 2],
    },
    WrongRoomKind {
        lesson: LessonId,
        room: RoomId,
    },
    RoomTooSmall {
        lesson: LessonId,
        room: RoomId,
        capacity: u16,
        students: u16,
    },
    TeacherNotQualified {
        lesson: LessonId,
        teacher: TeacherId,
    },
    TeacherUnavailable {
        lesson: LessonId,
        teacher: TeacherId,
        slot: Slot,
    },
    TeacherOverloaded {
        teacher: TeacherId,
        hours: u32,
        max: u16,
    },
}

/// Returns every hard-constraint violation (empty = valid).
pub fn validate(instance: &Instance, timetable: &Timetable) -> Vec<Violation> {
    let grid = instance.grid();
    let mut out = Vec::new();
    let mut seen: HashMap<LessonId, usize> = HashMap::new();
    let mut class_at: HashMap<(ClassId, Slot), LessonId> = HashMap::new();
    let mut teacher_at: HashMap<(TeacherId, Slot), LessonId> = HashMap::new();
    let mut room_at: HashMap<(RoomId, Slot), LessonId> = HashMap::new();
    let mut teacher_minutes: HashMap<TeacherId, u32> = HashMap::new();

    for p in &timetable.placements {
        let Some(lesson) = instance.lesson(p.lesson) else {
            out.push(Violation::UnknownLesson { lesson: p.lesson });
            continue;
        };
        *seen.entry(lesson.id).or_default() += 1;

        let Some(slots) = grid.block(p.start, lesson.duration) else {
            out.push(Violation::OutsideGrid {
                lesson: lesson.id,
                start: p.start,
            });
            continue;
        };

        match instance.room(p.room) {
            None => out.push(Violation::UnknownRoom {
                lesson: lesson.id,
                room: p.room,
            }),
            Some(room) => {
                if let Some(subject) = instance.subject(lesson.subject)
                    && subject.room_kind != room.kind
                {
                    out.push(Violation::WrongRoomKind {
                        lesson: lesson.id,
                        room: room.id,
                    });
                }
                if let Some(class) = instance.class(lesson.class)
                    && class.size > room.capacity
                {
                    out.push(Violation::RoomTooSmall {
                        lesson: lesson.id,
                        room: room.id,
                        capacity: room.capacity,
                        students: class.size,
                    });
                }
            }
        }

        if let Some(teacher) = instance.teacher(lesson.teacher)
            && !teacher.is_qualified(lesson.subject)
        {
            out.push(Violation::TeacherNotQualified {
                lesson: lesson.id,
                teacher: teacher.id,
            });
        }

        *teacher_minutes.entry(lesson.teacher).or_default() +=
            u32::from(lesson.duration) * u32::from(grid.slot_minutes);

        for &slot in &slots {
            if is_teacher_blocked(instance, lesson.teacher, slot, grid.half_day(slot)) {
                out.push(Violation::TeacherUnavailable {
                    lesson: lesson.id,
                    teacher: lesson.teacher,
                    slot,
                });
            }
            if let Some(other) = class_at.insert((lesson.class, slot), lesson.id) {
                out.push(Violation::ClassClash {
                    class: lesson.class,
                    slot,
                    lessons: [other, lesson.id],
                });
            }
            if let Some(other) = teacher_at.insert((lesson.teacher, slot), lesson.id) {
                out.push(Violation::TeacherClash {
                    teacher: lesson.teacher,
                    slot,
                    lessons: [other, lesson.id],
                });
            }
            if let Some(other) = room_at.insert((p.room, slot), lesson.id) {
                out.push(Violation::RoomClash {
                    room: p.room,
                    slot,
                    lessons: [other, lesson.id],
                });
            }
        }
    }

    for lesson in &instance.lessons {
        match seen.get(&lesson.id).copied().unwrap_or(0) {
            0 => out.push(Violation::NotPlaced { lesson: lesson.id }),
            1 => {}
            _ => out.push(Violation::PlacedTwice { lesson: lesson.id }),
        }
    }

    for teacher in &instance.teachers {
        let hours = teacher_minutes
            .get(&teacher.id)
            .copied()
            .unwrap_or(0)
            .div_ceil(60);
        if hours > u32::from(teacher.max_weekly_hours) {
            out.push(Violation::TeacherOverloaded {
                teacher: teacher.id,
                hours,
                max: teacher.max_weekly_hours,
            });
        }
    }

    out
}

/// True if a hard `TeacherUnavailable` constraint forbids this slot.
pub fn is_teacher_blocked(
    instance: &Instance,
    teacher: TeacherId,
    slot: Slot,
    half: HalfDay,
) -> bool {
    instance.constraints.iter().any(|c| match c {
        ConstraintSpec::TeacherUnavailable {
            teacher: t,
            day,
            half_day,
            ..
        } => c.is_hard() && *t == teacher && *day == slot.day && half_day.is_none_or(|h| h == half),
        _ => false,
    })
}
