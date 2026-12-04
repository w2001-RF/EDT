//! Constraints, import, what-if and the assistant use cases, with a fake
//! LLM tier that records what it receives.

use edt_application::assistant::*;
use edt_application::school::*;
use edt_application::{AppError, AppResult, demo, use_cases::*};
use edt_domain::repository::{AbsenceRepository, TimetableRepository};
use edt_domain::*;
use edt_persistence::SqlStore;
use edt_solver::greedy::GreedyBackend;
use serde_json::{Value, json};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

async fn seeded_store() -> SqlStore {
    let store = SqlStore::connect("sqlite::memory:").await.unwrap();
    store.migrate().await.unwrap();
    demo::seed(&store).await.unwrap();
    store
}

/// Answers each tool with a canned value and keeps every payload.
struct FakeAi {
    answers: Value,
    seen: Mutex<Vec<(String, Value)>>,
}

impl FakeAi {
    fn new(answers: Value) -> Self {
        Self {
            answers,
            seen: Mutex::new(Vec::new()),
        }
    }
    fn payload(&self, tool: &str) -> Value {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|(t, _)| t == tool)
            .map(|(_, p)| p.clone())
            .expect("tool called")
    }
}

impl AssistantClient for FakeAi {
    fn call(
        &self,
        tool: &'static str,
        payload: Value,
    ) -> Pin<Box<dyn Future<Output = AppResult<Value>> + Send + '_>> {
        self.seen.lock().unwrap().push((tool.to_owned(), payload));
        let answer = self.answers[tool].clone();
        Box::pin(async move { Ok(answer) })
    }
}

#[tokio::test]
async fn constraints_are_checked_recorded_and_deleted() {
    let store = seeded_store().await;
    let unknown = RecordedConstraint {
        spec: ConstraintSpec::SubjectInMorning {
            subject: SubjectId(99),
            strength: Strength::Soft { weight: 5 },
        },
        source_text: None,
        from_ai: false,
    };
    assert!(matches!(
        add_constraint(&store, unknown).await,
        Err(AppError::BadRequest(m)) if m.contains("matière inconnue")
    ));

    let morning = RecordedConstraint {
        spec: ConstraintSpec::SubjectInMorning {
            subject: SubjectId(1),
            strength: Strength::Soft { weight: 5 },
        },
        source_text: Some("Les maths plutôt le matin".into()),
        from_ai: true,
    };
    let stored = add_constraint(&store, morning.clone()).await.unwrap();
    let all = list_constraints(&store).await.unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all[1], stored);
    assert_eq!(
        load_instance(&store).await.unwrap().constraints[1],
        morning.spec
    );
    delete_constraint(&store, stored.id).await.unwrap();
    assert_eq!(list_constraints(&store).await.unwrap().len(), 1);
}

#[tokio::test]
async fn import_replaces_the_school_but_protects_validated_versions() {
    let store = seeded_store().await;
    let mut data = SchoolData {
        teachers: demo::teachers(),
        rooms: demo::rooms(),
        classes: demo::classes(),
        subjects: demo::subjects(),
        lessons: demo::lessons(),
        constraints: demo::constraints(),
    };
    data.lessons[0].teacher = TeacherId(77);
    assert!(matches!(
        import_school(&store, &data, false).await,
        Err(AppError::BadRequest(m)) if m.contains("enseignant inconnu")
    ));
    data.lessons = demo::lessons();
    data.classes[0].size = 40;

    let report = generate_weekly(&store, Arc::new(GreedyBackend), &GenerateOptions::default())
        .await
        .unwrap();
    validate_version(&store, report.version).await.unwrap();
    assert!(matches!(
        import_school(&store, &data, false).await,
        Err(AppError::Conflict(_))
    ));

    let done = import_school(&store, &data, true).await.unwrap();
    assert_eq!(done.lessons, demo::lessons().len());
    assert_eq!(done.versions_removed, 1);
    assert_eq!(done.absences_removed, 3);
    assert_eq!(load_instance(&store).await.unwrap().classes[0].size, 40);
    assert!(store.list_versions().await.unwrap().is_empty());
}

