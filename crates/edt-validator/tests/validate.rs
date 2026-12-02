use edt_domain::*;
use edt_validator::{Violation, validate};

fn instance() -> Instance {
    Instance {
        grid: None,
        teachers: vec![
            Teacher {
                id: TeacherId(1),
                name: "M. Alami".into(),
                subjects: vec![SubjectId(1)],
                max_weekly_hours: 22,
            },
            Teacher {
                id: TeacherId(2),
                name: "Mme Benani".into(),
                subjects: vec![SubjectId(2)],
                max_weekly_hours: 22,
            },
        ],
        rooms: vec![
            Room {
                id: RoomId(1),
                name: "Salle 101".into(),
                kind: RoomKind::Classroom,
                capacity: 36,
            },
            Room {
                id: RoomId(2),
                name: "Labo physique".into(),
                kind: RoomKind::PhysicsLab,
                capacity: 24,
            },
        ],
        classes: vec![SchoolClass {
            id: ClassId(1),
            code: "1AC-A".into(),
            size: 32,
        }],
        subjects: vec![
            Subject {
                id: SubjectId(1),
                name: "Mathématiques".into(),
                room_kind: RoomKind::Classroom,
            },
            Subject {
                id: SubjectId(2),
                name: "Physique".into(),
                room_kind: RoomKind::PhysicsLab,
            },
        ],
        lessons: vec![
            Lesson {
                id: LessonId(1),
                class: ClassId(1),
                subject: SubjectId(1),
                teacher: TeacherId(1),
                duration: 2,
            },
            Lesson {
                id: LessonId(2),
                class: ClassId(1),
                subject: SubjectId(2),
                teacher: TeacherId(2),
                duration: 1,
            },
        ],
        constraints: vec![ConstraintSpec::TeacherUnavailable {
            teacher: TeacherId(2),
            day: Weekday::Wed,
            half_day: None,
            strength: Strength::Hard,
        }],
    }
}

fn place(lesson: u32, day: Weekday, index: u8, room: u32) -> Placement {
    Placement {
        lesson: LessonId(lesson),
        start: Slot::new(day, index),
        room: RoomId(room),
        pinned: false,
    }
}

#[test]
fn reports_class_clash_and_small_lab() {
    let tt = Timetable {
        placements: vec![place(1, Weekday::Mon, 0, 1), place(2, Weekday::Mon, 1, 2)],
    };
    let v = validate(&instance(), &tt);
    assert!(
        v.iter().any(|x| matches!(x, Violation::ClassClash { .. })),
        "{v:?}"
    );
    assert!(v.contains(&Violation::RoomTooSmall {
        lesson: LessonId(2),
        room: RoomId(2),
        capacity: 24,
        students: 32
    }));
}

#[test]
fn reports_unavailable_teacher_and_missing_lesson() {
    let tt = Timetable {
        placements: vec![place(2, Weekday::Wed, 0, 2)],
    };
    let v = validate(&instance(), &tt);
    assert!(
        v.iter()
            .any(|x| matches!(x, Violation::TeacherUnavailable { .. }))
    );
    assert!(v.contains(&Violation::NotPlaced {
        lesson: LessonId(1)
    }));
}

#[test]
fn block_over_lunch_is_outside_grid() {
    let tt = Timetable {
        placements: vec![place(1, Weekday::Tue, 3, 1)],
    };
    let v = validate(&instance(), &tt);
    assert!(v.iter().any(|x| matches!(x, Violation::OutsideGrid { .. })));
}

#[test]
fn valid_timetable_has_no_violation_except_lab_capacity() {
    let tt = Timetable {
        placements: vec![place(1, Weekday::Mon, 0, 1), place(2, Weekday::Tue, 0, 2)],
    };
    let v = validate(&instance(), &tt);
    assert_eq!(v.len(), 1, "{v:?}");
    assert!(matches!(v[0], Violation::RoomTooSmall { .. }));
}
