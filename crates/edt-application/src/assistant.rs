//! The AI assistant, seen from the engine.
//!
//! The LLM runs in the Python `ai-service`; this module decides what it
//! receives. Payloads are built here from the school's data with names
//! already resolved, and they carry no absence reason or other personal
//! detail: a type that has no such field cannot leak it. Every answer is
//! deserialised into a typed value, so a constraint the LLM got wrong is
//! rejected before it reaches the user, let alone the solver.
//!
//! The LLM only translates, explains and proposes; the solver alone
//! produces timetables, and nothing proposed is recorded without the
//! user's confirmation.

use crate::annual::absence_detail;
use crate::school::{Conflict, WhatIfRequest, WhatIfResult, constraint_problems, what_if};
use crate::use_cases::load_instance;
use crate::{AppError, AppResult, SchoolStore};
use chrono::NaiveDate;
use edt_domain::{
    AbsenceId, ClassId, ConstraintSpec, Cover, HalfDay, Instance, LessonId, RoomKind, Slot,
    Strength, SubjectId, TeacherId, TimetableDiff, Weekday,
};
use edt_solver::TimetableBackend;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

/// Language of the assistant's answers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Lang {
    #[default]
    Fr,
    Ar,
}

/// Port to the LLM tier: posts a JSON payload to one of the service's tools
/// and returns its JSON answer.
pub trait AssistantClient: Send + Sync {
    fn call(
        &self,
        tool: &'static str,
        payload: serde_json::Value,
    ) -> Pin<Box<dyn Future<Output = AppResult<serde_json::Value>> + Send + '_>>;
}

async fn ask<T: DeserializeOwned>(
    ai: &dyn AssistantClient,
    tool: &'static str,
    payload: &impl Serialize,
) -> AppResult<T> {
    let payload = serde_json::to_value(payload).map_err(|e| AppError::Internal(e.to_string()))?;
    let answer = ai.call(tool, payload).await?;
    serde_json::from_value(answer)
        .map_err(|e| AppError::Upstream(format!("réponse de l'assistant invalide ({tool}) : {e}")))
}

// ------------------------------------------------------ French descriptions

pub fn weekday_fr(d: Weekday) -> &'static str {
    match d {
        Weekday::Mon => "lundi",
        Weekday::Tue => "mardi",
        Weekday::Wed => "mercredi",
        Weekday::Thu => "jeudi",
        Weekday::Fri => "vendredi",
        Weekday::Sat => "samedi",
    }
}

pub fn room_kind_fr(k: RoomKind) -> &'static str {
    match k {
        RoomKind::Classroom => "salle de classe",
        RoomKind::PhysicsLab => "labo de physique",
        RoomKind::ScienceLab => "labo de SVT",
        RoomKind::ComputerRoom => "salle informatique",
        RoomKind::SportsField => "terrain de sport",
        RoomKind::Gym => "gymnase",
    }
}

fn strength_fr(s: Strength) -> String {
    match s {
        Strength::Hard => "obligatoire".into(),
        Strength::Soft { weight } => format!("souhait, poids {weight}"),
    }
}

fn teacher_name(i: &Instance, t: TeacherId) -> String {
    i.teacher(t)
        .map_or_else(|| t.to_string(), |t| t.name.clone())
}

fn subject_name(i: &Instance, s: SubjectId) -> String {
    i.subject(s)
        .map_or_else(|| s.to_string(), |s| s.name.clone())
}

fn class_code(i: &Instance, c: ClassId) -> String {
    i.class(c).map_or_else(|| c.to_string(), |c| c.code.clone())
}