#[tokio::test]
async fn what_if_reports_changes_or_the_conflict_without_saving() {
    let store = seeded_store().await;
    let backend = Arc::new(GreedyBackend);
    generate_weekly(&store, backend.clone(), &GenerateOptions::default())
        .await
        .unwrap();

    let tuesday = WhatIfRequest {
        add: vec![ConstraintSpec::TeacherUnavailable {
            teacher: TeacherId(1),
            day: Weekday::Tue,
            half_day: None,
            strength: Strength::Hard,
        }],
        ..WhatIfRequest::default()
    };
    let r = what_if(&store, backend.clone(), &tuesday).await.unwrap();
    assert!(r.feasible);
    assert_eq!(r.constraints.len(), 2);
    let diff = r.diff.expect("compared with v1");
    assert_eq!(diff.moved + diff.unchanged, demo::lessons().len());
    assert!(r.timetable.unwrap().placements.iter().all(|p| {
        demo::lessons()
            .iter()
            .find(|l| l.id == p.lesson)
            .is_some_and(|l| l.teacher != TeacherId(1) || p.start.day != Weekday::Tue)
    }));
    assert_eq!(
        store.list_versions().await.unwrap().len(),
        1,
        "nothing saved"
    );

    let never: Vec<ConstraintSpec> = Weekday::ALL
        .into_iter()
        .map(|day| ConstraintSpec::TeacherUnavailable {
            teacher: TeacherId(1),
            day,
            half_day: None,
            strength: Strength::Hard,
        })
        .collect();
    let r = what_if(
        &store,
        backend.clone(),
        &WhatIfRequest {
            add: never,
            remove: vec![list_constraints(&store).await.unwrap()[0].id],
            time_limit_s: Some(5),
        },
    )
    .await
    .unwrap();
    assert!(!r.feasible);
    assert_eq!(r.constraints.len(), 6, "the recorded one was removed");
    assert!(r.conflict.is_some());
}

#[tokio::test]
async fn proposals_are_typed_described_and_checked() {
    let store = seeded_store().await;
    let ai = FakeAi::new(json!({
        "propose-constraint": {
            "constraint": {
                "type": "TeacherUnavailable",
                "teacher": 8,
                "day": "WED",
                "half_day": "afternoon",
                "strength": { "kind": "hard" }
            },
            "explanation": "Mme Benani indisponible le mercredi après-midi."
        }
    }));
    let p = propose_constraint(
        &store,
        &ai,
        &ProposeConstraintRequest {
            text: "Mme Benani ne travaille pas le mercredi après-midi".into(),
            lang: Lang::Fr,
        },
    )
    .await
    .unwrap();
    assert_eq!(
        p.description.as_deref(),
        Some("Mme Benani n'enseigne pas le mercredi après-midi (obligatoire)")
    );
    assert!(p.problems.is_empty());
    let sent = ai.payload("propose-constraint");
    assert_eq!(sent["catalog"]["teachers"].as_array().unwrap().len(), 13);
    assert_eq!(sent["catalog"]["teachers"][7]["name"], "Mme Benani");

    // Unknown teacher: shown with a problem, cannot be recorded as is.
    let ai = FakeAi::new(json!({
        "propose-constraint": {
            "constraint": { "type": "TeacherMaxGaps", "teacher": 42, "max_per_week": 2,
                            "strength": { "kind": "soft", "weight": 3 } },
            "explanation": "…"
        }
    }));
    let p = propose_constraint(
        &store,
        &ai,
        &ProposeConstraintRequest {
            text: "Pas plus de deux trous pour M. X".into(),
            lang: Lang::Fr,
        },
    )
    .await
    .unwrap();
    assert_eq!(p.problems, vec!["enseignant inconnu teacher#42".to_owned()]);

    // Not a constraint of the DSL: rejected before reaching the user.
    let ai = FakeAi::new(json!({
        "propose-constraint": { "constraint": { "type": "MakeEveryoneHappy" }, "explanation": "" }
    }));
    assert!(matches!(
        propose_constraint(
            &store,
            &ai,
            &ProposeConstraintRequest {
                text: "Que tout le monde soit content".into(),
                lang: Lang::Fr
            }
        )
        .await,
        Err(AppError::Upstream(_))
    ));
}

