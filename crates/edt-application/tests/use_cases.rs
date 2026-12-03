use edt_application::annual::*;
use edt_application::{AppError, demo, use_cases::*};
use edt_domain::repository::{TeacherRepository, TimetableRepository};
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
        ..Default::default()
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
    let report = expand_calendar(&store, &target).await.unwrap();
    assert!(report.teaching_days > 150, "{}", report.teaching_days);
    let line = |class, subject| {
        report
            .lines
            .iter()
            .find(|l| l.class == ClassId(class) && l.subject == SubjectId(subject))
            .unwrap()
    };
    let maths = line(1, 1);
    assert_eq!(maths.target_minutes, 200 * 60);
    assert!(
        maths.gap_minutes() > 0,
        "5 h/week of maths cannot reach 200 h"
    );
    assert!(maths.lost_holidays > 0 && maths.lost_ramadan > 0);
    // The demo absences are not covered yet: their sessions are lost.
    assert!(
        line(1, 2).lost_absences > 0,
        "Mme Chraibi's Arabic, 14 weeks"
    );
    assert_eq!(line(4, 1).lost_absences, 0, "Mme Zahraoui is never absent");
    for l in &report.lines {
        assert_eq!(
            l.nominal_minutes,
            l.planned_minutes
                + l.lost_holidays
                + l.lost_provisional
                + l.lost_exceptional
                + l.lost_ramadan
                + l.lost_absences
        );
    }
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

fn date(y: i32, m: u32, d: u32) -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

async fn absence_of(store: &SqlStore, teacher: u32) -> AbsenceSummary {
    list_absences(store)
        .await
        .unwrap()
        .into_iter()
        .find(|a| a.absence.teacher == TeacherId(teacher))
        .unwrap()
}

#[tokio::test]
async fn covers_a_short_absence_session_by_session() {
    let store = seeded_store().await;
    generate_weekly(&store, Arc::new(GreedyBackend), &GenerateOptions::default())
        .await
        .unwrap();
    let all = list_absences(&store).await.unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(
        all.iter().filter(|a| a.suggest_period).count(),
        1,
        "only the maternity leave is long"
    );

    // M. Tazi (French, 15 h/week), Monday 14 and Tuesday 15 September.
    let tazi = absence_of(&store, 5).await;
    assert_eq!(tazi.absence.status, AbsenceStatus::ToCover);
    let detail = absence_detail(&store, tazi.absence.id).await.unwrap();
    assert_eq!(detail.sessions.len(), detail.summary.sessions);
    assert!(!detail.sessions.is_empty());
    let first = &detail.sessions[0];
    let best = &first.options[0];
    assert!(best.qualified, "Mme Lahlou also teaches French");
    assert_eq!(
        best.cover,
        Cover::Teacher {
            teacher: TeacherId(6)
        }
    );

    // A teacher who cannot teach French is refused as a substitute.
    let refused = assign_cover(
        &store,
        tazi.absence.id,
        &CoverChoice {
            date: first.session.date,
            lesson: first.session.lesson,
            cover: Cover::Teacher {
                teacher: TeacherId(12),
            },
        },
    )
    .await;
    assert!(
        matches!(
            refused,
            Err(AppError::BadRequest(_) | AppError::Conflict(_))
        ),
        "{refused:?}"
    );

    let one = assign_cover(
        &store,
        tazi.absence.id,
        &CoverChoice {
            date: first.session.date,
            lesson: first.session.lesson,
            cover: best.cover,
        },
    )
    .await
    .unwrap();
    assert_eq!(one.summary.covered, 1);
    assert_eq!(one.summary.absence.status, AbsenceStatus::ToCover);
    assert_eq!(one.sessions[0].cover, Some(best.cover));

    let all_done = auto_cover(&store, tazi.absence.id).await.unwrap();
    assert_eq!(all_done.summary.covered, all_done.summary.sessions);
    assert_eq!(all_done.summary.absence.status, AbsenceStatus::Covered);
    assert!(all_done.sessions.iter().all(|s| s.cover.is_some()));
}

