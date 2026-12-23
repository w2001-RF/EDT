//! Phase 5: what one teacher sees on mobile ("Ma journée", "Semaine") and
//! their answer to a cover proposed to them ("Remplacement proposé").
//!
//! A cover chosen by the school (by hand or automatically) is *proposed* to
//! its teacher. They accept it, or decline it: the session then goes to the
//! next option, which is proposed to another teacher, and the one who
//! declined is not proposed for that session again.

use crate::annual::{CoverState, Weeks, load_calendar, open_absence, refresh_status, teacher_name};
use crate::{AppError, AppResult, SchoolStore};
use chrono::{Datelike, Days, NaiveDate};
use edt_calendar::{DayKind, SchoolCalendar};
use edt_domain::*;
use edt_repair::SessionToCover;
use serde::{Deserialize, Serialize};

/// One session in a teacher's day: their own lesson, or a cover.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TeacherSession {
    pub lesson: LessonId,
    pub start: Slot,
    pub duration: u8,
    pub class: ClassId,
    pub subject: SubjectId,
    pub room: RoomId,
    /// Own lesson on a day the teacher is absent (someone else covers it).
    pub absent: bool,
    /// Set when the teacher covers this session for an absent colleague.
    pub covering: Option<CoverRef>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CoverRef {
    pub absence: AbsenceId,
    pub absent_teacher: String,
    /// Supervised study rather than the lesson itself.
    pub study: bool,
    pub status: CoverStatus,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TeacherDay {
    pub date: NaiveDate,
    pub kind: DayKind,
    /// Name of the break, holiday or exceptional day, if any.
    pub label: Option<String>,
    /// In chronological order; empty on a day without classes.
    pub sessions: Vec<TeacherSession>,
}

/// The week (Monday to Saturday) containing a date, for one teacher.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TeacherWeek {
    pub teacher: TeacherId,
    pub name: String,
    pub max_weekly_hours: u16,
    /// Hours actually taught that week: own lessons on teaching days when
    /// present, plus accepted covers.
    pub week_hours: u32,
    pub days: Vec<TeacherDay>,
}

fn day_label(cal: &SchoolCalendar, date: NaiveDate, kind: DayKind) -> Option<String> {
    if kind.is_teaching() || kind == DayKind::Sunday {
        return None;
    }
    cal.entries
        .iter()
        .rfind(|e| e.contains(date))
        .map(|e| e.label.clone())
}

/// "Ma journée" and "Semaine": the teacher's sessions of the week of `date`.
pub async fn teacher_week<S: SchoolStore>(
    store: &S,
    teacher: TeacherId,
    date: NaiveDate,
) -> AppResult<TeacherWeek> {
    let me = store.teacher(teacher).await?;
    let cal = load_calendar(store).await?;
    let weeks = Weeks::load(store).await?;
    let monday = date
        .checked_sub_days(Days::new(u64::from(date.weekday().num_days_from_monday())))
        .unwrap_or(date);
    let saturday = monday.checked_add_days(Days::new(5)).unwrap_or(monday);
    let absences = store.all_absences().await?;
    let covers = store.covers_between(monday, saturday).await?;
    let mut days = Vec::new();
    let mut week_hours = 0;
    for (offset, weekday) in (0u64..).zip(Weekday::ALL) {
        let Some(date) = monday.checked_add_days(Days::new(offset)) else {
            continue;
        };
        let kind = cal.classify(date);
        let mut sessions = Vec::new();
        if kind.is_teaching() {
            let (instance, timetable) = weeks.on(date);
            let absent = absences
                .iter()
                .any(|a| a.teacher == teacher && a.contains(date));
            let session = |p: &Placement, l: &Lesson, absent, covering| TeacherSession {
                lesson: l.id,
                start: p.start,
                duration: l.duration,
                class: l.class,
                subject: l.subject,
                room: p.room,
                absent,
                covering,
            };
            for p in timetable
                .placements
                .iter()
                .filter(|p| p.start.day == weekday)
            {
                if let Some(l) = instance.lesson(p.lesson).filter(|l| l.teacher == teacher) {
                    sessions.push(session(p, l, absent, None));
                    if !absent {
                        week_hours += u32::from(l.duration);
                    }
                }
            }
            for c in covers
                .iter()
                .filter(|c| c.date == date && c.cover.teacher() == Some(teacher))
            {
                let Some(p) = timetable.placements.iter().find(|p| p.lesson == c.lesson) else {
                    continue;
                };
                let Some(l) = instance.lesson(c.lesson) else {
                    continue;
                };
                if c.status == CoverStatus::Accepted {
                    week_hours += u32::from(l.duration);
                }
                let covering = CoverRef {
                    absence: c.absence,
                    absent_teacher: teacher_name(instance, l.teacher),
                    study: matches!(c.cover, Cover::Study { .. }),
                    status: c.status,
                };
                sessions.push(session(p, l, false, Some(covering)));
            }
            sessions.sort_by_key(|s| s.start);
        }
        days.push(TeacherDay {
            date,
            kind,
            label: day_label(&cal, date, kind),
            sessions,
        });
    }
    Ok(TeacherWeek {
        teacher,
        name: me.name,
        max_weekly_hours: me.max_weekly_hours,
        week_hours,
        days,
    })
}

