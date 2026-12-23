//! Phase 2 use cases: stored calendar, annual volumes, absences and their
//! covers (`DeclareAbsence`, `ProposeSubstitutes`), long absences re-solved
//! as period versions, and version diffs.

use crate::use_cases::{latest_timetable, load_instance};
use crate::{AppError, AppResult, SchoolStore};
use chrono::{Days, NaiveDate};
use edt_calendar::{SchoolCalendar, VolumeLine, presets};
use edt_domain::diff::diff;
use edt_domain::*;
use edt_repair::{CoverContext, CoverOption, ReplanStrategy, SessionToCover};
use edt_solver::{SolveStats, TimetableBackend};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

/// Absences longer than this many calendar days are suggested as long
/// (a period version with a temporary teacher) rather than covered session
/// by session.
pub const LONG_ABSENCE_DAYS: i64 = 14;

/// Options shown per session.
const OPTIONS_PER_SESSION: usize = 3;

// ---------------------------------------------------------------- calendar

/// The stored calendar; the 2026-2027 preset is stored on first use.
pub async fn load_calendar<S: SchoolStore>(store: &S) -> AppResult<SchoolCalendar> {
    if let Some(c) = store.calendar().await? {
        return Ok(c);
    }
    let c = presets::ecole_plus_2026_2027();
    store.save_calendar(&c).await?;
    Ok(c)
}

#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ExceptionalDay {
    pub date: NaiveDate,
    pub label: String,
}

/// "Ajouter un jour exceptionnel": a day off decided by the school.
pub async fn add_exceptional_day<S: SchoolStore>(
    store: &S,
    day: &ExceptionalDay,
) -> AppResult<SchoolCalendar> {
    let mut cal = load_calendar(store).await?;
    if day.date < cal.first_day || day.date > cal.last_day {
        return Err(AppError::BadRequest(format!(
            "{} is outside the school year",
            day.date
        )));
    }
    let label = day.label.trim();
    if label.is_empty() {
        return Err(AppError::BadRequest("the label is empty".into()));
    }
    cal.add_exceptional_day(label, day.date);
    store.save_calendar(&cal).await?;
    Ok(cal)
}

#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct HolidayConfirmation {
    /// Label of the provisional holiday, e.g. "Aïd Al-Fitr".
    pub label: String,
    /// Days between the provisional and the official date (-3 to 3).
    pub shift_days: i64,
}

/// Confirms a lunar holiday at its official date. Volumes are recomputed
/// from the calendar on the next annual report.
pub async fn confirm_holiday<S: SchoolStore>(
    store: &S,
    c: &HolidayConfirmation,
) -> AppResult<SchoolCalendar> {
    if !(-3..=3).contains(&c.shift_days) {
        return Err(AppError::BadRequest(
            "a lunar date moves by 3 days at most".into(),
        ));
    }
    let mut cal = load_calendar(store).await?;
    if !cal.confirm_holiday(&c.label, c.shift_days) {
        return Err(AppError::BadRequest(format!(
            "no provisional holiday named {:?}",
            c.label
        )));
    }
    store.save_calendar(&cal).await?;
    Ok(cal)
}

// ------------------------------------------------------- weeks in effect

/// The base week and the validated period versions, each with its instance.
pub(crate) struct Weeks {
    instance: Instance,
    base: TimetableVersion,
    /// Newest first: the first period containing a date wins.
    periods: Vec<(Period, Instance, TimetableVersion)>,
}

impl Weeks {
    pub(crate) async fn load<S: SchoolStore>(store: &S) -> AppResult<Self> {
        let instance = load_instance(store).await?;
        let base = latest_timetable(store).await?;
        let mut periods = Vec::new();
        for info in store.list_versions().await? {
            if let (Some(period), VersionStatus::Validated) = (info.period, info.status) {
                let v = store.version(info.id).await?;
                periods.push((period, instance.with_overrides(&v.overrides), v));
            }
        }
        Ok(Self {
            instance,
            base,
            periods,
        })
    }

    pub(crate) fn on(&self, date: NaiveDate) -> (&Instance, &Timetable) {
        self.periods
            .iter()
            .find(|(p, _, _)| p.contains(date))
            .map_or((&self.instance, &self.base.timetable), |(_, i, v)| {
                (i, &v.timetable)
            })
    }
}

