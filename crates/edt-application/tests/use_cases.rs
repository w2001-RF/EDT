use edt_application::{demo, use_cases::*};
use edt_calendar::presets::ecole_plus_2026_2027;
use edt_domain::repository::TimetableRepository;
use edt_domain::*;
use edt_persistence::SqlStore;
use edt_solver::greedy::GreedyBackend;
use std::collections::BTreeMap;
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
    let loaded = load_instance(&store).await.unwrap();
    let expected = demo::instance();
    assert_eq!(loaded.lessons, expected.lessons);
    assert_eq!(loaded.teachers, expected.teachers);
    assert_eq!(loaded.constraints, expected.constraints);
}

#[tokio::test]
async fn generates_a_valid_version_and_keeps_pins() {
    let store = seeded_store().await;
    let backend = Arc::new(GreedyBackend);

    let r1 = generate_weekly(&store, backend.clone()).await.unwrap();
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
    store
        .save_version("v1-pinned", "manual", &tt)
        .await
        .unwrap();

    let r2 = generate_weekly(&store, backend).await.unwrap();
    assert_eq!(r2.pinned_kept, 1);
    assert!(r2.violations.is_empty());
    let latest = latest_timetable(&store).await.unwrap();
    assert!(latest.timetable.placements.contains(&pinned));
}

#[tokio::test]
async fn expands_over_the_year() {
    let store = seeded_store().await;
    generate_weekly(&store, Arc::new(GreedyBackend))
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