#[tokio::test]
async fn a_long_absence_becomes_a_validated_period_version() {
    let store = seeded_store().await;
    let base = generate_weekly(&store, Arc::new(GreedyBackend), &GenerateOptions::default())
        .await
        .unwrap();
    let before = expand_calendar(&store, &BTreeMap::new()).await.unwrap();
    let arabic = |r: &AnnualReport| {
        r.lines
            .iter()
            .find(|l| l.class == ClassId(1) && l.subject == SubjectId(2))
            .unwrap()
            .clone()
    };
    assert!(arabic(&before).lost_absences > 0);

    let chraibi = absence_of(&store, 3).await;
    let detail = plan_long_absence(
        &store,
        Arc::new(GreedyBackend),
        chraibi.absence.id,
        &PeriodRequest {
            substitute: SubstituteChoice::New {
                name: "Mme Vacataire".into(),
            },
            time_limit_s: Some(10),
        },
    )
    .await
    .unwrap();
    assert_eq!(detail.summary.absence.status, AbsenceStatus::PeriodCreated);
    assert!(detail.sessions.is_empty());
    let plan = detail.period.unwrap();
    assert_eq!(plan.strategy, Some(edt_repair::ReplanStrategy::SameSlots));
    assert_eq!(plan.version.parent, Some(base.version));
    assert_eq!(plan.version.period.unwrap().first, date(2026, 11, 2));
    assert_eq!(plan.diff.moved, 0);
    assert_eq!(plan.diff.teacher_changed, 15, "3 classes x 5 h of Arabic");
    let substitute = plan.substitute.unwrap();
    assert_eq!(
        store.teacher(substitute).await.unwrap().subjects,
        vec![SubjectId(2)]
    );

    // The base week is unchanged and still the latest one.
    assert_eq!(
        latest_timetable(&store).await.unwrap().info.id,
        base.version
    );
    // A draft period version is not in effect yet.
    let draft = expand_calendar(&store, &BTreeMap::new()).await.unwrap();
    assert!(draft.period_versions.is_empty());

    let view = validate_version(&store, plan.version.id).await.unwrap();
    assert!(view.violations.is_empty());
    let after = expand_calendar(&store, &BTreeMap::new()).await.unwrap();
    assert_eq!(after.period_versions, vec![plan.version.id]);
    assert_eq!(arabic(&after).lost_absences, 0, "the substitute teaches");
    assert_eq!(
        arabic(&after).planned_minutes,
        arabic(&before).planned_minutes + arabic(&before).lost_absences
    );

    // A covered absence cannot be covered again.
    assert!(matches!(
        auto_cover(&store, chraibi.absence.id).await,
        Err(AppError::Conflict(_))
    ));
    let d = version_diff(&store, plan.version.id, None).await.unwrap();
    assert_eq!(d.from.id, base.version);
}

#[tokio::test]
async fn calendar_edits_are_stored_and_change_the_volumes() {
    let store = seeded_store().await;
    generate_weekly(&store, Arc::new(GreedyBackend), &GenerateOptions::default())
        .await
        .unwrap();
    let before = expand_calendar(&store, &BTreeMap::new()).await.unwrap();

    let cal = add_exceptional_day(
        &store,
        &ExceptionalDay {
            date: date(2026, 10, 5),
            label: "Journée pédagogique".into(),
        },
    )
    .await
    .unwrap();
    assert_eq!(
        cal.classify(date(2026, 10, 5)),
        edt_calendar::DayKind::Exceptional
    );
    assert!(
        add_exceptional_day(
            &store,
            &ExceptionalDay {
                date: date(2027, 8, 1),
                label: "Été".into(),
            },
        )
        .await
        .is_err()
    );
    let after = expand_calendar(&store, &BTreeMap::new()).await.unwrap();
    assert_eq!(after.teaching_days, before.teaching_days - 1);
    assert!(after.lines.iter().any(|l| l.lost_exceptional > 0));

    confirm_holiday(
        &store,
        &HolidayConfirmation {
            label: "Aïd Al-Fitr".into(),
            shift_days: 1,
        },
    )
    .await
    .unwrap();
    let stored = load_calendar(&store).await.unwrap();
    assert_eq!(
        stored.classify(date(2027, 3, 12)),
        edt_calendar::DayKind::PublicHoliday
    );
    assert!(matches!(
        confirm_holiday(
            &store,
            &HolidayConfirmation {
                label: "Aïd Al-Fitr".into(),
                shift_days: 0,
            },
        )
        .await,
        Err(AppError::BadRequest(_))
    ));
}
