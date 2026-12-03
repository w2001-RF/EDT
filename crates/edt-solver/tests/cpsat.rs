//! Runs only when the runner is installed (`uv sync` in python/cpsat-runner).

use edt_domain::*;
use edt_solver::cpsat::CpSatBackend;
use edt_solver::{SolveError, SolveParams, TimetableBackend};
use edt_validator::validate;
use std::path::Path;
use std::time::Duration;

fn backend() -> Option<CpSatBackend> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../python/cpsat-runner");
    let b = CpSatBackend::from_runner_dir(&dir);
    if b.is_installed() {
        Some(b)
    } else {
        eprintln!("CP-SAT runner not installed (uv sync in python/cpsat-runner): test skipped");
        None
    }
}

fn params() -> SolveParams {
    SolveParams {
        time_limit: Duration::from_secs(20),
        ..Default::default()
    }
}

/// 2 classes; maths, French, physics (lab), 2-hour PE.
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
            max_weekly_hours: 44,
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
            capacity: 80,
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
    let mut lessons = Vec::new();
    for class in 1..=2 {
        for (subject, count, duration) in [(1, 5, 1), (2, 5, 1), (3, 2, 1), (4, 1, 2)] {
            for _ in 0..count {
                lessons.push(Lesson {
                    id: LessonId(lessons.len() as u32 + 1),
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
        constraints: vec![],
    }
}

#[test]
fn solves_to_a_valid_spread_timetable() {
    let Some(b) = backend() else { return };
    let inst = instance();
    let sol = b.solve(&inst, &params()).expect("feasible");
    assert_eq!(sol.timetable.placements.len(), inst.lessons.len());
    assert!(validate(&inst, &sol.timetable).is_empty());
    // 5 maths sessions over 6 days: never twice the same day.
    for class in [ClassId(1), ClassId(2)] {
        let mut days: Vec<Weekday> = sol
            .timetable
            .placements
            .iter()
            .filter(|p| {
                let l = inst.lesson(p.lesson).unwrap();
                l.class == class && l.subject == SubjectId(1)
            })
            .map(|p| p.start.day)
            .collect();
        days.sort();
        let n = days.len();
        days.dedup();
        assert_eq!(days.len(), n, "maths twice on one day for {class}");
    }
}

#[test]
fn keeps_pins_and_honours_hard_and_soft_constraints() {
    let Some(b) = backend() else { return };
    let mut inst = instance();
    inst.constraints = vec![
        ConstraintSpec::TeacherUnavailable {
            teacher: TeacherId(2),
            day: Weekday::Mon,
            half_day: None,
            strength: Strength::Hard,
        },
        ConstraintSpec::SubjectInMorning {
            subject: SubjectId(1),
            strength: Strength::Soft { weight: 50 },
        },
    ];
    let pin = Placement {
        lesson: LessonId(6),
        start: Slot::new(Weekday::Sat, 3),
        room: RoomId(2),
        pinned: true,
    };
    let p = SolveParams {
        fixed: Timetable {
            placements: vec![pin.clone()],
        },
        ..params()
    };
    let sol = b.solve(&inst, &p).expect("feasible");
    assert!(sol.timetable.placements.contains(&pin));
    assert!(validate(&inst, &sol.timetable).is_empty());
    let grid = inst.grid();
    for pl in &sol.timetable.placements {
        let l = inst.lesson(pl.lesson).unwrap();
        if l.teacher == TeacherId(2) {
            assert_ne!(pl.start.day, Weekday::Mon);
        }
        if l.subject == SubjectId(1) {
            assert_eq!(
                grid.half_day(pl.start),
                HalfDay::Morning,
                "maths should be in the morning"
            );
        }
    }
}

#[test]
fn reports_the_conflicting_constraints() {
    let Some(b) = backend() else { return };
    let mut inst = instance();
    // Maths teacher has 10 lessons; only Saturday morning (4 slots) left.
    inst.constraints = [
        Weekday::Mon,
        Weekday::Tue,
        Weekday::Wed,
        Weekday::Thu,
        Weekday::Fri,
    ]
    .into_iter()
    .map(|day| ConstraintSpec::TeacherUnavailable {
        teacher: TeacherId(1),
        day,
        half_day: None,
        strength: Strength::Hard,
    })
    .collect();
    // An unrelated constraint that must not appear in the explanation.
    inst.constraints.push(ConstraintSpec::TeacherUnavailable {
        teacher: TeacherId(4),
        day: Weekday::Sat,
        half_day: None,
        strength: Strength::Hard,
    });
    match b.solve(&inst, &params()) {
        Err(SolveError::Infeasible { constraints, .. }) => {
            // 10 maths lessons, Saturday morning = 4 slots. Freeing Mon, Tue, Thu
            // or Fri (8 slots) would be enough; freeing Wednesday (morning
            // only, 4 slots) would not. Minimal conflict: Mon, Tue, Thu, Fri.
            // The unrelated constraint (index 5) must not appear.
            assert_eq!(constraints, vec![0, 1, 3, 4]);
        }
        other => panic!("expected infeasible, got {other:?}"),
    }
}

#[test]
fn reports_lessons_without_a_room() {
    let Some(b) = backend() else { return };
    let mut inst = instance();
    inst.rooms.retain(|r| r.kind != RoomKind::PhysicsLab);
    match b.solve(&inst, &params()) {
        Err(SolveError::Infeasible { lessons, .. }) => assert_eq!(lessons.len(), 4),
        other => panic!("expected infeasible, got {other:?}"),
    }
}

#[test]
fn missing_runner_is_reported() {
    let b = CpSatBackend::new(vec!["definitely-not-a-real-program-edt".into()]);
    assert!(matches!(
        b.solve(&instance(), &params()),
        Err(SolveError::Unavailable { .. })
    ));
}

#[test]
fn change_penalty_keeps_the_previous_timetable() {
    let Some(b) = backend() else { return };
    let mut inst = instance();
    let first = b.solve(&inst, &params()).expect("feasible").timetable;

    // The maths teacher becomes unavailable on the day where they teach most.
    let mut per_day = std::collections::BTreeMap::new();
    for p in &first.placements {
        if inst.lesson(p.lesson).unwrap().teacher == TeacherId(1) {
            *per_day.entry(p.start.day).or_insert(0) += 1;
        }
    }
    let (&day, &forced) = per_day.iter().max_by_key(|(_, n)| **n).unwrap();
    inst.constraints.push(ConstraintSpec::TeacherUnavailable {
        teacher: TeacherId(1),
        day,
        half_day: None,
        strength: Strength::Hard,
    });

    let p = SolveParams {
        hint: first.clone(),
        change_penalty: 1000,
        ..params()
    };
    let second = b.solve(&inst, &p).expect("feasible").timetable;
    assert!(validate(&inst, &second).is_empty());
    let changed = second
        .placements
        .iter()
        .filter(|p| !first.placements.contains(p))
        .count();
    assert!(changed >= forced);
    // Only the forced sessions, plus at most one swap each, may move.
    assert!(
        changed <= 2 * forced,
        "{changed} changes for {forced} forced"
    );
}
