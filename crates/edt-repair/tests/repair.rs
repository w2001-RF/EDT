use chrono::NaiveDate;
use edt_calendar::presets::ecole_plus_2026_2027;
use edt_domain::*;
use edt_repair::*;
use edt_solver::greedy::GreedyBackend;
use std::time::Duration;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

const MATHS: SubjectId = SubjectId(1);
const FRENCH: SubjectId = SubjectId(2);

/// Teachers 1–3 teach maths (1 is the one who will be absent), 4 French.
fn school() -> (Instance, Timetable) {
    let teacher = |id, subject, max| Teacher {
        id: TeacherId(id),
        name: format!("T{id}"),
        subjects: vec![subject],
        max_weekly_hours: max,
    };
    let lesson = |id, class, subject, t| Lesson {
        id: LessonId(id),
        class: ClassId(class),
        subject,
        teacher: TeacherId(t),
        duration: 1,
    };
    let instance = Instance {
        grid: None,
        teachers: vec![
            teacher(1, MATHS, 44),
            teacher(2, MATHS, 44),
            teacher(3, MATHS, 2),
            teacher(4, FRENCH, 44),
        ],
        rooms: (1..=3)
            .map(|i| Room {
                id: RoomId(i),
                name: format!("Salle {i}"),
                kind: RoomKind::Classroom,
                capacity: 40,
            })
            .collect(),
        classes: (1..=2)
            .map(|i| SchoolClass {
                id: ClassId(i),
                code: format!("C{i}"),
                size: 30,
            })
            .collect(),
        subjects: vec![
            Subject {
                id: MATHS,
                name: "Maths".into(),
                room_kind: RoomKind::Classroom,
            },
            Subject {
                id: FRENCH,
                name: "Français".into(),
                room_kind: RoomKind::Classroom,
            },
        ],
        lessons: vec![
            lesson(1, 1, MATHS, 1),
            lesson(2, 1, MATHS, 1),
            lesson(3, 2, MATHS, 2),
            lesson(4, 1, FRENCH, 4),
            lesson(5, 2, MATHS, 3),
        ],
        constraints: vec![],
    };
    let at = |lesson, day, index, room| Placement {
        lesson: LessonId(lesson),
        start: Slot::new(day, index),
        room: RoomId(room),
        pinned: false,
    };
    let week = Timetable {
        placements: vec![
            at(1, Weekday::Mon, 0, 1),
            at(2, Weekday::Tue, 0, 1),
            at(3, Weekday::Mon, 0, 2), // teacher 2 busy Monday 08:00
            at(4, Weekday::Mon, 1, 1),
            at(5, Weekday::Wed, 0, 2), // teacher 3: 1 h of 2 used
        ],
    };
    assert!(edt_validator::validate(&instance, &week).is_empty());
    (instance, week)
}

fn absence(id: u32, teacher: u32, first: NaiveDate, last: NaiveDate) -> Absence {
    Absence {
        id: AbsenceId(id),
        teacher: TeacherId(teacher),
        first,
        last,
        reason: None,
        instructions: None,
        status: AbsenceStatus::ToCover,
        version: None,
    }
}

#[test]
fn lists_the_sessions_of_the_absent_teacher_on_teaching_days() {
    let (instance, week) = school();
    let cal = ecole_plus_2026_2027();
    // Monday 7 to Sunday 13 September: Monday and Tuesday lessons.
    let a = absence(1, 1, d(2026, 9, 7), d(2026, 9, 13));
    let sessions = sessions_to_cover(&cal, &instance, &week, &a);
    assert_eq!(
        sessions
            .iter()
            .map(|s| (s.date, s.lesson.0))
            .collect::<Vec<_>>(),
        [(d(2026, 9, 7), 1), (d(2026, 9, 8), 2)]
    );
    // During a break there is nothing to cover.
    let holiday = absence(2, 1, d(2026, 10, 19), d(2026, 10, 24));
    assert!(sessions_to_cover(&cal, &instance, &week, &holiday).is_empty());
}

#[test]
fn ranks_free_qualified_teachers_then_study() {
    let (instance, week) = school();
    let cal = ecole_plus_2026_2027();
    let a = absence(1, 1, d(2026, 9, 7), d(2026, 9, 8));
    let absences = [a.clone()];
    let ctx = CoverContext {
        instance: &instance,
        timetable: &week,
        absences: &absences,
        covers: &[],
        refusals: &[],
    };
    let sessions = sessions_to_cover(&cal, &instance, &week, &a);

    // Monday 08:00: teacher 2 teaches, teacher 4 is not qualified → 3, then study by 4.
    let monday = ctx.options(&sessions[0], a.id, 3);
    assert_eq!(
        monday[0],
        CoverOption {
            cover: Cover::Teacher {
                teacher: TeacherId(3)
            },
            qualified: true,
            week_hours: 1,
            max_weekly_hours: 2,
        }
    );
    assert_eq!(
        monday[1].cover,
        Cover::Study {
            supervisor: Some(TeacherId(3))
        }
    );
    assert_eq!(monday.len(), 2);

    // Tuesday: 2 (0 h… plus 1 h on Monday) and 3 both free; lower load first.
    let tuesday = ctx.options(&sessions[1], a.id, 3);
    let teachers: Vec<_> = tuesday.iter().map(|o| o.cover.teacher()).collect();
    assert_eq!(teachers[..2], [Some(TeacherId(2)), Some(TeacherId(3))]);

    // Teacher 3 is absent too on Monday: only study remains, supervised by 4.
    let both = [a.clone(), absence(2, 3, d(2026, 9, 7), d(2026, 9, 7))];
    let ctx2 = CoverContext {
        absences: &both,
        ..ctx
    };
    assert_eq!(
        ctx2.options(&sessions[0], a.id, 3)
            .iter()
            .map(|o| o.cover)
            .collect::<Vec<_>>(),
        [Cover::Study {
            supervisor: Some(TeacherId(4))
        }]
    );
}