// ----------------------------------------------------------- annual report

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AnnualReport {
    /// Base week unfolded over the year.
    pub version: VersionId,
    /// Validated period versions used for their dates.
    pub period_versions: Vec<VersionId>,
    pub teaching_days: usize,
    pub sessions: usize,
    /// Per class and subject: target, planned, and lost hours by cause.
    pub lines: Vec<VolumeLine>,
}

/// `ExpandCalendar`: unfolds the base week (and validated period versions)
/// over the stored calendar and counts the volumes. A session of an absent
/// teacher without a qualified substitute is counted as lost.
pub async fn expand_calendar<S: SchoolStore>(
    store: &S,
    targets: &BTreeMap<(ClassId, SubjectId), u32>,
) -> AppResult<AnnualReport> {
    let cal = load_calendar(store).await?;
    let weeks = Weeks::load(store).await?;
    let absences = store.all_absences().await?;
    let taught: HashSet<(NaiveDate, LessonId)> = store
        .covers_between(cal.first_day, cal.last_day)
        .await?
        .into_iter()
        .filter(|c| matches!(c.cover, Cover::Teacher { .. }))
        .map(|c| (c.date, c.lesson))
        .collect();
    let lost = |date: NaiveDate, lesson: LessonId| {
        let Some(teacher) = weeks.on(date).0.lesson(lesson).map(|l| l.teacher) else {
            return false;
        };
        absences
            .iter()
            .any(|a| a.teacher == teacher && a.contains(date))
            && !taught.contains(&(date, lesson))
    };
    let sessions = edt_calendar::expand_with(&cal, |d| weeks.on(d));
    Ok(AnnualReport {
        version: weeks.base.info.id,
        period_versions: weeks.periods.iter().map(|(_, _, v)| v.info.id).collect(),
        teaching_days: cal.days().filter(|(_, k)| k.is_teaching()).count(),
        sessions: sessions.len(),
        lines: edt_calendar::volume_breakdown(&cal, |d| weeks.on(d), targets, lost),
    })
}

// ---------------------------------------------------------------- absences

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AbsenceSummary {
    #[serde(flatten)]
    pub absence: Absence,
    pub teacher_name: String,
    /// Sessions of the teacher on the teaching days of the absence.
    pub sessions: usize,
    pub covered: usize,
    /// Long enough to suggest a period version rather than session covers.
    pub suggest_period: bool,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SessionCover {
    #[serde(flatten)]
    pub session: SessionToCover,
    pub cover: Option<Cover>,
    /// Whether the teacher of `cover` has accepted it yet.
    pub cover_status: Option<CoverStatus>,
    /// Best options, qualified teachers first, then supervised study.
    pub options: Vec<CoverOption>,
}

/// The period version created for a long absence, with its diff.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PeriodPlan {
    pub version: VersionInfo,
    pub substitute: Option<TeacherId>,
    pub diff: TimetableDiff,
    /// How it was obtained (known right after creation only).
    pub strategy: Option<ReplanStrategy>,
    pub stats: Option<SolveStats>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AbsenceDetail {
    pub summary: AbsenceSummary,
    /// Empty once a period version covers the absence.
    pub sessions: Vec<SessionCover>,
    pub period: Option<PeriodPlan>,
}

/// What is needed to compute the sessions and options of an absence.
pub(crate) struct CoverState {
    pub(crate) instance: Instance,
    pub(crate) timetable: Timetable,
    absences: Vec<Absence>,
    covers: Vec<CoverAssignment>,
    refusals: Vec<CoverRefusal>,
    pub(crate) sessions: Vec<SessionToCover>,
}

impl CoverState {
    pub(crate) async fn load<S: SchoolStore>(store: &S, absence: &Absence) -> AppResult<Self> {
        let cal = load_calendar(store).await?;
        let weeks = Weeks::load(store).await?;
        let (instance, timetable) = weeks.on(absence.first);
        let (instance, timetable) = (instance.clone(), timetable.clone());
        let sessions = edt_repair::sessions_to_cover(&cal, &instance, &timetable, absence);
        // Covers of the surrounding weeks count in the weekly loads.
        let week = Days::new(6);
        let from = absence
            .first
            .checked_sub_days(week)
            .unwrap_or(absence.first);
        let to = absence.last.checked_add_days(week).unwrap_or(absence.last);
        Ok(Self {
            instance,
            timetable,
            absences: store.all_absences().await?,
            covers: store.covers_between(from, to).await?,
            refusals: store.refusals_between(absence.first, absence.last).await?,
            sessions,
        })
    }

    pub(crate) fn ctx(&self) -> CoverContext<'_> {
        CoverContext {
            instance: &self.instance,
            timetable: &self.timetable,
            absences: &self.absences,
            covers: &self.covers,
            refusals: &self.refusals,
        }
    }

    pub(crate) fn assignment(
        &self,
        absence: AbsenceId,
        s: &SessionToCover,
    ) -> Option<&CoverAssignment> {
        self.covers
            .iter()
            .find(|c| c.is_session(absence, s.date, s.lesson))
    }

    fn cover_of(&self, absence: AbsenceId, s: &SessionToCover) -> Option<Cover> {
        self.assignment(absence, s).map(|c| c.cover)
    }

    fn covered(&self, absence: AbsenceId) -> usize {
        self.sessions
            .iter()
            .filter(|s| self.cover_of(absence, s).is_some())
            .count()
    }
}

