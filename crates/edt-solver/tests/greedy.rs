use edt_domain::*;
use edt_solver::{SolveError, SolveParams, TimetableBackend, greedy::GreedyBackend};
use edt_validator::validate;

/// Small middle-school instance: 2 classes, 4 subjects, 4 teachers.
fn instance() -> Instance {
    let subjects = vec![
        Subject {
            id: SubjectId(1),
            name: "Mathématiques".into(),
            room_kind: RoomKind::Classroom,
        },
        Subject {
            id: SubjectId(2),
            name: "Français".into(),
            room_kind: RoomKind::Classroom,
        },
        Subject {
            id: SubjectId(3),
            name: "Physique".into(),
            room_kind: RoomKind::PhysicsLab,
        },
        Subject {
            id: SubjectId(4),
            name: "EPS".into(),
            room_kind: RoomKind::SportsField,
        },
    ];
    let teachers = (1..=4)
        .map(|i| Teacher {
            id: TeacherId(i),
            name: format!("T{i}"),
            subjects: vec![SubjectId(i)],
            max_weekly_hours: 22,
        })
        .collect();
    let rooms = vec![
        Room {
            id: RoomId(1),
            name: "101".into(),
            kind: RoomKind::Classroom,
            capacity: 36,
        },
        Room {
            id: RoomId(2),
            name: "102".into(),
            kind: RoomKind::Classroom,
            capacity: 36,
        },
        Room {
            id: RoomId(3),
            name: "Labo".into(),
            kind: RoomKind::PhysicsLab,
            capacity: 36,
        },
        Room {
            id: RoomId(4),
            name: "Terrain".into(),
            kind: RoomKind::SportsField,
            capacity: 60,
        },
    ];
    let classes = vec![
        SchoolClass {
            id: ClassId(1),
            code: "1AC-A".into(),
            size: 32,
        },
        SchoolClass {
            id: ClassId(2),
            code: "1AC-B".into(),
            size: 30,
        },
    ];
    // Per class: 5 x 1h maths, 5 x 1h French, 2 x 1h physics, 1 x 2h PE.
    let mut lessons = Vec::new();
    let mut next = 0;
    for class in 1..=2 {
        for (subject, count, duration) in [(1, 5, 1), (2, 5, 1), (3, 2, 1), (4, 1, 2)] {
            for _ in 0..count {
                next += 1;
                lessons.push(Lesson {
                    id: LessonId(next),
                    class: ClassId(class),
                    subject: SubjectId(subject),
                    teacher: TeacherId(subject),
                    duration,
                });
            }
        }
    }
    Instance {
        grid: None,
        teachers,
        rooms,
        classes,
        subjects,
        lessons,
        constraints: vec![ConstraintSpec::TeacherUnavailable {
            teacher: TeacherId(1),
            day: Weekday::Mon,
            half_day: None,
            strength: Strength::Hard,
        }],
    }
}

#[test]
fn greedy_produces_a_valid_timetable() {
    let inst = instance();
    let sol = GreedyBackend
        .solve(&inst, &SolveParams::default())
        .expect("feasible");
    assert_eq!(sol.timetable.placements.len(), inst.lessons.len());
    let violations = validate(&inst, &sol.timetable);
    assert!(violations.is_empty(), "{violations:?}");
    // The hard constraint is respected.
    assert!(sol.timetable.placements.iter().all(|p| {
        inst.lesson(p.lesson).unwrap().teacher != TeacherId(1) || p.start.day != Weekday::Mon
    }));
}

#[test]
fn pinned_placements_are_kept() {
    let inst = instance();
    let pin = Placement {
        lesson: LessonId(1),
        start: Slot::new(Weekday::Sat, 3),
        room: RoomId(2),
        pinned: true,
    };
    let params = SolveParams {
        fixed: Timetable {
            placements: vec![pin.clone()],
        },
        ..Default::default()
    };
    let sol = GreedyBackend.solve(&inst, &params).expect("feasible");
    assert!(sol.timetable.placements.contains(&pin));
    assert!(validate(&inst, &sol.timetable).is_empty());
}

#[test]
fn reports_infeasibility_when_no_room_fits() {
    let mut inst = instance();
    inst.rooms.retain(|r| r.kind != RoomKind::PhysicsLab);
    match GreedyBackend.solve(&inst, &SolveParams::default()) {
        Err(SolveError::Infeasible { conflicting, .. }) => assert_eq!(conflicting.len(), 4),
        other => panic!("expected infeasible, got {other:?}"),
    }
}
