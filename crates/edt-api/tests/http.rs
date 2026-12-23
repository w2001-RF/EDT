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
    app_with(None).await
}

async fn app_with(
    assistant: Option<Arc<dyn edt_application::assistant::AssistantClient>>,
) -> axum::Router {
    let store = SqlStore::connect("sqlite::memory:").await.unwrap();
    store.migrate().await.unwrap();
    edt_application::demo::seed(&store).await.unwrap();
    let state = AppState {
        store,
        backend: Arc::new(GreedyBackend),
        cache: edt_cache::Cache::memory(std::time::Duration::from_secs(60)),
        assistant,
    };
    router(state, None)
}

/// A stand-in for `python/ai-service`, listening on a random port.
async fn fake_ai_service() -> String {
    use axum::extract::Path;
    use axum::routing::post;
    let app = axum::Router::new().route(
        "/v1/{tool}",
        post(
            |Path(tool): Path<String>, axum::Json(payload): axum::Json<Value>| async move {
                match tool.as_str() {
                    "propose-constraint" => {
                        assert!(payload["catalog"]["teachers"].is_array());
                        (
                            StatusCode::OK,
                            axum::Json(json!({
                                "constraint": {
                                    "type": "TeacherUnavailable", "teacher": 8, "day": "WED",
                                    "half_day": "afternoon", "strength": { "kind": "hard" }
                                },
                                "explanation": "compris"
                            })),
                        )
                    }
                    "explain-conflict" => (
                        StatusCode::OK,
                        axum::Json(json!({ "text": "pas de solution", "suggestions": [] })),
                    ),
                    _ => (
                        StatusCode::SERVICE_UNAVAILABLE,
                        axum::Json(json!({ "detail": "LLM indisponible" })),
                    ),
                }
            },
        ),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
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
        "/api/timetables/{id}/diff",
        "/api/calendar",
        "/api/calendar/annual",
        "/api/calendar/exceptional-days",
        "/api/calendar/holidays/confirm",
        "/api/absences",
        "/api/absences/{id}",
        "/api/absences/{id}/covers",
        "/api/absences/{id}/auto-cover",
        "/api/absences/{id}/period",
        "/api/teachers/{id}/week",
        "/api/teachers/{id}/proposals",
        "/api/teachers/{id}/proposals/answer",
    ] {
        assert!(paths.contains_key(p), "missing {p}");
    }
    // Query strings are documented as such (not as path parameters).
    for (path, name) in [
        ("/api/timetables/{id}/export.csv", "class"),
        ("/api/timetables/{id}/diff", "against"),
        ("/api/teachers/{id}/week", "date"),
        ("/api/teachers/{id}/proposals", "from"),
    ] {
        let params = paths[path]["get"]["parameters"].as_array().unwrap();
        let p = params.iter().find(|p| p["name"] == name).unwrap();
        assert_eq!(p["in"], "query", "{path} {name}");
    }
    for schema in [
        "Instance",
        "VersionView",
        "Violation",
        "GenerationReport",
        "ConstraintSpec",
        "AbsenceDetail",
        "VolumeLine",
        "TimetableDiff",
        "StoredConstraint",
        "SchoolData",
        "WhatIfResult",
        "ConstraintProposal",
        // Contract of the AI service.
        "ConstraintQuestion",
        "ConstraintDraft",
        "ConflictFacts",
        "CoverFacts",
        "WhatIfFacts",
        "WhatIfSummary",
        "Explanation",
        "SubstituteAdvice",
        "TeacherWeek",
        "Proposal",
        "ProposalOutcome",
    ] {
        assert!(
            doc["components"]["schemas"].get(schema).is_some(),
            "missing schema {schema}"
        );
    }
}

