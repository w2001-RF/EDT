//! Stage 2 of the engine: `expand_calendar`.
//!
//! No optimisation here. Each school day gets the sessions of its weekday in
//! the weekly timetable, except holidays and exceptional days. The result
//! gives the volume really taught per class and subject.

pub mod presets;

use chrono::{Datelike, Days, NaiveDate};
use edt_domain::repository::RepoResult;
use edt_domain::{ClassId, Instance, LessonId, RoomId, Slot, SubjectId, Timetable, Weekday};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::future::Future;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    /// Staggered start days (staff, primary, middle school) before classes.
    StaggeredStart,
    /// School break (vacances).
    Break,
    /// Confirmed public holiday.
    PublicHoliday,
    /// Lunar holiday whose date is not confirmed yet (±1 day).
    ProvisionalHoliday,
    /// Teaching days that use the shortened Ramadan grid.
    Ramadan,
    /// Exceptional day off decided by the school.
    Exceptional,
}

impl EntryKind {
    pub const ALL: [EntryKind; 6] = [
        EntryKind::StaggeredStart,
        EntryKind::Break,
        EntryKind::PublicHoliday,
        EntryKind::ProvisionalHoliday,
        EntryKind::Ramadan,
        EntryKind::Exceptional,
    ];

    /// Stable code used in storage.
    pub fn code(self) -> &'static str {
        match self {
            Self::StaggeredStart => "staggered_start",
            Self::Break => "break",
            Self::PublicHoliday => "public_holiday",
            Self::ProvisionalHoliday => "provisional_holiday",
            Self::Ramadan => "ramadan",
            Self::Exceptional => "exceptional",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.code() == code)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CalendarEntry {
    pub label: String,
    pub kind: EntryKind,
    pub first: NaiveDate,
    /// Inclusive.
    pub last: NaiveDate,
}

impl CalendarEntry {
    pub fn new(label: &str, kind: EntryKind, first: NaiveDate, last: NaiveDate) -> Self {
        Self {
            label: label.to_owned(),
            kind,
            first,
            last,
        }
    }
    pub fn contains(&self, date: NaiveDate) -> bool {
        self.first <= date && date <= self.last
    }
}

/// Classification of a single date, as drawn in the annual timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum DayKind {
    OutsideYear,
    Sunday,
    StaggeredStart,
    Break,
    PublicHoliday,
    ProvisionalHoliday,
    Exceptional,
    Teaching,
    RamadanTeaching,
}

impl DayKind {
    pub fn is_teaching(self) -> bool {
        matches!(self, Self::Teaching | Self::RamadanTeaching)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SchoolCalendar {
    pub name: String,
    /// First day of classes.
    pub first_day: NaiveDate,
    /// Last day of classes (inclusive).
    pub last_day: NaiveDate,
    pub entries: Vec<CalendarEntry>,
    /// Slot length used during Ramadan, in minutes.
    pub ramadan_slot_minutes: u16,
}

impl SchoolCalendar {
    pub fn classify(&self, date: NaiveDate) -> DayKind {
        if date.weekday() == chrono::Weekday::Sun {
            return DayKind::Sunday;
        }
        // Days off win over Ramadan; a confirmed holiday wins over a break.
        let priority = [
            (EntryKind::PublicHoliday, DayKind::PublicHoliday),
            (EntryKind::ProvisionalHoliday, DayKind::ProvisionalHoliday),
            (EntryKind::Exceptional, DayKind::Exceptional),
            (EntryKind::Break, DayKind::Break),
            (EntryKind::StaggeredStart, DayKind::StaggeredStart),
        ];
        for (entry_kind, day_kind) in priority {
            if self
                .entries
                .iter()
                .any(|e| e.kind == entry_kind && e.contains(date))
            {
                return day_kind;
            }
        }
        if date < self.first_day || date > self.last_day {
            return DayKind::OutsideYear;
        }
        if self
            .entries
            .iter()
            .any(|e| e.kind == EntryKind::Ramadan && e.contains(date))
        {
            DayKind::RamadanTeaching
        } else {
            DayKind::Teaching
        }
    }

    /// Every date of the year with its classification.
    pub fn days(&self) -> impl Iterator<Item = (NaiveDate, DayKind)> + '_ {
        self.first_day
            .iter_days()
            .take_while(|d| *d <= self.last_day)
            .map(|d| (d, self.classify(d)))
    }

    /// Confirms a provisional holiday at its official date, shifting it by
    /// the announced offset in days (typically -1, 0 or +1).
    pub fn confirm_holiday(&mut self, label: &str, shift_days: i64) -> bool {
        let Some(entry) = self
            .entries
            .iter_mut()
            .find(|e| e.kind == EntryKind::ProvisionalHoliday && e.label == label)
        else {
            return false;
        };
        let shift = |d: NaiveDate| {
            if shift_days >= 0 {
                d.checked_add_days(Days::new(shift_days.unsigned_abs()))
            } else {
                d.checked_sub_days(Days::new(shift_days.unsigned_abs()))
            }
        };
        if let (Some(f), Some(l)) = (shift(entry.first), shift(entry.last)) {
            entry.first = f;
            entry.last = l;
        }
        entry.kind = EntryKind::PublicHoliday;
        true
    }

    /// Adds a day off decided by the school (e.g. a local event).
    pub fn add_exceptional_day(&mut self, label: &str, date: NaiveDate) {
        self.entries.push(CalendarEntry::new(
            label,
            EntryKind::Exceptional,
            date,
            date,
        ));
    }
}

/// Storage of the school calendar. Declared here, next to the type it
/// stores; implemented by `edt-persistence`.
pub trait CalendarRepository: Send + Sync {
    /// The stored calendar, or `None` before the first save.
    fn calendar(&self) -> impl Future<Output = RepoResult<Option<SchoolCalendar>>> + Send;
    /// Replaces the stored calendar.
    fn save_calendar(
        &self,
        calendar: &SchoolCalendar,
    ) -> impl Future<Output = RepoResult<()>> + Send;
}

/// One dated session of the year.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DatedSession {
    pub date: NaiveDate,
    pub lesson: LessonId,
    pub start: Slot,
    pub room: RoomId,
    pub minutes: u32,
    pub ramadan: bool,
}

