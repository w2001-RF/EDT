//! Short absences: who can take each session?
//!
//! A teacher can cover a session if they are not absent that day, free
//! during the session (own lessons, other covers, hard unavailability), and
//! stay under their weekly ceiling. Qualified teachers come first, least
//! loaded first; supervised study is the fallback. A teacher who refused a
//! session is not proposed for it again.

use chrono::{Datelike, NaiveDate};
use edt_calendar::SchoolCalendar;
use edt_domain::{
    Absence, AbsenceId, ClassId, Cover, CoverAssignment, CoverRefusal, Instance, LessonId, Slot,
    SubjectId, TeacherId, Timetable, Weekday,
};
use edt_validator::is_teacher_blocked;
use serde::Serialize;

/// One dated session of the absent teacher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SessionToCover {
    pub date: NaiveDate,
    pub lesson: LessonId,
    pub start: Slot,
    pub duration: u8,
    pub class: ClassId,
    pub subject: SubjectId,
}

/// Sessions of the absent teacher on the teaching days of the absence, in
/// chronological order.
pub fn sessions_to_cover(
    calendar: &SchoolCalendar,
    instance: &Instance,
    timetable: &Timetable,
    absence: &Absence,
) -> Vec<SessionToCover> {
    let mut out = Vec::new();
    for date in absence.first.iter_days().take_while(|d| *d <= absence.last) {
        if !calendar.classify(date).is_teaching() {
            continue;
        }
        let Some(day) = Weekday::from_chrono(date.weekday()) else {
            continue;
        };
        let mut today: Vec<_> = timetable
            .placements
            .iter()
            .filter(|p| p.start.day == day)
            .filter_map(|p| Some((p, instance.lesson(p.lesson)?)))
            .filter(|(_, l)| l.teacher == absence.teacher)
            .map(|(p, l)| SessionToCover {
                date,
                lesson: l.id,
                start: p.start,
                duration: l.duration,
                class: l.class,
                subject: l.subject,
            })
            .collect();
        today.sort_by_key(|s| s.start);
        out.extend(today);
    }
    out
}

/// A ranked way to cover a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CoverOption {
    pub cover: Cover,
    /// The teacher may teach the subject (the hours count for the class).
    pub qualified: bool,
    /// Hours of the teacher that week (own lessons and covers), before this one.
    pub week_hours: u32,
    pub max_weekly_hours: u16,
}

/// What is known when choosing covers. `instance` and `timetable` are the
/// week in effect; `absences`, `covers` and `refusals` are every recorded one.
#[derive(Debug, Clone, Copy)]
pub struct CoverContext<'a> {
    pub instance: &'a Instance,
    pub timetable: &'a Timetable,
    pub absences: &'a [Absence],
    pub covers: &'a [CoverAssignment],
    pub refusals: &'a [CoverRefusal],
}

fn same_week(a: NaiveDate, b: NaiveDate) -> bool {
    a.iso_week() == b.iso_week()
}

