use edt_application::{demo, use_cases::*};
use edt_calendar::presets::ecole_plus_2026_2027;
use edt_domain::repository::TimetableRepository;
use edt_domain::*;
use edt_persistence::SqlStore;
use edt_solver::cpsat::CpSatBackend;
use edt_solver::greedy::GreedyBackend;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

async fn seeded_store() -> SqlStore {
    let store = SqlStore::connect("sqlite::memory:").await.unwrap();
    store.migrate().await.unwrap();
    demo::seed(&store).await.unwrap();
    store
}

#[tokio::test]
async fn demo_data_round_trips() {
    let store = seeded_store().await;
    let mut loaded = load_instance(&store).await.unwrap();
    assert!(loaded.grid.is_some());
    loaded.grid = None;
    let expected = demo::instance();
    assert_eq!(loaded.lessons, expected.lessons);
    assert_eq!(loaded.teachers, expected.teachers);
    assert_eq!(loaded.constraints, expected.constraints);
}

#[tokio::test]
async fn generates_a_valid_version_and_keeps_pins() {
    let store = seeded_store().await;
    let backend = Arc::new(GreedyBackend);

    let r1 = generate_weekly(&store, backend.clone(), &GenerateOptions::default())
        .await
        .unwrap();
    assert_eq!(r1.label, "v1");
    assert_eq!(r1.placed, demo::lessons().len());
    assert!(r1.violations.is_empty(), "{:?}", r1.violations);

    // Pin one placement in a new version, then re-solve: it must be kept.
    let mut tt = store.version(r1.version).await.unwrap().timetable;
    let pinned = Placement {
        pinned: true,
        ..tt.placements[10].clone()
    };
    tt.placements[10] = pinned.clone();
    let manual = NewVersion {
        label: "v1-pinned".into(),
        backend: "manual".into(),
        solve_ms: None,
        soft_penalty: None,
    };
    store.save_version(&manual, &tt).await.unwrap();

    let r2 = generate_weekly(&store, backend, &GenerateOptions::default())
        .await
        .unwrap();
    assert_eq!(r2.pinned_kept, 1);
    assert!(r2.violations.is_empty());
    let latest = latest_timetable(&store).await.unwrap();
    assert!(latest.timetable.placements.contains(&pinned));
}

#[tokio::test]
async fn expands_over_the_year() {
    let store = seeded_store().await;
    generate_weekly(&store, Arc::new(GreedyBackend), &GenerateOptions::default())
        .await
        .unwrap();
    let target = BTreeMap::from([((ClassId(1), SubjectId(1)), 200 * 60)]);
    let report = expand_calendar(&store, &ecole_plus_2026_2027(), &target)
        .await
        .unwrap();
    assert!(report.teaching_days > 150, "{}", report.teaching_days);
    assert_eq!(
        report.deficits.len(),
        1,
        "5 h/week of maths cannot reach 200 h"
    );
    assert!(
        report
            .volumes
            .iter()
            .any(|v| v.class == ClassId(1) && v.subject == SubjectId(1))
    );
}

