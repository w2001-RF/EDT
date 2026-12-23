//! The same scenario runs on every configured database:
//! SQLite in memory always, PostgreSQL / MySQL when their URL is set
//! (`EDT_TEST_POSTGRES_URL`, `EDT_TEST_MYSQL_URL`), as in CI.

use edt_calendar::CalendarRepository;
use edt_domain::repository::*;
use edt_domain::*;
use edt_persistence::SqlStore;

async fn scenario(store: SqlStore) {
    store.reset().await.unwrap();

    let maths = Subject {
        id: SubjectId(1),
        name: "Mathématiques".into(),
        room_kind: RoomKind::Classroom,
    };
    let physics = Subject {
        id: SubjectId(2),
        name: "Physique".into(),
        room_kind: RoomKind::PhysicsLab,
    };
    store.save_subject(&maths).await.unwrap();
    store.save_subject(&physics).await.unwrap();

    let mut alami = Teacher {
        id: TeacherId(1),
        name: "M. Alami".into(),
        subjects: vec![SubjectId(1)],
        max_weekly_hours: 22,
    };
    store.save_teacher(&alami).await.unwrap();
    // Saving again updates in place, including the subject links.
    alami.subjects.push(SubjectId(2));
    store.save_teacher(&alami).await.unwrap();
    assert_eq!(store.teacher(TeacherId(1)).await.unwrap(), alami);
    assert!(matches!(
        store.teacher(TeacherId(9)).await,
        Err(RepositoryError::NotFound(_))
    ));

    let room = Room {
        id: RoomId(1),
        name: "Salle 101".into(),
        kind: RoomKind::Classroom,
        capacity: 36,
    };
    store.save_room(&room).await.unwrap();
    assert_eq!(store.all_rooms().await.unwrap(), vec![room]);

    let class = SchoolClass {
        id: ClassId(1),
        code: "1AC-A".into(),
        size: 32,
    };
    store.save_class(&class).await.unwrap();
    assert_eq!(store.all_classes().await.unwrap(), vec![class]);

    let lessons = vec![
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
            teacher: TeacherId(1),
            duration: 1,
        },
    ];
    store.save_lessons(&lessons).await.unwrap();
    store.save_lessons(&lessons).await.unwrap(); // idempotent
    assert_eq!(store.lessons_by_class(ClassId(1)).await.unwrap(), lessons);

    let c = RecordedConstraint {
        spec: ConstraintSpec::TeacherUnavailable {
            teacher: TeacherId(1),
            day: Weekday::Wed,
            half_day: Some(HalfDay::Afternoon),
            strength: Strength::Hard,
        },
        source_text: Some("M. Alami ne travaille pas le mercredi après-midi".into()),
        from_ai: true,
    };
    let cid = store.add_constraint(&c).await.unwrap();
    let extra = store.add_constraint(&c).await.unwrap();
    store.delete_constraint(extra).await.unwrap();
    assert!(matches!(
        store.delete_constraint(extra).await,
        Err(RepositoryError::NotFound(_))
    ));
    assert_eq!(
        store.all_constraints().await.unwrap(),
        vec![StoredConstraint {
            id: cid,
            constraint: c.clone()
        }]
    );

    assert!(store.latest_version().await.unwrap().is_none());
    let tt = Timetable {
        placements: vec![
            Placement {
                lesson: LessonId(1),
                start: Slot::new(Weekday::Mon, 0),
                room: RoomId(1),
                pinned: true,
            },
            Placement {
                lesson: LessonId(2),
                start: Slot::new(Weekday::Sat, 3),
                room: RoomId(1),
                pinned: false,
            },
        ],
    };
    let new = |label: &str| NewVersion {
        label: label.into(),
        backend: "cpsat".into(),
        solve_ms: Some(1234),
        soft_penalty: Some(7),
        ..Default::default()
    };
    let v1 = store.save_version(&new("v1"), &tt).await.unwrap();
    let v2 = store
        .save_version(&new("v2"), &Timetable::default())
        .await
        .unwrap();
    assert_ne!(v1, v2);
    let loaded = store.version(v1).await.unwrap();
    assert_eq!(loaded.timetable, tt);
    assert_eq!(loaded.info.status, VersionStatus::Draft);
    assert_eq!(
        (loaded.info.solve_ms, loaded.info.soft_penalty),
        (Some(1234), Some(7))
    );
    assert_eq!(
        store.latest_version().await.unwrap().unwrap().info.label,
        "v2"
    );
    let listed = store.list_versions().await.unwrap();
    assert_eq!(
        listed.iter().map(|v| v.label.as_str()).collect::<Vec<_>>(),
        ["v2", "v1"]
    );

    // Hand-written SQL and ORM fallback must agree.
    let fast = store.teacher_load_by_week(v1).await.unwrap();
    let orm = store.teacher_load_by_week_orm(v1).await.unwrap();
    assert_eq!(fast, orm);
    assert_eq!(fast.get(&TeacherId(1)), Some(&3));
    assert!(store.teacher_load_by_week(v2).await.unwrap().is_empty());

    // Move a session, then validate the version.
    let moved = Placement {
        lesson: LessonId(2),
        start: Slot::new(Weekday::Fri, 1),
        room: RoomId(1),
        pinned: true,
    };
    store.update_placement(v1, &moved).await.unwrap();
    assert!(
        store
            .version(v1)
            .await
            .unwrap()
            .timetable
            .placements
            .contains(&moved)
    );
    let ghost = Placement {
        lesson: LessonId(99),
        ..moved.clone()
    };
    assert!(matches!(
        store.update_placement(v1, &ghost).await,
        Err(RepositoryError::NotFound(_))
    ));
    store
        .set_status(v1, VersionStatus::Validated)
        .await
        .unwrap();
    assert_eq!(
        store.version(v1).await.unwrap().info.status,
        VersionStatus::Validated
    );

    // A period version (long absence) never becomes the base week.
    let date = |m, d| chrono::NaiveDate::from_ymd_opt(2026, m, d).unwrap();
    let period = Period {
        first: date(10, 1),
        last: date(12, 31),
    };
    let overrides = vec![TeacherOverride {
        lesson: LessonId(2),
        teacher: TeacherId(1),
    }];
    let v3 = store
        .save_version(
            &NewVersion {
                label: "v3".into(),
                backend: "greedy".into(),
                parent: Some(v1),
                period: Some(period),
                overrides: overrides.clone(),
                ..Default::default()
            },
            &tt,
        )
        .await
        .unwrap();
    let loaded = store.version(v3).await.unwrap();
    assert_eq!(
        (loaded.info.parent, loaded.info.period),
        (Some(v1), Some(period))
    );
    assert_eq!(loaded.overrides, overrides);
    assert_eq!(
        store.latest_version().await.unwrap().unwrap().info.label,
        "v2"
    );
    assert_eq!(store.list_versions().await.unwrap()[0].label, "v3");
    assert!(store.version(v1).await.unwrap().overrides.is_empty());

    // Absences and their covers.
    let a = store
        .add_absence(&NewAbsence {
            teacher: TeacherId(1),
            first: date(9, 14),
            last: date(9, 15),
            reason: Some("événement familial".into()),
            instructions: Some("Chapitre 3".into()),
        })
        .await
        .unwrap();
    let b = store
        .add_absence(&NewAbsence {
            teacher: TeacherId(1),
            first: date(11, 2),
            last: date(11, 2),
            reason: None,
            instructions: None,
        })
        .await
        .unwrap();
    let listed = store.all_absences().await.unwrap();
    assert_eq!(listed.iter().map(|x| x.id).collect::<Vec<_>>(), [b, a]);
    assert_eq!(listed[1].status, AbsenceStatus::ToCover);
    assert_eq!(listed[1].reason.as_deref(), Some("événement familial"));
    assert_eq!(listed[1].instructions.as_deref(), Some("Chapitre 3"));

    let cover = |lesson, cover| CoverAssignment::proposed(a, date(9, 14), LessonId(lesson), cover);
    store
        .save_cover(&cover(1, Cover::Study { supervisor: None }))
        .await
        .unwrap();
    let by_teacher = cover(
        1,
        Cover::Teacher {
            teacher: TeacherId(1),
        },
    );
    store.save_cover(&by_teacher).await.unwrap(); // replaces the study
    let study = cover(
        2,
        Cover::Study {
            supervisor: Some(TeacherId(1)),
        },
    );
    store.save_cover(&study).await.unwrap();
    assert_eq!(
        store.covers(a).await.unwrap(),
        vec![by_teacher.clone(), study.clone()]
    );
    assert_eq!(by_teacher.status, CoverStatus::Proposed);
    let accepted = CoverAssignment {
        status: CoverStatus::Accepted,
        ..by_teacher.clone()
    };
    store.save_cover(&accepted).await.unwrap();
    assert_eq!(
        store.covers(a).await.unwrap()[0].status,
        CoverStatus::Accepted
    );
    store.save_cover(&by_teacher).await.unwrap();

    // Refusals: recorded once, found by date.
    let refusal = CoverRefusal {
        absence: a,
        date: date(9, 14),
        lesson: LessonId(1),
        teacher: TeacherId(2),
    };
    store.add_refusal(&refusal).await.unwrap();
    store.add_refusal(&refusal).await.unwrap();
    assert_eq!(
        store
            .refusals_between(date(9, 1), date(9, 30))
            .await
            .unwrap(),
        vec![refusal]
    );
    assert!(
        store
            .refusals_between(date(9, 15), date(9, 30))
            .await
            .unwrap()
            .is_empty()
    );
    assert!(store.covers(b).await.unwrap().is_empty());
    assert_eq!(
        store
            .covers_between(date(9, 1), date(9, 14))
            .await
            .unwrap()
            .len(),
        2
    );
    assert!(
        store
            .covers_between(date(9, 15), date(9, 30))
            .await
            .unwrap()
            .is_empty()
    );
    store
        .set_absence_status(a, AbsenceStatus::PeriodCreated, Some(v3))
        .await
        .unwrap();
    let a_now = store.absence(a).await.unwrap();
    assert_eq!(
        (a_now.status, a_now.version),
        (AbsenceStatus::PeriodCreated, Some(v3))
    );
    assert!(matches!(
        store.absence(AbsenceId(999)).await,
        Err(RepositoryError::NotFound(_))
    ));

    // The calendar: absent until first saved, then replaced as a whole.
    assert!(store.calendar().await.unwrap().is_none());
    let mut cal = edt_calendar::presets::ecole_plus_2026_2027();
    store.save_calendar(&cal).await.unwrap();
    assert_eq!(store.calendar().await.unwrap().as_ref(), Some(&cal));
    cal.add_exceptional_day("Journée pédagogique", date(10, 5));
    assert!(cal.confirm_holiday("Aïd Al-Fitr", 1));
    store.save_calendar(&cal).await.unwrap();
    assert_eq!(store.calendar().await.unwrap(), Some(cal.clone()));

    // A spreadsheet import replaces the school, versions and absences
    // included; the calendar stays.
    let data = SchoolData {
        teachers: vec![Teacher {
            id: TeacherId(40),
            name: "Mme Naciri".into(),
            subjects: vec![SubjectId(30)],
            max_weekly_hours: 20,
        }],
        rooms: vec![Room {
            id: RoomId(50),
            name: "Salle 201".into(),
            kind: RoomKind::Classroom,
            capacity: 30,
        }],
        classes: vec![SchoolClass {
            id: ClassId(60),
            code: "CE1".into(),
            size: 25,
        }],
        subjects: vec![Subject {
            id: SubjectId(30),
            name: "Lecture".into(),
            room_kind: RoomKind::Classroom,
        }],
        lessons: vec![Lesson {
            id: LessonId(70),
            class: ClassId(60),
            subject: SubjectId(30),
            teacher: TeacherId(40),
            duration: 1,
        }],
        constraints: vec![c.clone()],
    };
    store.replace_school_data(&data).await.unwrap();
    assert_eq!(store.all_teachers().await.unwrap(), data.teachers);
    assert_eq!(store.all_rooms().await.unwrap(), data.rooms);
    assert_eq!(store.all_classes().await.unwrap(), data.classes);
    assert_eq!(store.all_subjects().await.unwrap(), data.subjects);
    assert_eq!(store.all_lessons().await.unwrap(), data.lessons);
    let kept: Vec<_> = store
        .all_constraints()
        .await
        .unwrap()
        .into_iter()
        .map(|s| s.constraint)
        .collect();
    assert_eq!(kept, vec![c]);
    assert!(store.list_versions().await.unwrap().is_empty());
    assert!(store.all_absences().await.unwrap().is_empty());
    assert_eq!(store.calendar().await.unwrap(), Some(cal));
}

#[tokio::test]
async fn sqlite_memory() {
    scenario(SqlStore::connect("sqlite::memory:").await.unwrap()).await;
}

#[tokio::test]
async fn postgres_if_configured() {
    match std::env::var("EDT_TEST_POSTGRES_URL") {
        Ok(url) => scenario(SqlStore::connect(&url).await.unwrap()).await,
        Err(_) => eprintln!("EDT_TEST_POSTGRES_URL not set: PostgreSQL test skipped"),
    }
}

#[tokio::test]
async fn mysql_if_configured() {
    match std::env::var("EDT_TEST_MYSQL_URL") {
        Ok(url) => scenario(SqlStore::connect(&url).await.unwrap()).await,
        Err(_) => eprintln!("EDT_TEST_MYSQL_URL not set: MySQL test skipped"),
    }
}
