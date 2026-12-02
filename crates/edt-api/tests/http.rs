use axum::body::Body;
use axum::http::{Request, StatusCode};
use edt_api::{AppState, router};
use edt_persistence::SqlStore;
use edt_solver::greedy::GreedyBackend;
use http_body_util::BodyExt;
use std::sync::Arc;
use tower::ServiceExt;

async fn app() -> axum::Router {
    let store = SqlStore::connect("sqlite::memory:").await.unwrap();
    store.migrate().await.unwrap();
    edt_application::demo::seed(&store).await.unwrap();
    let state = AppState {
        store,
        backend: Arc::new(GreedyBackend),
        calendar: Arc::new(edt_calendar::presets::ecole_plus_2026_2027()),
    };
    router(state, None)
}

async fn call(app: &axum::Router, method: &str, uri: &str) -> (StatusCode, serde_json::Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    )
}

#[tokio::test]
async fn end_to_end_generate_then_read() {
    let app = app().await;

    let (s, body) = call(&app, "GET", "/health").await;
    assert_eq!((s, body["status"].as_str()), (StatusCode::OK, Some("ok")));

    let (s, _) = call(&app, "GET", "/api/timetables/latest").await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    let (s, report) = call(&app, "POST", "/api/timetables/generate").await;
    assert_eq!(s, StatusCode::OK, "{report}");
    assert_eq!(report["label"], "v1");
    assert_eq!(report["violations"].as_array().unwrap().len(), 0);

    let (s, latest) = call(&app, "GET", "/api/timetables/latest").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        latest["timetable"]["placements"].as_array().unwrap().len(),
        edt_application::demo::lessons().len()
    );

    let (s, _) = call(&app, "GET", "/api/timetables/999").await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    let (s, cal) = call(&app, "GET", "/api/calendar").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(cal["first_day"], "2026-09-07");

    let (s, annual) = call(&app, "GET", "/api/calendar/annual").await;
    assert_eq!(s, StatusCode::OK);
    assert!(annual["sessions"].as_u64().unwrap() > 0);
}