#[tokio::test]
async fn absences_covers_periods_and_cached_volumes() {
    let app = app().await;
    let (s, _) = call(&app, "POST", "/api/timetables/generate", None).await;
    assert_eq!(s, StatusCode::OK);
    let (_, health) = call(&app, "GET", "/health", None).await;
    assert_eq!(health["cache"], "memory");

    let (s, list) = call(&app, "GET", "/api/absences", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(list.as_array().unwrap().len(), 3);
    let tazi = list
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["teacher_name"] == "M. Tazi")
        .unwrap()
        .clone();
    assert_eq!(tazi["status"], "to_cover");
    assert_eq!(tazi["suggest_period"], false);
    assert!(tazi["sessions"].as_u64().unwrap() > 1);
    let id = tazi["id"].as_u64().unwrap();

    let (s, annual) = call(&app, "GET", "/api/calendar/annual", None).await;
    assert_eq!(s, StatusCode::OK);
    let lost = |a: &Value| {
        a["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["lost_absences"].as_u64().unwrap())
            .sum::<u64>()
    };
    let lost_before = lost(&annual);

    // Cover the first session by hand, the rest automatically.
    let (s, detail) = call(&app, "GET", &format!("/api/absences/{id}"), None).await;
    assert_eq!(s, StatusCode::OK);
    let session = detail["sessions"][0].clone();
    let option = session["options"][0].clone();
    assert_eq!(option["qualified"], true);
    let (s, detail) = call(
        &app,
        "PUT",
        &format!("/api/absences/{id}/covers"),
        Some(json!({
            "date": session["date"],
            "lesson": session["lesson"],
            "cover": option["cover"],
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{detail}");
    assert_eq!(detail["summary"]["covered"], 1);
    let (s, detail) = call(
        &app,
        "POST",
        &format!("/api/absences/{id}/auto-cover"),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(detail["summary"]["status"], "covered");

    // The write cleared the cached annual report: fewer lost hours now.
    let (_, annual) = call(&app, "GET", "/api/calendar/annual", None).await;
    assert!(lost(&annual) < lost_before);

    // A new long absence becomes a period version with a new substitute.
    let (s, declared) = call(
        &app,
        "POST",
        "/api/absences",
        Some(json!({
            "teacher": 9, "first": "2027-01-04", "last": "2027-03-19", "reason": null
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{declared}");
    assert_eq!(declared["summary"]["suggest_period"], true);
    let long = declared["summary"]["id"].as_u64().unwrap();
    let (s, planned) = call(
        &app,
        "POST",
        &format!("/api/absences/{long}/period"),
        Some(json!({ "substitute": { "kind": "new", "name": "M. Vacataire" } })),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{planned}");
    assert_eq!(planned["summary"]["status"], "period_created");
    assert_eq!(planned["period"]["strategy"], "same_slots");
    let version = planned["period"]["version"]["id"].as_u64().unwrap();
    let (s, diff) = call(
        &app,
        "GET",
        &format!("/api/timetables/{version}/diff"),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(diff["diff"]["teacher_changed"], 10, "SVT, 5 classes x 2 h");
    let (s, _) = call(
        &app,
        "POST",
        &format!("/api/absences/{long}/auto-cover"),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::CONFLICT);

    // Bad input is a 400.
    let (s, _) = call(
        &app,
        "POST",
        "/api/absences",
        Some(json!({ "teacher": 1, "first": "2027-01-10", "last": "2027-01-04", "reason": null })),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // Calendar edits show up in the timeline.
    let (s, cal) = call(
        &app,
        "POST",
        "/api/calendar/exceptional-days",
        Some(json!({ "date": "2026-10-05", "label": "Journée pédagogique" })),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{cal}");
    let day = |cal: &Value, date: &str| {
        cal["days"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["date"] == date)
            .unwrap()
            .clone()
    };
    assert_eq!(day(&cal, "2026-10-05")["kind"], "exceptional");
    assert!(
        cal["provisional"]
            .as_array()
            .unwrap()
            .contains(&json!("Aïd Al-Fitr"))
    );
    let (s, cal) = call(
        &app,
        "POST",
        "/api/calendar/holidays/confirm",
        Some(json!({ "label": "Aïd Al-Fitr", "shift_days": 0 })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(day(&cal, "2027-03-10")["kind"], "public_holiday");
    let (_, cached) = call(&app, "GET", "/api/calendar", None).await;
    assert_eq!(day(&cached, "2027-03-10")["kind"], "public_holiday");
}

#[tokio::test]
async fn mobile_routes_week_proposals_and_answers() {
    let app = app().await;
    call(&app, "POST", "/api/timetables/generate", None).await;
    // M. Tazi (5) is absent on 14 and 15 September; the school covers it.
    let (_, list) = call(&app, "GET", "/api/absences", None).await;
    let tazi = list
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["teacher"] == 5)
        .unwrap();
    let id = tazi["id"].as_u64().unwrap();
    let (s, detail) = call(
        &app,
        "POST",
        &format!("/api/absences/{id}/auto-cover"),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let first = &detail["sessions"][0];
    assert_eq!(first["cover_status"], "proposed");
    let teacher = first["cover"]["teacher"].as_u64().unwrap();

    let (s, props) = call(
        &app,
        "GET",
        &format!("/api/teachers/{teacher}/proposals"),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let p = props
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["date"] == first["date"] && p["lesson"] == first["lesson"])
        .expect("proposed to the chosen teacher");
    assert_eq!(p["absent_teacher"], tazi["teacher_name"]);
    assert!(p["instructions"].as_str().unwrap().contains("chapitre 3"));
    assert!(
        p.get("reason").is_none(),
        "the reason stays with the school"
    );

    let answer =
        json!({ "absence": id, "date": first["date"], "lesson": first["lesson"], "accept": true });
    let (s, out) = call(
        &app,
        "POST",
        &format!("/api/teachers/{teacher}/proposals/answer"),
        Some(answer.clone()),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(out["accepted"], true);
    // Another teacher cannot answer it.
    let (s, _) = call(
        &app,
        "POST",
        "/api/teachers/12/proposals/answer",
        Some(answer),
    )
    .await;
    assert_eq!(s, StatusCode::CONFLICT);

    let date = first["date"].as_str().unwrap();
    let (s, week) = call(
        &app,
        "GET",
        &format!("/api/teachers/{teacher}/week?date={date}"),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(week["days"].as_array().unwrap().len(), 6);
    let covering: Vec<&Value> = week["days"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|d| d["sessions"].as_array().unwrap())
        .filter(|s| !s["covering"].is_null())
        .collect();
    assert!(
        covering
            .iter()
            .any(|s| s["covering"]["status"] == "accepted")
    );

    let (s, _) = call(&app, "GET", "/api/teachers/999/week?date=2026-09-14", None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn constraints_import_and_what_if() {
    let app = app().await;
    let (s, list) = call(&app, "GET", "/api/constraints", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(list.as_array().unwrap().len(), 1);

    let constraint = json!({
        "spec": { "type": "SubjectInMorning", "subject": 1, "strength": { "kind": "soft", "weight": 5 } },
        "source_text": "Les maths le matin",
        "from_ai": true
    });
    let (s, stored) = call(&app, "POST", "/api/constraints", Some(constraint)).await;
    assert_eq!(s, StatusCode::OK, "{stored}");
    let id = stored["id"].as_u64().unwrap();
    let (s, bad) = call(
        &app,
        "POST",
        "/api/constraints",
        Some(json!({ "spec": { "type": "SubjectInMorning", "subject": 99,
                               "strength": { "kind": "hard" } }, "from_ai": false })),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{bad}");
    let (s, _) = call(&app, "DELETE", &format!("/api/constraints/{id}"), None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (s, _) = call(&app, "DELETE", &format!("/api/constraints/{id}"), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    let (s, _) = call(&app, "POST", "/api/timetables/generate", None).await;
    assert_eq!(s, StatusCode::OK);
    let (s, r) = call(
        &app,
        "POST",
        "/api/what-if",
        Some(
            json!({ "add": [{ "type": "TeacherUnavailable", "teacher": 1, "day": "TUE",
                               "half_day": null, "strength": { "kind": "hard" } }] }),
        ),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(r["feasible"], true);
    assert!(r["diff"]["moved"].is_u64());

    // Import: inconsistent data is refused, the instance replaced otherwise.
    let (_, instance) = call(&app, "GET", "/api/instance", None).await;
    let mut data = json!({
        "teachers": instance["teachers"], "rooms": instance["rooms"],
        "classes": instance["classes"], "subjects": instance["subjects"],
        "lessons": instance["lessons"]
    });
    data["lessons"][0]["teacher"] = json!(99);
    let (s, e) = call(&app, "POST", "/api/instance/import", Some(data.clone())).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(e["error"].as_str().unwrap().contains("enseignant inconnu"));
    data["lessons"][0]["teacher"] = instance["lessons"][0]["teacher"].clone();
    let (s, report) = call(&app, "POST", "/api/instance/import", Some(data)).await;
    assert_eq!(s, StatusCode::OK, "{report}");
    assert_eq!(report["versions_removed"], 1);
    assert_eq!(report["constraints"], 0);
    let (_, list) = call(&app, "GET", "/api/constraints", None).await;
    assert_eq!(list.as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn assistant_routes_forward_to_the_ai_service() {
    // Not configured: 503 with a clear message.
    let app = app().await;
    let (_, health) = call(&app, "GET", "/health", None).await;
    assert_eq!(health["assistant"], false);
    let (s, e) = call(
        &app,
        "POST",
        "/api/assistant/propose-constraint",
        Some(json!({ "text": "Mme Benani pas le mercredi après-midi" })),
    )
    .await;
    assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
    assert!(e["error"].as_str().unwrap().contains("non configuré"));

    let url = fake_ai_service().await;
    let client =
        edt_api::assistant::HttpAssistant::new(&url, std::time::Duration::from_secs(5)).unwrap();
    let app = app_with(Some(Arc::new(client))).await;
    let (_, health) = call(&app, "GET", "/health", None).await;
    assert_eq!(health["assistant"], true);

    let (s, p) = call(
        &app,
        "POST",
        "/api/assistant/propose-constraint",
        Some(json!({ "text": "Mme Benani pas le mercredi après-midi", "lang": "fr" })),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{p}");
    assert_eq!(
        p["description"],
        "Mme Benani n'enseigne pas le mercredi après-midi (obligatoire)"
    );
    assert_eq!(p["problems"], json!([]));

    let (s, e) = call(
        &app,
        "POST",
        "/api/assistant/explain-conflict",
        Some(json!({ "conflict": { "reason": "x", "lessons": [1], "constraints": [] } })),
    )
    .await;
    assert_eq!(
        (s, e["text"].as_str()),
        (StatusCode::OK, Some("pas de solution"))
    );

    // The service's own 503 is passed on.
    let (s, _) = call(&app, "POST", "/api/timetables/generate", None).await;
    assert_eq!(s, StatusCode::OK);
    let (s, e) = call(&app, "POST", "/api/absences/1/advice?lang=fr", None).await;
    assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE, "{e}");
    assert!(e["error"].as_str().unwrap().contains("LLM indisponible"));
}
