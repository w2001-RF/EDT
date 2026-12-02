//! The same scenario runs on every configured database:
//! SQLite in memory always, PostgreSQL / MySQL when their URL is set
//! (`EDT_TEST_POSTGRES_URL`, `EDT_TEST_MYSQL_URL`), as in CI.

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
    store.add_constraint(&c).await.unwrap();
    assert_eq!(store.all_constraints().await.unwrap(), vec![c]);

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
