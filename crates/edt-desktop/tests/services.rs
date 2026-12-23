//! The two adapters behind `TimetableService` behave the same: the same
//! scenario runs on the embedded database and on the school's API.

use edt_application::use_cases;
use edt_desktop::service::{HttpService, InProcessService, Mode, ServiceError, TimetableService};
use edt_domain::SchoolData;
use edt_persistence::SqlStore;
use edt_solver::greedy::GreedyBackend;
use std::sync::Arc;
use std::time::Duration;

async fn demo_store() -> SqlStore {
    let store = SqlStore::connect("sqlite::memory:").await.unwrap();
    store.migrate().await.unwrap();
    edt_application::demo::seed(&store).await.unwrap();
    store
}

async fn standalone() -> (InProcessService, SqlStore) {
    let store = demo_store().await;
    let service =
        InProcessService::new(store.clone(), Arc::new(GreedyBackend), "test.sqlite".into());
    (service, store)
}

/// The real API router on a random local port.
async fn connected() -> (HttpService, SqlStore) {
    let store = demo_store().await;
    let state = edt_api::AppState {
        store: store.clone(),
        backend: Arc::new(GreedyBackend),
        cache: edt_cache::Cache::memory(Duration::from_secs(60)),
        assistant: None,
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        axum::serve(listener, edt_api::router(state, None))
            .await
            .unwrap();
    });
    (
        HttpService::new(&url, Duration::from_secs(30)).unwrap(),
        store,
    )
}

/// Load, solve, reload, then import the school back over the draft.
async fn scenario(service: &dyn TimetableService, store: &SqlStore) {
    let first = service.snapshot().await.unwrap();
    assert!(!first.instance.teachers.is_empty());
    assert!(
        first.instance.grid.is_some(),
        "the grid comes with the school"
    );
    assert!(first.version.is_none(), "no version before the first solve");

    let solved = service.solve(10).await.unwrap();
    assert_eq!(solved.label, "v1");
    assert_eq!(solved.backend, "greedy");
    assert!(solved.placed > 0);

    let after = service.snapshot().await.unwrap();
    let version = after.version.expect("the solve saved a version");
    assert_eq!(version.info.label, "v1");
    assert_eq!(after.violations, solved.violations);

    let data = SchoolData {
        teachers: after.instance.teachers.clone(),
        rooms: after.instance.rooms.clone(),
        classes: after.instance.classes.clone(),
        subjects: after.instance.subjects.clone(),
        lessons: after.instance.lessons.clone(),
        constraints: Vec::new(),
    };
    // A validated version is only replaced on confirmation.
    assert_eq!(after.violations, 0, "the demo school solves cleanly");
    use_cases::validate_version(store, version.info.id)
        .await
        .unwrap();
    match service.import_school(&data, false).await {
        Err(ServiceError::NeedsReplace(m)) => assert!(m.contains("validées"), "{m}"),
        other => panic!("expected NeedsReplace, got {other:?}"),
    }
    let report = service.import_school(&data, true).await.unwrap();
    assert_eq!(report.teachers, data.teachers.len());
    assert_eq!(report.versions_removed, 1);
    assert!(service.snapshot().await.unwrap().version.is_none());
}

#[tokio::test]
async fn standalone_mode_runs_the_use_cases_locally() {
    let (service, store) = standalone().await;
    assert_eq!(service.mode(), Mode::Standalone);
    assert_eq!(service.location(), "test.sqlite");
    assert_eq!(service.solver(), "greedy");
    scenario(&service, &store).await;
}

#[tokio::test]
async fn connected_mode_calls_the_school_api() {
    let (service, store) = connected().await;
    assert_eq!(service.mode(), Mode::Connected);
    assert!(service.location().starts_with("http://127.0.0.1:"));
    scenario(&service, &store).await;
}

#[tokio::test]
async fn an_unreachable_server_is_reported_as_offline() {
    // Port 9 (discard) is closed on test machines.
    let service = HttpService::new("http://127.0.0.1:9", Duration::from_secs(5)).unwrap();
    match service.snapshot().await {
        Err(ServiceError::Offline(m)) => assert!(m.contains("127.0.0.1:9"), "{m}"),
        other => panic!("expected Offline, got {other:?}"),
    }
}

#[tokio::test]
async fn the_database_file_is_shown_without_its_options() {
    assert_eq!(
        edt_desktop::service::database_file("sqlite://edt.sqlite?mode=rwc"),
        "edt.sqlite"
    );
    assert_eq!(
        edt_desktop::service::database_file("sqlite://C:/Users/x/data/ecole.sqlite?mode=rwc"),
        "ecole.sqlite"
    );
}