pub(crate) fn teacher_name(instance: &Instance, id: TeacherId) -> String {
    instance
        .teacher(id)
        .map_or_else(|| id.to_string(), |t| t.name.clone())
}

fn summary(mut a: Absence, state: &CoverState) -> AbsenceSummary {
    let sessions = state.sessions.len();
    let covered = if a.status == AbsenceStatus::PeriodCreated {
        sessions
    } else {
        // Sessions depend on the current week, which may have been
        // re-generated since the last cover: the status is derived here.
        let covered = state.covered(a.id);
        a.status = if covered == sessions {
            AbsenceStatus::Covered
        } else {
            AbsenceStatus::ToCover
        };
        covered
    };
    AbsenceSummary {
        teacher_name: teacher_name(&state.instance, a.teacher),
        sessions,
        covered,
        suggest_period: a.days() > LONG_ABSENCE_DAYS,
        absence: a,
    }
}

/// All absences, most recent first.
pub async fn list_absences<S: SchoolStore>(store: &S) -> AppResult<Vec<AbsenceSummary>> {
    let mut out = Vec::new();
    for a in store.all_absences().await? {
        let state = CoverState::load(store, &a).await?;
        out.push(summary(a, &state));
    }
    Ok(out)
}

/// `DeclareAbsence`. The absence starts *to cover*.
pub async fn declare_absence<S: SchoolStore>(
    store: &S,
    new: &NewAbsence,
) -> AppResult<AbsenceDetail> {
    if new.last < new.first {
        return Err(AppError::BadRequest(
            "the absence ends before it starts".into(),
        ));
    }
    store.teacher(new.teacher).await?;
    let id = store.add_absence(new).await?;
    absence_detail(store, id).await
}

/// `ProposeSubstitutes`: every session with its cover and best options, or
/// the period version of a long absence.
pub async fn absence_detail<S: SchoolStore>(store: &S, id: AbsenceId) -> AppResult<AbsenceDetail> {
    let a = store.absence(id).await?;
    let state = CoverState::load(store, &a).await?;
    let period = match a.version {
        Some(v) if a.status == AbsenceStatus::PeriodCreated => Some(period_plan(store, v).await?),
        _ => None,
    };
    let sessions = if period.is_some() {
        Vec::new()
    } else {
        let ctx = state.ctx();
        state
            .sessions
            .iter()
            .map(|s| SessionCover {
                cover: state.cover_of(id, s),
                cover_status: state.assignment(id, s).map(|c| c.status),
                options: ctx.options(s, id, OPTIONS_PER_SESSION),
                session: s.clone(),
            })
            .collect()
    };
    Ok(AbsenceDetail {
        summary: summary(a, &state),
        sessions,
        period,
    })
}