impl CoverContext<'_> {
    /// Start and slots of a lesson in the week.
    fn block(&self, lesson: LessonId) -> Option<(Vec<Slot>, u8)> {
        let p = self
            .timetable
            .placements
            .iter()
            .find(|p| p.lesson == lesson)?;
        let duration = self.instance.lesson(lesson)?.duration;
        Some((self.instance.grid().block(p.start, duration)?, duration))
    }

    fn is_other(
        c: &CoverAssignment,
        absence: AbsenceId,
        date: NaiveDate,
        lesson: LessonId,
    ) -> bool {
        !c.is_session(absence, date, lesson)
    }

    /// `teacher` declined this session of `absence`.
    pub fn refused(&self, teacher: TeacherId, s: &SessionToCover, absence: AbsenceId) -> bool {
        self.refusals.iter().any(|r| {
            r.teacher == teacher && r.absence == absence && r.date == s.date && r.lesson == s.lesson
        })
    }

    /// Hours of `teacher` in the week of `date`, without the given session.
    pub fn week_hours(&self, teacher: TeacherId, s: &SessionToCover, absence: AbsenceId) -> u32 {
        let own: u32 = self
            .timetable
            .placements
            .iter()
            .filter_map(|p| self.instance.lesson(p.lesson))
            .filter(|l| l.teacher == teacher)
            .map(|l| u32::from(l.duration))
            .sum();
        let covers: u32 = self
            .covers
            .iter()
            .filter(|c| c.cover.teacher() == Some(teacher) && same_week(c.date, s.date))
            .filter(|c| Self::is_other(c, absence, s.date, s.lesson))
            .filter_map(|c| self.block(c.lesson))
            .map(|(_, d)| u32::from(d))
            .sum();
        own + covers
    }

    fn is_free(&self, teacher: TeacherId, s: &SessionToCover, absence: AbsenceId) -> bool {
        let grid = self.instance.grid();
        let Some(slots) = grid.block(s.start, s.duration) else {
            return false;
        };
        let overlaps = |other: &[Slot]| other.iter().any(|o| slots.contains(o));
        let absent = self
            .absences
            .iter()
            .any(|a| a.teacher == teacher && a.contains(s.date));
        let blocked = slots
            .iter()
            .any(|sl| is_teacher_blocked(self.instance, teacher, *sl, grid.half_day(*sl)));
        let teaching = self.timetable.placements.iter().any(|p| {
            self.instance
                .lesson(p.lesson)
                .filter(|l| l.teacher == teacher)
                .and_then(|l| grid.block(p.start, l.duration))
                .is_some_and(|b| overlaps(&b))
        });
        let covering = self
            .covers
            .iter()
            .filter(|c| c.date == s.date && c.cover.teacher() == Some(teacher))
            .filter(|c| Self::is_other(c, absence, s.date, s.lesson))
            .filter_map(|c| self.block(c.lesson))
            .any(|(b, _)| overlaps(&b));
        !(absent || blocked || teaching || covering || self.refused(teacher, s, absence))
    }

    /// Whether `teacher` may take the session: free and under their ceiling.
    pub fn can_take(&self, teacher: TeacherId, s: &SessionToCover, absence: AbsenceId) -> bool {
        self.instance.teacher(teacher).is_some_and(|t| {
            Some(teacher) != self.instance.lesson(s.lesson).map(|l| l.teacher)
                && self.is_free(teacher, s, absence)
                && self.week_hours(teacher, s, absence) + u32::from(s.duration)
                    <= u32::from(t.max_weekly_hours)
        })
    }

    /// The `k` best covers for a session of `absence`: free qualified
    /// teachers, least loaded first, then supervised study when fewer than
    /// `k` teachers qualify.
    pub fn options(&self, s: &SessionToCover, absence: AbsenceId, k: usize) -> Vec<CoverOption> {
        let absent_teacher = self.instance.lesson(s.lesson).map(|l| l.teacher);
        let mut free: Vec<CoverOption> = self
            .instance
            .teachers
            .iter()
            .filter(|t| Some(t.id) != absent_teacher)
            .filter(|t| self.is_free(t.id, s, absence))
            .filter_map(|t| {
                let week_hours = self.week_hours(t.id, s, absence);
                (week_hours + u32::from(s.duration) <= u32::from(t.max_weekly_hours)).then(|| {
                    CoverOption {
                        cover: Cover::Teacher { teacher: t.id },
                        qualified: t.is_qualified(s.subject),
                        week_hours,
                        max_weekly_hours: t.max_weekly_hours,
                    }
                })
            })
            .collect();
        free.sort_by_key(|o| (!o.qualified, o.week_hours, o.cover.teacher()));

        let mut out: Vec<CoverOption> = free
            .iter()
            .filter(|o| o.qualified)
            .take(k)
            .cloned()
            .collect();
        if out.len() < k {
            // The least loaded free teacher, qualified or not, supervises.
            let supervisor = free
                .iter()
                .min_by_key(|o| (o.week_hours, o.cover.teacher()));
            out.push(CoverOption {
                cover: Cover::Study {
                    supervisor: supervisor.and_then(|o| o.cover.teacher()),
                },
                qualified: false,
                week_hours: supervisor.map_or(0, |o| o.week_hours),
                max_weekly_hours: supervisor.map_or(0, |o| o.max_weekly_hours),
            });
        }
        out
    }
}

/// Picks the best option for each of `sessions` (typically those still
/// without a cover), in chronological order. Covers already recorded, and
/// each new choice, count in the loads seen by the next sessions.
pub fn auto_assign(
    ctx: &CoverContext<'_>,
    absence: AbsenceId,
    sessions: &[SessionToCover],
) -> Vec<CoverAssignment> {
    let mut covers: Vec<CoverAssignment> = ctx.covers.to_vec();
    let mut out = Vec::new();
    for s in sessions {
        let now = CoverContext {
            covers: &covers,
            ..*ctx
        };
        let Some(best) = now.options(s, absence, 1).into_iter().next() else {
            continue;
        };
        let assignment = CoverAssignment::proposed(absence, s.date, s.lesson, best.cover);
        covers.push(assignment.clone());
        out.push(assignment);
    }
    out
}
