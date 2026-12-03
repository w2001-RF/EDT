//! Problem instance and weekly solution.

use crate::constraint::ConstraintSpec;
use crate::entities::{Lesson, Room, SchoolClass, Subject, Teacher};
use crate::ids::{ClassId, LessonId, RoomId, SubjectId, TeacherId, VersionId};
use crate::time::{Slot, SlotGrid};
use serde::{Deserialize, Serialize};

/// Everything a backend needs to build a weekly timetable.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Instance {
    pub grid: Option<SlotGrid>,
    pub teachers: Vec<Teacher>,
    pub rooms: Vec<Room>,
    pub classes: Vec<SchoolClass>,
    pub subjects: Vec<Subject>,
    pub lessons: Vec<Lesson>,
    pub constraints: Vec<ConstraintSpec>,
}

impl Instance {
    pub fn grid(&self) -> SlotGrid {
        self.grid.clone().unwrap_or_else(SlotGrid::ecole_plus)
    }
    pub fn teacher(&self, id: TeacherId) -> Option<&Teacher> {
        self.teachers.iter().find(|t| t.id == id)
    }
    pub fn room(&self, id: RoomId) -> Option<&Room> {
        self.rooms.iter().find(|r| r.id == id)
    }
    pub fn class(&self, id: ClassId) -> Option<&SchoolClass> {
        self.classes.iter().find(|c| c.id == id)
    }
    pub fn subject(&self, id: SubjectId) -> Option<&Subject> {
        self.subjects.iter().find(|s| s.id == id)
    }
    pub fn lesson(&self, id: LessonId) -> Option<&Lesson> {
        self.lessons.iter().find(|l| l.id == id)
    }

    /// The same school with some lessons taught by another teacher (a
    /// period version covering a long absence).
    pub fn with_overrides(&self, overrides: &[TeacherOverride]) -> Instance {
        let mut out = self.clone();
        for o in overrides {
            if let Some(l) = out.lessons.iter_mut().find(|l| l.id == o.lesson) {
                l.teacher = o.teacher;
            }
        }
        out
    }

    /// Rooms that fit the lesson: right kind and enough seats.
    pub fn compatible_rooms(&self, lesson: &Lesson) -> Vec<&Room> {
        let (Some(subject), Some(class)) = (self.subject(lesson.subject), self.class(lesson.class))
        else {
            return Vec::new();
        };
        self.rooms
            .iter()
            .filter(|r| r.kind == subject.room_kind && r.capacity >= class.size)
            .collect()
    }
}

/// Where and when a lesson takes place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Placement {
    pub lesson: LessonId,
    pub start: Slot,
    pub room: RoomId,
    /// Pinned placements are kept as-is by re-solves.
    pub pinned: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Timetable {
    pub placements: Vec<Placement>,
}

/// A draft can still be edited (moves, pins); a validated version is frozen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VersionStatus {
    Draft,
    Validated,
}

impl VersionStatus {
    pub fn code(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Validated => "validated",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "draft" => Some(Self::Draft),
            "validated" => Some(Self::Validated),
            _ => None,
        }
    }
}

/// Dates, inclusive, during which a period version replaces the base week
/// (e.g. a maternity leave covered by a temporary teacher).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Period {
    pub first: chrono::NaiveDate,
    pub last: chrono::NaiveDate,
}

impl Period {
    pub fn contains(&self, date: chrono::NaiveDate) -> bool {
        self.first <= date && date <= self.last
    }
}

/// In a period version, `lesson` is taught by `teacher` instead of the
/// lesson's usual teacher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TeacherOverride {
    pub lesson: LessonId,
    pub teacher: TeacherId,
}

/// What is recorded when a version is created.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NewVersion {
    pub label: String,
    pub backend: String,
    pub solve_ms: Option<u64>,
    pub soft_penalty: Option<u64>,
    /// Version this one was derived from (re-solve, long absence).
    pub parent: Option<VersionId>,
    /// Set for a period version; `None` for a base (whole-year) week.
    pub period: Option<Period>,
    pub overrides: Vec<TeacherOverride>,
}

/// Version metadata, without the placements.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VersionInfo {
    pub id: VersionId,
    pub label: String,
    pub backend: String,
    pub status: VersionStatus,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub solve_ms: Option<u64>,
    pub soft_penalty: Option<u64>,
    pub parent: Option<VersionId>,
    pub period: Option<Period>,
}

/// A saved, dated solution. Every solve produces a new draft version; a
/// human validates it before it is published.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TimetableVersion {
    #[serde(flatten)]
    pub info: VersionInfo,
    pub timetable: Timetable,
    /// Lessons taught by another teacher in this version (period versions).
    pub overrides: Vec<TeacherOverride>,
}