#[tokio::test]
async fn substitute_advice_never_sees_the_reason() {
    let store = seeded_store().await;
    generate_weekly(&store, Arc::new(GreedyBackend), &GenerateOptions::default())
        .await
        .unwrap();
    let tazi = store
        .all_absences()
        .await
        .unwrap()
        .into_iter()
        .find(|a| a.teacher == TeacherId(5))
        .unwrap();
    assert_eq!(tazi.reason.as_deref(), Some("Événement familial"));

    let detail = edt_application::annual::absence_detail(&store, tazi.id)
        .await
        .unwrap();
    let option = detail.sessions[0].options[0].cover.teacher().unwrap();
    let ai = FakeAi::new(json!({
        "suggest-substitutes": {
            "summary": "Affecter les premières options.",
            "notifications": [{ "teacher": option.0, "message": "Bonjour…" }]
        }
    }));
    let advice = suggest_substitutes(&store, &ai, tazi.id, Lang::Fr)
        .await
        .unwrap();
    assert_eq!(advice.notifications.len(), 1);
    let sent = ai.payload("suggest-substitutes").to_string();
    assert!(sent.contains("M. Tazi"));
    assert!(!sent.contains("familial"), "reason leaked: {sent}");
    assert!(!sent.contains("reason"), "reason field leaked: {sent}");

    // A teacher the engine did not propose cannot be notified.
    let ai = FakeAi::new(json!({
        "suggest-substitutes": {
            "summary": "…",
            "notifications": [{ "teacher": 5, "message": "…" }]
        }
    }));
    assert!(matches!(
        suggest_substitutes(&store, &ai, tazi.id, Lang::Fr).await,
        Err(AppError::Upstream(_))
    ));
}

#[tokio::test]
async fn conflicts_and_what_ifs_are_explained_with_names() {
    let store = seeded_store().await;
    let backend = Arc::new(GreedyBackend);
    generate_weekly(&store, backend.clone(), &GenerateOptions::default())
        .await
        .unwrap();
    let ai = FakeAi::new(json!({
        "explain-conflict": { "text": "Le labo est trop petit.", "suggestions": ["Dédoubler"] },
        "summarize-what-if": { "text": "3 séances bougent." }
    }));
    let e = explain_conflict(
        &store,
        &ai,
        &ExplainConflictRequest {
            conflict: Conflict {
                reason: "2 leçon(s) en conflit".into(),
                lessons: vec![demo::lessons()[0].id],
                constraints: vec![0],
            },
            scenario: None,
            lang: Lang::Fr,
        },
    )
    .await
    .unwrap();
    assert_eq!(e.suggestions, vec!["Dédoubler".to_owned()]);
    let facts = ai.payload("explain-conflict");
    assert_eq!(
        facts["constraints"][0],
        "M. Tazi n'enseigne pas le lundi matin (obligatoire)"
    );
    assert!(
        facts["lessons"][0]
            .as_str()
            .unwrap()
            .starts_with("1AC-A (32 élèves)")
    );

    let advice = run_what_if(
        &store,
        backend,
        &ai,
        &WhatIfQuestion {
            scenario: WhatIfRequest {
                add: vec![ConstraintSpec::TeacherUnavailable {
                    teacher: TeacherId(1),
                    day: Weekday::Mon,
                    half_day: None,
                    strength: Strength::Hard,
                }],
                ..WhatIfRequest::default()
            },
            lang: Lang::Fr,
        },
    )
    .await
    .unwrap();
    assert_eq!(advice.summary, "3 séances bougent.");
    let facts = ai.payload("summarize-what-if");
    assert_eq!(
        facts["scenario"][0],
        "ajout : M. Alami n'enseigne pas le lundi (obligatoire)"
    );
    assert_eq!(facts["feasible"], true);
}