/// The week in effect on a date: the base week, or a period version
/// (long absence) with its own instance (teacher overrides).
pub type Week<'a> = (&'a Instance, &'a Timetable);

/// Sessions of `week` on `day`, with their lesson.
fn sessions_on<'a>(
    week: Week<'a>,
    day: Weekday,
) -> impl Iterator<Item = (&'a edt_domain::Placement, &'a edt_domain::Lesson)> + 'a {
    let (instance, timetable) = week;
    timetable
        .placements
        .iter()
        .filter(move |p| p.start.day == day)
        .filter_map(move |p| Some((p, instance.lesson(p.lesson)?)))
}

/// Expands the weekly timetable over every teaching day of the year.
pub fn expand(
    calendar: &SchoolCalendar,
    instance: &Instance,
    weekly: &Timetable,
) -> Vec<DatedSession> {
    expand_with(calendar, |_| (instance, weekly))
}

/// Same as [`expand`], with the week in effect chosen per date.
pub fn expand_with<'a>(
    calendar: &SchoolCalendar,
    week_on: impl Fn(NaiveDate) -> Week<'a>,
) -> Vec<DatedSession> {
    let mut out = Vec::new();
    for (date, kind) in calendar.days() {
        if !kind.is_teaching() {
            continue;
        }
        let Some(day) = Weekday::from_chrono(date.weekday()) else {
            continue;
        };
        let week = week_on(date);
        let ramadan = kind == DayKind::RamadanTeaching;
        let slot_minutes = if ramadan {
            calendar.ramadan_slot_minutes
        } else {
            week.0.grid().slot_minutes
        };
        for (p, lesson) in sessions_on(week, day) {
            out.push(DatedSession {
                date,
                lesson: p.lesson,
                start: p.start,
                room: p.room,
                minutes: u32::from(lesson.duration) * u32::from(slot_minutes),
                ramadan,
            });
        }
    }
    out
}

/// Annual volume of one class and subject, with what was lost and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VolumeLine {
    pub class: ClassId,
    pub subject: SubjectId,
    /// Official target if known, else the nominal volume.
    pub target_minutes: u32,
    /// Weekly volume times every school week (holidays included).
    pub nominal_minutes: u32,
    /// Really taught.
    pub planned_minutes: u32,
    /// Lost to confirmed public holidays.
    pub lost_holidays: u32,
    /// Lost to lunar holidays not confirmed yet.
    pub lost_provisional: u32,
    /// Lost to days off decided by the school.
    pub lost_exceptional: u32,
    /// Lost to the shortened Ramadan slots.
    pub lost_ramadan: u32,
    /// Lost to absences without a qualified substitute.
    pub lost_absences: u32,
}