/// One sentence per constraint, shown before it is confirmed: the user
/// checks exactly what will be recorded, not the LLM's paraphrase.
pub fn describe_constraint(i: &Instance, spec: &ConstraintSpec) -> String {
    match spec {
        ConstraintSpec::TeacherUnavailable {
            teacher,
            day,
            half_day,
            strength,
        } => {
            let when = match half_day {
                None => format!("le {}", weekday_fr(*day)),
                Some(HalfDay::Morning) => format!("le {} matin", weekday_fr(*day)),
                Some(HalfDay::Afternoon) => format!("le {} après-midi", weekday_fr(*day)),
            };
            format!(
                "{} n'enseigne pas {when} ({})",
                teacher_name(i, *teacher),
                strength_fr(*strength)
            )
        }
        ConstraintSpec::SubjectInMorning { subject, strength } => format!(
            "{} le matin ({})",
            subject_name(i, *subject),
            strength_fr(*strength)
        ),
        ConstraintSpec::MaxDailyHours {
            class,
            subject,
            max,
            strength,
        } => format!(
            "{} : au plus {max} h de {} par jour ({})",
            class_code(i, *class),
            subject_name(i, *subject),
            strength_fr(*strength)
        ),
        ConstraintSpec::TeacherMaxGaps {
            teacher,
            max_per_week,
            strength,
        } => format!(
            "{} : au plus {max_per_week} trou(s) par semaine ({})",
            teacher_name(i, *teacher),
            strength_fr(*strength)
        ),
    }
}

fn describe_lesson(i: &Instance, id: LessonId) -> String {
    let Some(l) = i.lesson(id) else {
        return id.to_string();
    };
    let size = i.class(l.class).map_or(0, |c| c.size);
    let room = i
        .subject(l.subject)
        .map_or("salle", |s| room_kind_fr(s.room_kind));
    format!(
        "{} ({size} élèves) · {} · {} · séance de {} h · {room}",
        class_code(i, l.class),
        subject_name(i, l.subject),
        teacher_name(i, l.teacher),
        l.duration
    )
}

fn slot_label(i: &Instance, s: Slot) -> String {
    let time = i.grid().start_label(s).unwrap_or_default();
    format!("{} {time}", weekday_fr(s.day))
}

// --------------------------------------------------------- propose_constraint

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CatalogTeacher {
    pub id: TeacherId,
    pub name: String,
    pub subjects: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CatalogEntry {
    pub id: u32,
    pub name: String,
}

/// What the LLM may refer to, with the ids it must use.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Catalog {
    pub teachers: Vec<CatalogTeacher>,
    pub subjects: Vec<CatalogEntry>,
    pub classes: Vec<CatalogEntry>,
}

impl Catalog {
    pub fn of(i: &Instance) -> Self {
        Self {
            teachers: i
                .teachers
                .iter()
                .map(|t| CatalogTeacher {
                    id: t.id,
                    name: t.name.clone(),
                    subjects: t.subjects.iter().map(|s| subject_name(i, *s)).collect(),
                })
                .collect(),
            subjects: i
                .subjects
                .iter()
                .map(|s| CatalogEntry {
                    id: s.id.0,
                    name: s.name.clone(),
                })
                .collect(),
            classes: i
                .classes
                .iter()
                .map(|c| CatalogEntry {
                    id: c.id.0,
                    name: c.code.clone(),
                })
                .collect(),
        }
    }
}

/// Sent by the user: a constraint in plain French (or Arabic).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ProposeConstraintRequest {
    pub text: String,
    #[serde(default)]
    pub lang: Lang,
}

/// Payload of the `propose-constraint` tool.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ConstraintQuestion {
    pub text: String,
    pub lang: Lang,
    pub catalog: Catalog,
}

/// Answer of the `propose-constraint` tool.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ConstraintDraft {
    /// `None` when the sentence cannot be expressed with the DSL.
    pub constraint: Option<ConstraintSpec>,
    /// How the sentence was understood, or why it cannot be expressed.
    pub explanation: String,
}

/// Shown to the user, who confirms or rejects it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ConstraintProposal {
    pub constraint: Option<ConstraintSpec>,
    pub explanation: String,
    /// The constraint as the engine reads it (written by the engine, not
    /// the LLM).
    pub description: Option<String>,
    /// References that do not exist: the proposal cannot be recorded.
    pub problems: Vec<String>,
}