#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CoverChoice {
    pub date: NaiveDate,
    pub lesson: LessonId,
    pub cover: Cover,
}

pub(crate) async fn refresh_status<S: SchoolStore>(store: &S, id: AbsenceId) -> AppResult<()> {
    let a = store.absence(id).await?;
    let state = CoverState::load(store, &a).await?;
    let status = if state.covered(id) == state.sessions.len() {
        AbsenceStatus::Covered
    } else {
        AbsenceStatus::ToCover
    };
    store.set_absence_status(id, status, None).await?;
    Ok(())
}

pub(crate) async fn open_absence<S: SchoolStore>(store: &S, id: AbsenceId) -> AppResult<Absence> {
    let a = store.absence(id).await?;
    if a.status == AbsenceStatus::PeriodCreated {
        return Err(AppError::Conflict(format!(
            "{id} is covered by a period version"
        )));
    }
    Ok(a)
}

/// "Affecter": records the cover of one session. A teacher must be free
/// and under their ceiling, and must not have refused it; a substitute
/// teacher must be qualified. The cover is proposed to its teacher, who
/// accepts or refuses it on mobile (unchanged if the same cover was
/// already accepted).
pub async fn assign_cover<S: SchoolStore>(
    store: &S,
    id: AbsenceId,
    choice: &CoverChoice,
) -> AppResult<AbsenceDetail> {
    let a = open_absence(store, id).await?;
    let state = CoverState::load(store, &a).await?;
    let session = state
        .sessions
        .iter()
        .find(|s| s.date == choice.date && s.lesson == choice.lesson)
        .ok_or_else(|| {
            AppError::BadRequest(format!(
                "{} on {} is not a session of {id}",
                choice.lesson, choice.date
            ))
        })?;
    let ctx = state.ctx();
    if let Some(t) = choice.cover.teacher()
        && ctx.refused(t, session, id)
    {
        return Err(AppError::Conflict(format!(
            "{} declined this session",
            teacher_name(&state.instance, t)
        )));
    }
    if let Some(t) = choice.cover.teacher()
        && !ctx.can_take(t, session, id)
    {
        return Err(AppError::Conflict(format!(
            "{} is not free for this session",
            teacher_name(&state.instance, t)
        )));
    }
    if let Cover::Teacher { teacher } = choice.cover
        && !state
            .instance
            .teacher(teacher)
            .is_some_and(|t| t.is_qualified(session.subject))
    {
        return Err(AppError::BadRequest(format!(
            "{} cannot teach this subject: choose a supervised study",
            teacher_name(&state.instance, teacher)
        )));
    }
    let mut assignment = CoverAssignment::proposed(id, choice.date, choice.lesson, choice.cover);
    if let Some(previous) = state.assignment(id, session)
        && previous.cover == choice.cover
    {
        assignment.status = previous.status;
    }
    store.save_cover(&assignment).await?;
    refresh_status(store, id).await?;
    absence_detail(store, id).await
}

/// Gives every session still without a cover its best option.
pub async fn auto_cover<S: SchoolStore>(store: &S, id: AbsenceId) -> AppResult<AbsenceDetail> {
    let a = open_absence(store, id).await?;
    let state = CoverState::load(store, &a).await?;
    let todo: Vec<SessionToCover> = state
        .sessions
        .iter()
        .filter(|s| state.cover_of(id, s).is_none())
        .cloned()
        .collect();
    for c in edt_repair::auto_assign(&state.ctx(), id, &todo) {
        store.save_cover(&c).await?;
    }
    refresh_status(store, id).await?;
    absence_detail(store, id).await
}

#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SubstituteChoice {
    /// A teacher of the school.
    Existing { teacher: TeacherId },
    /// A temporary teacher (vacataire) with the absent teacher's subjects
    /// and weekly ceiling.
    New { name: String },
}

#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PeriodRequest {
    pub substitute: SubstituteChoice,
    /// Solver time limit in seconds (default 60).
    pub time_limit_s: Option<u64>,
}