#[tokio::test]
async fn edit_validate_and_export_a_draft() {
    let store = seeded_store().await;
    let r = generate_weekly(&store, Arc::new(GreedyBackend), &GenerateOptions::default())
        .await
        .unwrap();
    let view = version_view(&store, None).await.unwrap();
    assert_eq!(view.version.info.status, VersionStatus::Draft);
    let lessons = demo::lessons();
    let duration = |id: LessonId| lessons.iter().find(|l| l.id == id).unwrap().duration;
    let first = view
        .version
        .timetable
        .placements
        .iter()
        .find(|p| duration(p.lesson) == 1)
        .unwrap()
        .clone();

    // Pin, then move onto another lesson of the same class: a clash is reported.
    let pinned = edit_placement(
        &store,
        r.version,
        first.lesson,
        &PlacementEdit {
            start: None,
            room: None,
            pinned: Some(true),
        },
    )
    .await
    .unwrap();
    assert!(pinned.violations.is_empty());
    let lesson = demo::lessons()
        .into_iter()
        .find(|l| l.id == first.lesson)
        .unwrap();
    let other = view
        .version
        .timetable
        .placements
        .iter()
        .find(|p| {
            p.lesson != first.lesson
                && demo::lessons().iter().any(|l| {
                    l.id == p.lesson && l.class == lesson.class && l.duration == lesson.duration
                })
        })
        .unwrap();
    let clash = edit_placement(
        &store,
        r.version,
        first.lesson,
        &PlacementEdit {
            start: Some(other.start),
            room: None,
            pinned: None,
        },
    )
    .await
    .unwrap();
    assert!(!clash.violations.is_empty());
    assert!(matches!(
        validate_version(&store, r.version).await,
        Err(edt_application::AppError::Conflict(_))
    ));

    // Move it back: valid again, then freeze it.
    edit_placement(
        &store,
        r.version,
        first.lesson,
        &PlacementEdit {
            start: Some(first.start),
            room: None,
            pinned: None,
        },
    )
    .await
    .unwrap();
    let validated = validate_version(&store, r.version).await.unwrap();
    assert_eq!(validated.version.info.status, VersionStatus::Validated);
    assert!(matches!(
        edit_placement(
            &store,
            r.version,
            first.lesson,
            &PlacementEdit {
                start: None,
                room: None,
                pinned: Some(false)
            }
        )
        .await,
        Err(edt_application::AppError::Conflict(_))
    ));

    let csv = export_class_csv(&store, r.version, ClassId(1))
        .await
        .unwrap();
    assert!(csv.starts_with("\u{feff}Classe;Jour"));
    assert_eq!(
        csv.lines().count(),
        1 + 27,
        "header + 27 sessions for 1AC-A"
    );
}

#[tokio::test]
async fn cpsat_solves_the_demo_school() {
    let runner = CpSatBackend::from_runner_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../python/cpsat-runner"),
    );
    if !runner.is_installed() {
        eprintln!("CP-SAT runner not installed: test skipped");
        return;
    }
    let store = seeded_store().await;
    let opts = GenerateOptions {
        time_limit_s: Some(10),
    };
    let r1 = generate_weekly(&store, Arc::new(runner.clone()), &opts)
        .await
        .unwrap();
    assert_eq!(r1.stats.backend, "cpsat");
    assert_eq!(r1.placed, demo::lessons().len());
    assert!(r1.violations.is_empty(), "{:?}", r1.violations);
    // Second run starts from the first (hint) and keeps nothing pinned.
    let r2 = generate_weekly(&store, Arc::new(runner), &opts)
        .await
        .unwrap();
    assert!(r2.violations.is_empty());
    assert_eq!(r2.label, "v2");
}

#[tokio::test]
async fn exports_the_school_to_fet() {
    let store = seeded_store().await;
    let r = generate_weekly(&store, Arc::new(GreedyBackend), &GenerateOptions::default())
        .await
        .unwrap();
    edit_placement(
        &store,
        r.version,
        demo::lessons()[0].id,
        &PlacementEdit {
            start: None,
            room: None,
            pinned: Some(true),
        },
    )
    .await
    .unwrap();
    let fet = export_fet(&store).await.unwrap();
    assert!(fet.starts_with("<?xml"));
    assert!(fet.trim_end().ends_with("</fet>"));
    let count = |tag: &str| fet.matches(tag).count();
    assert_eq!(count("<Activity>"), demo::lessons().len());
    assert_eq!(
        count("<ConstraintActivityPreferredRooms>"),
        demo::lessons().len()
    );
    assert_eq!(count("<Year>"), 5);
    assert_eq!(
        count("<Number_of_Hours>9</Number_of_Hours>"),
        1,
        "8 slots + lunch"
    );
    // Lunch on 6 days + Wednesday and Saturday afternoons (4 slots each).
    assert!(fet.contains("<Number_of_Break_Times>14</Number_of_Break_Times>"));
    assert_eq!(count("<ConstraintTeacherNotAvailableTimes>"), 1);
    assert_eq!(
        count("<Permanently_Locked>true</Permanently_Locked>"),
        2,
        "time + room of the pinned session"
    );
}