/// `propose_constraint`: plain sentence -> typed constraint, not recorded.
pub async fn propose_constraint<S: SchoolStore>(
    store: &S,
    ai: &dyn AssistantClient,
    request: &ProposeConstraintRequest,
) -> AppResult<ConstraintProposal> {
    let text = request.text.trim();
    if text.is_empty() {
        return Err(AppError::BadRequest("phrase vide".into()));
    }
    let instance = load_instance(store).await?;
    let question = ConstraintQuestion {
        text: text.to_owned(),
        lang: request.lang,
        catalog: Catalog::of(&instance),
    };
    let draft: ConstraintDraft = ask(ai, "propose-constraint", &question).await?;
    let (description, problems) = match &draft.constraint {
        Some(spec) => (
            Some(describe_constraint(&instance, spec)),
            constraint_problems(&instance, spec),
        ),
        None => (None, Vec::new()),
    };
    Ok(ConstraintProposal {
        constraint: draft.constraint,
        explanation: draft.explanation,
        description,
        problems,
    })
}

// ----------------------------------------------------------- explain_conflict

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ExplainConflictRequest {
    pub conflict: Conflict,
    /// The constraints the conflict's indexes refer to (a what-if
    /// scenario); the recorded constraints when absent.
    pub scenario: Option<Vec<ConstraintSpec>>,
    #[serde(default)]
    pub lang: Lang,
}

/// Payload of the `explain-conflict` tool: facts in French, names resolved.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ConflictFacts {
    pub lang: Lang,
    /// The solver's own summary.
    pub reason: String,
    /// Lessons that cannot all be placed (class, size, subject, teacher,
    /// length, room kind).
    pub lessons: Vec<String>,
    /// School constraints involved.
    pub constraints: Vec<String>,
    /// Resources those lessons compete for (rooms, teachers' hours).
    pub context: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Explanation {
    pub text: String,
    /// Changes that would make the week feasible, most promising first.
    pub suggestions: Vec<String>,
}

fn conflict_facts(i: &Instance, conflict: &Conflict, lang: Lang) -> ConflictFacts {
    let lessons: Vec<_> = conflict
        .lessons
        .iter()
        .filter_map(|id| i.lesson(*id))
        .collect();
    let mut context = Vec::new();
    let mut kinds: Vec<RoomKind> = lessons
        .iter()
        .filter_map(|l| i.subject(l.subject).map(|s| s.room_kind))
        .collect();
    kinds.sort_by_key(|k| k.code());
    kinds.dedup();
    for kind in kinds {
        let rooms: Vec<String> = i
            .rooms
            .iter()
            .filter(|r| r.kind == kind)
            .map(|r| format!("{} ({} places)", r.name, r.capacity))
            .collect();
        context.push(if rooms.is_empty() {
            format!("{} : aucune", room_kind_fr(kind))
        } else {
            format!("{} : {}", room_kind_fr(kind), rooms.join(", "))
        });
    }
    let mut teachers: Vec<TeacherId> = lessons.iter().map(|l| l.teacher).collect();
    teachers.sort();
    teachers.dedup();
    for t in teachers {
        if let Some(teacher) = i.teacher(t) {
            let hours: u32 = i
                .lessons
                .iter()
                .filter(|l| l.teacher == t)
                .map(|l| u32::from(l.duration))
                .sum();
            context.push(format!(
                "{} : {hours} h de cours par semaine, plafond {} h",
                teacher.name, teacher.max_weekly_hours
            ));
        }
    }
    let open = i.grid().open_slots().count();
    context.push(format!("{open} créneaux d'une heure ouverts par semaine"));
    ConflictFacts {
        lang,
        reason: conflict.reason.clone(),
        lessons: conflict
            .lessons
            .iter()
            .map(|l| describe_lesson(i, *l))
            .collect(),
        constraints: conflict
            .constraints
            .iter()
            .filter_map(|k| i.constraints.get(*k))
            .map(|c| describe_constraint(i, c))
            .collect(),
        context,
    }
}