/// "Gérer un congé long": creates a draft period version in which the
/// substitute takes the absent teacher's lessons, re-solved with as few
/// changes as possible. The school reviews the diff, then validates it.
pub async fn plan_long_absence<S: SchoolStore>(
    store: &S,
    backend: Arc<dyn TimetableBackend>,
    id: AbsenceId,
    req: &PeriodRequest,
) -> AppResult<AbsenceDetail> {
    let a = open_absence(store, id).await?;
    let base = latest_timetable(store).await?;
    let absent = store.teacher(a.teacher).await?;
    let substitute = match &req.substitute {
        SubstituteChoice::Existing { teacher } => {
            if *teacher == a.teacher {
                return Err(AppError::BadRequest(
                    "the absent teacher cannot replace themselves".into(),
                ));
            }
            store.teacher(*teacher).await?.id
        }
        SubstituteChoice::New { name } => {
            let name = name.trim();
            if name.is_empty() {
                return Err(AppError::BadRequest("the substitute has no name".into()));
            }
            let next = store
                .all_teachers()
                .await?
                .iter()
                .map(|t| t.id.0)
                .max()
                .unwrap_or(0)
                + 1;
            let t = Teacher {
                id: TeacherId(next),
                name: name.to_owned(),
                subjects: absent.subjects.clone(),
                max_weekly_hours: absent.max_weekly_hours,
            };
            store.save_teacher(&t).await?;
            t.id
        }
    };
    let instance = load_instance(store).await?.with_overrides(&base.overrides);
    let timetable = base.timetable.clone();
    let limit = Duration::from_secs(req.time_limit_s.unwrap_or(60).clamp(1, 3600));
    let replan = tokio::task::spawn_blocking(move || {
        edt_repair::replan_for_substitute(
            backend.as_ref(),
            &instance,
            &timetable,
            absent.id,
            substitute,
            limit,
        )
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;

    let label = format!("v{}", store.list_versions().await?.len() + 1);
    let version = store
        .save_version(
            &NewVersion {
                label,
                backend: replan
                    .stats
                    .as_ref()
                    .map_or("repair", |s| s.backend)
                    .to_owned(),
                solve_ms: replan.stats.as_ref().map(|s| s.elapsed_ms),
                soft_penalty: replan.stats.as_ref().map(|s| s.soft_penalty),
                parent: Some(base.info.id),
                period: Some(Period {
                    first: a.first,
                    last: a.last,
                }),
                overrides: replan.overrides.clone(),
            },
            &replan.timetable,
        )
        .await?;
    store
        .set_absence_status(id, AbsenceStatus::PeriodCreated, Some(version))
        .await?;
    let mut detail = absence_detail(store, id).await?;
    if let Some(p) = detail.period.as_mut() {
        p.strategy = Some(replan.strategy);
        p.stats = replan.stats;
    }
    Ok(detail)
}

async fn period_plan<S: SchoolStore>(store: &S, version: VersionId) -> AppResult<PeriodPlan> {
    let d = version_diff(store, version, None).await?;
    let v = store.version(version).await?;
    Ok(PeriodPlan {
        version: d.to,
        substitute: v.overrides.first().map(|o| o.teacher),
        diff: d.diff,
        strategy: None,
        stats: None,
    })
}

// -------------------------------------------------------------------- diff

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VersionDiff {
    pub from: VersionInfo,
    pub to: VersionInfo,
    pub diff: TimetableDiff,
}

/// Differences between version `id` and `against` (default: its parent,
/// else the version just before it).
pub async fn version_diff<S: SchoolStore>(
    store: &S,
    id: VersionId,
    against: Option<VersionId>,
) -> AppResult<VersionDiff> {
    let to = store.version(id).await?;
    let from_id = match against.or(to.info.parent) {
        Some(v) => v,
        None => store
            .list_versions()
            .await?
            .into_iter()
            .map(|v| v.id)
            .filter(|v| v.0 < id.0)
            .max()
            .ok_or_else(|| {
                AppError::BadRequest(format!("{} has no earlier version", to.info.label))
            })?,
    };
    let from = store.version(from_id).await?;
    let instance = load_instance(store).await?;
    let before = instance.with_overrides(&from.overrides);
    let after = instance.with_overrides(&to.overrides);
    Ok(VersionDiff {
        diff: diff((&before, &from.timetable), (&after, &to.timetable)),
        from: from.info,
        to: to.info,
    })
}
