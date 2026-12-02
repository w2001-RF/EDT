use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use edt_api::{AppState, router};
use edt_persistence::SqlStore;
use edt_solver::greedy::GreedyBackend;
use http_body_util::BodyExt;
use serde_json::{Value, json};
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

async fn raw(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, String, Vec<u8>) {
    let mut req = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(v) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let ctype = res
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|v| v.to_str().unwrap().to_owned())
        .unwrap_or_default();
    (
        status,
        ctype,
        res.into_body().collect().await.unwrap().to_bytes().to_vec(),
    )
}

async fn call(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let (s, _, bytes) = raw(app, method, uri, body).await;
    (s, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn end_to_end_generate_edit_validate_export() {
    let app = app().await;

    let (s, body) = call(&app, "GET", "/health", None).await;
    assert_eq!(
        (s, body["solver"].as_str()),
        (StatusCode::OK, Some("greedy"))
    );

    let (s, _) = call(&app, "GET", "/api/timetables/latest", None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    let (s, report) = call(&app, "POST", "/api/timetables/generate", None).await;
    assert_eq!(s, StatusCode::OK, "{report}");
    assert_eq!(report["label"], "v1");
    assert_eq!(report["violations"].as_array().unwrap().len(), 0);
    let id = report["version"].as_u64().unwrap();

    let (s, view) = call(&app, "GET", "/api/timetables/latest", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(view["version"]["status"], "draft");
    let placements = view["version"]["timetable"]["placements"]
        .as_array()
        .unwrap();
    assert_eq!(placements.len(), edt_application::demo::lessons().len());

    // Pin a session.
    let lesson = placements[0]["lesson"].as_u64().unwrap();
    let (s, edited) = call(
        &app,
        "PATCH",
        &format!("/api/timetables/{id}/placements/{lesson}"),
        Some(json!({ "pinned": true })),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{edited}");
    let p = edited["version"]["timetable"]["placements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["lesson"] == lesson)
        .unwrap()
        .clone();
    assert_eq!(p["pinned"], true);

    // Validate, then editing is refused.
    let (s, v) = call(
        &app,
        "POST",
        &format!("/api/timetables/{id}/validate"),
        None,
    )
    .await;
    assert_eq!(
        (s, v["version"]["status"].as_str()),
        (StatusCode::OK, Some("validated"))
    );
    let (s, err) = call(
        &app,
        "PATCH",
        &format!("/api/timetables/{id}/placements/{lesson}"),
        Some(json!({ "pinned": false })),
    )
    .await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert!(err["error"].as_str().unwrap().contains("validated"));

    let (s, ctype, csv) = raw(
        &app,
        "GET",
        &format!("/api/timetables/{id}/export.csv?class=1"),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert!(ctype.starts_with("text/csv"));
    assert!(String::from_utf8(csv).unwrap().contains("Mathématiques"));

    let (s, list) = call(&app, "GET", "/api/timetables", None).await;
    assert_eq!((s, list.as_array().unwrap().len()), (StatusCode::OK, 1));

    let (s, _) = call(&app, "GET", "/api/timetables/999", None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    let (s, ctype, fet) = raw(&app, "GET", "/api/instance/export.fet", None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(ctype.starts_with("application/xml"), "{ctype}");
    assert!(String::from_utf8_lossy(&fet).contains("<Activities_List>"));

    let (s, cal) = call(&app, "GET", "/api/calendar", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(cal["first_day"], "2026-09-07");
    assert_eq!(
        cal["days"][0]["kind"], "staggered_start",
        "timeline starts with the staggered start"
    );

    let (s, annual) = call(&app, "GET", "/api/calendar/annual", None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(annual["sessions"].as_u64().unwrap() > 0);
}

#[tokio::test]
async fn openapi_document_lists_every_route() {
    let app = app().await;
    let (s, doc) = call(&app, "GET", "/api/openapi.json", None).await;
    assert_eq!(s, StatusCode::OK);
    let paths = doc["paths"].as_object().unwrap();
    for p in [
        "/health",
        "/api/instance",
        "/api/instance/export.fet",
        "/api/timetables",
        "/api/timetables/generate",
        "/api/timetables/latest",
        "/api/timetables/{id}",
        "/api/timetables/{id}/placements/{lesson}",
        "/api/timetables/{id}/validate",
        "/api/timetables/{id}/export.csv",
        "/api/calendar",
        "/api/calendar/annual",
    ] {
        assert!(paths.contains_key(p), "missing {p}");
    }
    for schema in [
        "Instance",
        "VersionView",
        "Violation",
        "GenerationReport",
        "ConstraintSpec",
    ] {
        assert!(
            doc["components"]["schemas"].get(schema).is_some(),
            "missing schema {schema}"
        );
    }
}