#[test]
fn covers_count_in_load_and_availability() {
    let (instance, week) = school();
    let cal = ecole_plus_2026_2027();
    let a = absence(1, 1, d(2026, 9, 7), d(2026, 9, 8));
    let absences = [a.clone()];
    let ctx = CoverContext {
        instance: &instance,
        timetable: &week,
        absences: &absences,
        covers: &[],
        refusals: &[],
    };
    let sessions = sessions_to_cover(&cal, &instance, &week, &a);
    let assigned = auto_assign(&ctx, a.id, &sessions);
    assert_eq!(assigned.len(), 2);
    // Monday goes to teacher 3, who is then at their 2 h ceiling: Tuesday goes to 2.
    assert_eq!(
        assigned.iter().map(|c| c.cover).collect::<Vec<_>>(),
        [
            Cover::Teacher {
                teacher: TeacherId(3)
            },
            Cover::Teacher {
                teacher: TeacherId(2)
            }
        ]
    );
    let with_covers = CoverContext {
        covers: &assigned,
        ..ctx
    };
    // Re-choosing Monday's cover ignores Monday's own assignment.
    assert_eq!(
        with_covers.options(&sessions[0], a.id, 1)[0].cover,
        Cover::Teacher {
            teacher: TeacherId(3)
        }
    );
    // But for another absence at the same time, teacher 3 is now busy.
    assert!(
        with_covers
            .options(&sessions[0], AbsenceId(99), 3)
            .iter()
            .all(|o| o.cover.teacher() != Some(TeacherId(3)))
    );
}

#[test]
fn a_teacher_who_refused_is_not_proposed_again() {
    let (instance, week) = school();
    let cal = ecole_plus_2026_2027();
    let a = absence(1, 1, d(2026, 9, 7), d(2026, 9, 8));
    let absences = [a.clone()];
    let sessions = sessions_to_cover(&cal, &instance, &week, &a);
    let refusals = [CoverRefusal {
        absence: a.id,
        date: sessions[0].date,
        lesson: sessions[0].lesson,
        teacher: TeacherId(3),
    }];
    let ctx = CoverContext {
        instance: &instance,
        timetable: &week,
        absences: &absences,
        covers: &[],
        refusals: &refusals,
    };
    // Monday: teacher 3 refused, so study supervised by 4 comes first.
    let monday = ctx.options(&sessions[0], a.id, 3);
    assert!(
        monday
            .iter()
            .all(|o| o.cover.teacher() != Some(TeacherId(3)))
    );
    assert!(!ctx.can_take(TeacherId(3), &sessions[0], a.id));
    // Tuesday is another session: teacher 3 may still take it.
    assert!(ctx.can_take(TeacherId(3), &sessions[1], a.id));
    // Automatic covers are proposals, and skip the refusal too.
    let assigned = auto_assign(&ctx, a.id, &sessions[..1]);
    assert_eq!(assigned[0].status, CoverStatus::Proposed);
    assert_ne!(assigned[0].cover.teacher(), Some(TeacherId(3)));
}

#[test]
fn a_free_substitute_keeps_every_slot() {
    let (mut instance, week) = school();
    instance.teachers.push(Teacher {
        id: TeacherId(9),
        name: "Vacataire".into(),
        subjects: vec![MATHS],
        max_weekly_hours: 20,
    });
    let r = replan_for_substitute(
        &GreedyBackend,
        &instance,
        &week,
        TeacherId(1),
        TeacherId(9),
        Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(r.strategy, ReplanStrategy::SameSlots);
    assert_eq!(r.timetable, week);
    assert_eq!(
        r.overrides.iter().map(|o| o.lesson.0).collect::<Vec<_>>(),
        [1, 2]
    );
}

#[test]
fn an_unavailable_substitute_moves_only_the_absent_teachers_lessons() {
    let (mut instance, mut week) = school();
    week.placements[3].pinned = true; // a user pin survives
    instance.teachers.push(Teacher {
        id: TeacherId(9),
        name: "Vacataire".into(),
        subjects: vec![MATHS],
        max_weekly_hours: 20,
    });
    instance
        .constraints
        .push(ConstraintSpec::TeacherUnavailable {
            teacher: TeacherId(9),
            day: Weekday::Mon,
            half_day: None,
            strength: Strength::Hard,
        });
    let r = replan_for_substitute(
        &GreedyBackend,
        &instance,
        &week,
        TeacherId(1),
        TeacherId(9),
        Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(r.strategy, ReplanStrategy::MovedAbsentLessons);
    let period = instance.with_overrides(&r.overrides);
    assert!(edt_validator::validate(&period, &r.timetable).is_empty());
    let d = edt_domain::diff::diff((&instance, &week), (&period, &r.timetable));
    assert_eq!((d.moved, d.teacher_changed), (1, 2));
    assert_eq!(d.changes[0].lesson, LessonId(1), "the Monday lesson moved");
    let pins: Vec<_> = r
        .timetable
        .placements
        .iter()
        .filter(|p| p.pinned)
        .map(|p| p.lesson)
        .collect();
    assert_eq!(pins, [LessonId(4)]);
}