impl VolumeLine {
    fn new(class: ClassId, subject: SubjectId) -> Self {
        Self {
            class,
            subject,
            target_minutes: 0,
            nominal_minutes: 0,
            planned_minutes: 0,
            lost_holidays: 0,
            lost_provisional: 0,
            lost_exceptional: 0,
            lost_ramadan: 0,
            lost_absences: 0,
        }
    }

    /// Positive when the class gets less than the target.
    pub fn gap_minutes(&self) -> i64 {
        i64::from(self.target_minutes) - i64::from(self.planned_minutes)
    }
}

/// Volume counters for the "Volume annuel" panel. Every school day (not
/// Sunday, not a break) of the year counts in the nominal volume; each day
/// off or shortened day is charged to its cause. `lost(date, lesson)` tells
/// whether an absence makes that session lost.
pub fn volume_breakdown<'a>(
    calendar: &SchoolCalendar,
    week_on: impl Fn(NaiveDate) -> Week<'a>,
    targets: &BTreeMap<(ClassId, SubjectId), u32>,
    lost: impl Fn(NaiveDate, LessonId) -> bool,
) -> Vec<VolumeLine> {
    let mut lines: BTreeMap<(ClassId, SubjectId), VolumeLine> = BTreeMap::new();
    for (date, kind) in calendar.days() {
        let charged = matches!(
            kind,
            DayKind::Teaching
                | DayKind::RamadanTeaching
                | DayKind::PublicHoliday
                | DayKind::ProvisionalHoliday
                | DayKind::Exceptional
        );
        let Some(day) = Weekday::from_chrono(date.weekday()).filter(|_| charged) else {
            continue;
        };
        let week = week_on(date);
        let normal = u32::from(week.0.grid().slot_minutes);
        let short = u32::from(calendar.ramadan_slot_minutes).min(normal);
        for (p, lesson) in sessions_on(week, day) {
            let hours = u32::from(lesson.duration);
            let line = lines
                .entry((lesson.class, lesson.subject))
                .or_insert_with(|| VolumeLine::new(lesson.class, lesson.subject));
            line.nominal_minutes += hours * normal;
            let taught = match kind {
                DayKind::PublicHoliday => {
                    line.lost_holidays += hours * normal;
                    0
                }
                DayKind::ProvisionalHoliday => {
                    line.lost_provisional += hours * normal;
                    0
                }
                DayKind::Exceptional => {
                    line.lost_exceptional += hours * normal;
                    0
                }
                DayKind::RamadanTeaching => {
                    line.lost_ramadan += hours * (normal - short);
                    hours * short
                }
                _ => hours * normal,
            };
            if lost(date, p.lesson) {
                line.lost_absences += taught;
            } else {
                line.planned_minutes += taught;
            }
        }
    }
    lines
        .into_values()
        .map(|mut l| {
            l.target_minutes = targets
                .get(&(l.class, l.subject))
                .copied()
                .unwrap_or(l.nominal_minutes);
            l
        })
        .collect()
}

/// Minutes really taught per class and subject over the year.
pub fn annual_volume(
    instance: &Instance,
    sessions: &[DatedSession],
) -> BTreeMap<(ClassId, SubjectId), u32> {
    let mut volume = BTreeMap::new();
    for s in sessions {
        if let Some(lesson) = instance.lesson(s.lesson) {
            *volume.entry((lesson.class, lesson.subject)).or_default() += s.minutes;
        }
    }
    volume
}

/// Gap between the target and the planned volume, for the "Volume annuel" panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VolumeGap {
    pub class: ClassId,
    pub subject: SubjectId,
    pub target_minutes: u32,
    pub planned_minutes: u32,
}

impl VolumeGap {
    pub fn deficit_minutes(&self) -> i64 {
        i64::from(self.target_minutes) - i64::from(self.planned_minutes)
    }
}

/// Compares planned volumes with annual targets and returns the deficits.
pub fn deficits(
    targets: &BTreeMap<(ClassId, SubjectId), u32>,
    planned: &BTreeMap<(ClassId, SubjectId), u32>,
) -> Vec<VolumeGap> {
    targets
        .iter()
        .map(|(&(class, subject), &target)| VolumeGap {
            class,
            subject,
            target_minutes: target,
            planned_minutes: planned.get(&(class, subject)).copied().unwrap_or(0),
        })
        .filter(|g| g.deficit_minutes() > 0)
        .collect()
}