/// `explain_conflict`: why there is no timetable, in plain words.
pub async fn explain_conflict<S: SchoolStore>(
    store: &S,
    ai: &dyn AssistantClient,
    request: &ExplainConflictRequest,
) -> AppResult<Explanation> {
    let mut instance = load_instance(store).await?;
    if let Some(scenario) = &request.scenario {
        instance.constraints = scenario.clone();
    }
    let facts = conflict_facts(&instance, &request.conflict, request.lang);
    ask(ai, "explain-conflict", &facts).await
}

// ------------------------------------------------------- suggest_substitutes

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CoverOptionFacts {
    /// Teacher to notify if this option is chosen (none for study).
    pub teacher: Option<TeacherId>,
    pub label: String,
    pub qualified: bool,
    pub week_hours: u32,
    pub max_weekly_hours: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CoverSessionFacts {
    pub date: NaiveDate,
    /// "lundi 08:00, 1 h"
    pub when: String,
    /// "1AC-A · Français"
    pub what: String,
    /// Cover already assigned.
    pub assigned: Option<String>,
    /// Ranked by the engine: the first one is its choice.
    pub options: Vec<CoverOptionFacts>,
}

/// Payload of the `suggest-substitutes` tool. There is deliberately no
/// field for the reason of the absence.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CoverFacts {
    pub lang: Lang,
    pub absent_teacher: String,
    pub first: NaiveDate,
    pub last: NaiveDate,
    pub sessions: Vec<CoverSessionFacts>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Notification {
    pub teacher: TeacherId,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SubstituteAdvice {
    /// Which options to pick and why.
    pub summary: String,
    /// Draft messages to the teachers who would cover (not sent).
    pub notifications: Vec<Notification>,
}

fn cover_label(i: &Instance, cover: &Cover) -> String {
    match cover {
        Cover::Teacher { teacher } => teacher_name(i, *teacher),
        Cover::Study {
            supervisor: Some(t),
        } => {
            format!("étude surveillée par {}", teacher_name(i, *t))
        }
        Cover::Study { supervisor: None } => "étude surveillée".into(),
    }
}

/// `suggest_substitutes`: presents the engine's ranked options for each
/// session of a short absence and drafts the notifications.
pub async fn suggest_substitutes<S: SchoolStore>(
    store: &S,
    ai: &dyn AssistantClient,
    absence: AbsenceId,
    lang: Lang,
) -> AppResult<SubstituteAdvice> {
    let detail = absence_detail(store, absence).await?;
    if detail.sessions.is_empty() {
        return Err(AppError::BadRequest(
            "aucune séance à couvrir pour cette absence".into(),
        ));
    }
    let instance = load_instance(store).await?;
    let grid = instance.grid();
    let facts = CoverFacts {
        lang,
        absent_teacher: detail.summary.teacher_name.clone(),
        first: detail.summary.absence.first,
        last: detail.summary.absence.last,
        sessions: detail
            .sessions
            .iter()
            .map(|s| CoverSessionFacts {
                date: s.session.date,
                when: format!(
                    "{} {}, {} h",
                    weekday_fr(s.session.start.day),
                    grid.start_label(s.session.start).unwrap_or_default(),
                    s.session.duration
                ),
                what: format!(
                    "{} · {}",
                    class_code(&instance, s.session.class),
                    subject_name(&instance, s.session.subject)
                ),
                assigned: s.cover.as_ref().map(|c| cover_label(&instance, c)),
                options: s
                    .options
                    .iter()
                    .map(|o| CoverOptionFacts {
                        teacher: o.cover.teacher(),
                        label: cover_label(&instance, &o.cover),
                        qualified: o.qualified,
                        week_hours: o.week_hours,
                        max_weekly_hours: o.max_weekly_hours,
                    })
                    .collect(),
            })
            .collect(),
    };
    let advice: SubstituteAdvice = ask(ai, "suggest-substitutes", &facts).await?;
    // Only teachers proposed by the engine may be notified.
    let allowed: Vec<TeacherId> = facts
        .sessions
        .iter()
        .flat_map(|s| s.options.iter().filter_map(|o| o.teacher))
        .collect();
    if let Some(n) = advice
        .notifications
        .iter()
        .find(|n| !allowed.contains(&n.teacher))
    {
        return Err(AppError::Upstream(format!(
            "l'assistant propose de notifier {}, qui n'est pas une option",
            n.teacher
        )));
    }
    Ok(advice)
}

// ---------------------------------------------------------------- run_what_if

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct WhatIfQuestion {
    #[serde(flatten)]
    pub scenario: WhatIfRequest,
    #[serde(default)]
    pub lang: Lang,
}

/// Payload of the `summarize-what-if` tool.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct WhatIfFacts {
    pub lang: Lang,
    /// "ajout : …", "retrait : …"
    pub scenario: Vec<String>,
    pub feasible: bool,
    pub moved: usize,
    pub teacher_changed: usize,
    pub unchanged: usize,
    /// Moved sessions, at most 30: "1AC-A · Maths · M. Alami : lundi 08:00 -> mardi 10:00".
    pub changes: Vec<String>,
    pub conflict: Option<ConflictFacts>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct WhatIfSummary {
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct WhatIfAdvice {
    pub summary: String,
    pub result: WhatIfResult,
}

const MAX_CHANGES: usize = 30;

fn change_lines(i: &Instance, diff: &TimetableDiff) -> Vec<String> {
    diff.changes
        .iter()
        .filter(|c| c.is_move())
        .take(MAX_CHANGES)
        .map(|c| {
            let at = |s: &Option<edt_domain::SessionAt>| {
                s.as_ref()
                    .map_or_else(|| "—".to_owned(), |s| slot_label(i, s.start))
            };
            let lesson = i
                .lesson(c.lesson)
                .map(|l| {
                    format!(
                        "{} · {} · {}",
                        class_code(i, l.class),
                        subject_name(i, l.subject),
                        teacher_name(i, l.teacher)
                    )
                })
                .unwrap_or_else(|| c.lesson.to_string());
            format!("{lesson} : {} -> {}", at(&c.before), at(&c.after))
        })
        .collect()
}

/// `run_what_if`: solves the scenario (nothing saved) and summarises the
/// differences with the timetable in use.
pub async fn run_what_if<S: SchoolStore>(
    store: &S,
    backend: Arc<dyn TimetableBackend>,
    ai: &dyn AssistantClient,
    question: &WhatIfQuestion,
) -> AppResult<WhatIfAdvice> {
    let result = what_if(store, backend, &question.scenario).await?;
    let instance = load_instance(store).await?;
    let stored = store.all_constraints().await?;
    let mut scenario: Vec<String> = question
        .scenario
        .add
        .iter()
        .map(|c| format!("ajout : {}", describe_constraint(&instance, c)))
        .collect();
    scenario.extend(
        stored
            .iter()
            .filter(|c| question.scenario.remove.contains(&c.id))
            .map(|c| {
                format!(
                    "retrait : {}",
                    describe_constraint(&instance, &c.constraint.spec)
                )
            }),
    );
    let mut scenario_instance = instance.clone();
    scenario_instance.constraints = result.constraints.clone();
    let facts = WhatIfFacts {
        lang: question.lang,
        scenario,
        feasible: result.feasible,
        moved: result.diff.as_ref().map_or(0, |d| d.moved),
        teacher_changed: result.diff.as_ref().map_or(0, |d| d.teacher_changed),
        unchanged: result.diff.as_ref().map_or(0, |d| d.unchanged),
        changes: result
            .diff
            .as_ref()
            .map(|d| change_lines(&instance, d))
            .unwrap_or_default(),
        conflict: result
            .conflict
            .as_ref()
            .map(|c| conflict_facts(&scenario_instance, c, question.lang)),
    };
    let summary: WhatIfSummary = ask(ai, "summarize-what-if", &facts).await?;
    Ok(WhatIfAdvice {
        summary: summary.text,
        result,
    })
}
