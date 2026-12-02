//! Stage 2 of the engine: `expand_calendar`.
//!
//! No optimisation here. Each school day gets the sessions of its weekday in
//! the weekly timetable, except holidays and exceptional days. The result
//! gives the volume really taught per class and subject.

pub mod presets;

use chrono::{Datelike, Days, NaiveDate};
use edt_domain::{ClassId, Instance, LessonId, RoomId, Slot, SubjectId, Timetable, Weekday};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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

/// Expands the weekly timetable over every teaching day of the year.
pub fn expand(
    calendar: &SchoolCalendar,
    instance: &Instance,
    weekly: &Timetable,
) -> Vec<DatedSession> {
    let grid = instance.grid();
    let mut by_day: BTreeMap<Weekday, Vec<_>> = BTreeMap::new();
    for p in &weekly.placements {
        if let Some(lesson) = instance.lesson(p.lesson) {
            by_day
                .entry(p.start.day)
                .or_default()
                .push((p, lesson.duration));
        }
    }

    let mut out = Vec::new();
    for (date, kind) in calendar.days() {
        if !kind.is_teaching() {
            continue;
        }
        let Some(day) = Weekday::from_chrono(date.weekday()) else {
            continue;
        };
        let ramadan = kind == DayKind::RamadanTeaching;
        let slot_minutes = if ramadan {
            calendar.ramadan_slot_minutes
        } else {
            grid.slot_minutes
        };
        for (p, duration) in by_day.get(&day).into_iter().flatten() {
            out.push(DatedSession {
                date,
                lesson: p.lesson,
                start: p.start,
                room: p.room,
                minutes: u32::from(*duration) * u32::from(slot_minutes),
                ramadan,
            });
        }
    }
    out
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