/// A cover waiting for the teacher's answer, with why they were chosen.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Proposal {
    pub absence: AbsenceId,
    #[serde(flatten)]
    pub session: SessionToCover,
    pub room: RoomId,
    pub absent_teacher: String,
    pub cover: Cover,
    /// The teacher may teach the subject (the hours count for the class).
    pub qualified: bool,
    /// Hours of the teacher that week before this cover: own lessons and
    /// accepted covers (other proposals not answered yet are left out).
    pub week_hours: u32,
    pub max_weekly_hours: u16,
    /// No other free qualified teacher has fewer hours that week.
    pub least_loaded: bool,
    /// Left by the absent teacher for the substitute.
    pub instructions: Option<String>,
}

/// Covers proposed to `teacher` and not answered yet, from `from` (all
/// dates when `None`), in chronological order.
pub async fn proposals<S: SchoolStore>(
    store: &S,
    teacher: TeacherId,
    from: Option<NaiveDate>,
) -> AppResult<Vec<Proposal>> {
    store.teacher(teacher).await?;
    let mut out = Vec::new();
    for a in store.all_absences().await? {
        if a.status == AbsenceStatus::PeriodCreated || from.is_some_and(|f| a.last < f) {
            continue;
        }
        let state = CoverState::load(store, &a).await?;
        let ctx = state.ctx();
        for s in &state.sessions {
            if from.is_some_and(|f| s.date < f) {
                continue;
            }
            let Some(c) = state.assignment(a.id, s) else {
                continue;
            };
            if c.status != CoverStatus::Proposed || c.cover.teacher() != Some(teacher) {
                continue;
            }
            let Some(me) = state.instance.teacher(teacher) else {
                continue;
            };
            // The engine counts every cover of the week, answered or not.
            let load = ctx.week_hours(teacher, s, a.id);
            let qualified = me.is_qualified(s.subject);
            let least_loaded = ctx
                .options(s, a.id, usize::MAX)
                .iter()
                .filter(|o| o.qualified && o.cover.teacher() != Some(teacher))
                .all(|o| o.week_hours >= load);
            // The teacher sees the hours of their week (own lessons and
            // accepted covers), as on "Semaine": not the other proposals.
            let unanswered: u32 = ctx
                .covers
                .iter()
                .filter(|c| c.status == CoverStatus::Proposed && c.cover.teacher() == Some(teacher))
                .filter(|c| c.date.iso_week() == s.date.iso_week())
                .filter(|c| !c.is_session(a.id, s.date, s.lesson))
                .filter_map(|c| state.instance.lesson(c.lesson))
                .map(|l| u32::from(l.duration))
                .sum();
            let week_hours = load.saturating_sub(unanswered);
            let room = state
                .timetable
                .placements
                .iter()
                .find(|p| p.lesson == s.lesson)
                .map(|p| p.room);
            let Some(room) = room else { continue };
            out.push(Proposal {
                absence: a.id,
                session: s.clone(),
                room,
                absent_teacher: teacher_name(&state.instance, a.teacher),
                cover: c.cover,
                qualified,
                week_hours,
                max_weekly_hours: me.max_weekly_hours,
                least_loaded,
                instructions: a.instructions.clone(),
            });
        }
    }
    out.sort_by_key(|p| (p.session.date, p.session.start));
    Ok(out)
}

/// "Accepter le remplacement" or "Je ne peux pas".
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ProposalAnswer {
    pub absence: AbsenceId,
    pub date: NaiveDate,
    pub lesson: LessonId,
    pub accept: bool,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ProposalOutcome {
    pub accepted: bool,
    /// After a refusal: the next option, now proposed to another teacher
    /// (or a study without supervisor when nobody else is free).
    pub next: Option<Cover>,
}

/// Records the teacher's answer. Declining sends the session to the next
/// option; an accepted cover can no longer be declined here (the school
/// changes it).
pub async fn answer_proposal<S: SchoolStore>(
    store: &S,
    teacher: TeacherId,
    answer: &ProposalAnswer,
) -> AppResult<ProposalOutcome> {
    let a = open_absence(store, answer.absence).await?;
    let state = CoverState::load(store, &a).await?;
    let session = state
        .sessions
        .iter()
        .find(|s| s.date == answer.date && s.lesson == answer.lesson)
        .ok_or_else(|| {
            AppError::BadRequest(format!(
                "{} on {} is not a session of {}",
                answer.lesson, answer.date, a.id
            ))
        })?;
    let current = state
        .assignment(a.id, session)
        .filter(|c| c.cover.teacher() == Some(teacher))
        .ok_or_else(|| AppError::Conflict("this session is no longer proposed to you".into()))?;

    if answer.accept {
        if current.status != CoverStatus::Accepted {
            store
                .save_cover(&CoverAssignment {
                    status: CoverStatus::Accepted,
                    ..current.clone()
                })
                .await?;
        }
        return Ok(ProposalOutcome {
            accepted: true,
            next: None,
        });
    }
    if current.status == CoverStatus::Accepted {
        return Err(AppError::Conflict(
            "already accepted: ask the school to change it".into(),
        ));
    }
    store
        .add_refusal(&CoverRefusal {
            absence: a.id,
            date: session.date,
            lesson: session.lesson,
            teacher,
        })
        .await?;
    // Options are computed again with the refusal recorded.
    let state = CoverState::load(store, &a).await?;
    let next = state
        .ctx()
        .options(session, a.id, 1)
        .into_iter()
        .next()
        .map_or(Cover::Study { supervisor: None }, |o| o.cover);
    store
        .save_cover(&CoverAssignment::proposed(
            a.id,
            session.date,
            session.lesson,
            next,
        ))
        .await?;
    refresh_status(store, a.id).await?;
    Ok(ProposalOutcome {
        accepted: false,
        next: Some(next),
    })
}
