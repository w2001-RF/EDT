//! Problem instance and weekly solution.

use crate::constraint::ConstraintSpec;
use crate::entities::{Lesson, Room, SchoolClass, Subject, Teacher};
use crate::ids::{ClassId, LessonId, RoomId, SubjectId, TeacherId, VersionId};
use crate::time::{Slot, SlotGrid};
use serde::{Deserialize, Serialize};

/// Everything a backend needs to build a weekly timetable.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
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
pub struct Placement {
    pub lesson: LessonId,
    pub start: Slot,
    pub room: RoomId,
    /// Pinned placements are kept as-is by re-solves.
    pub pinned: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timetable {
    pub placements: Vec<Placement>,
}

/// A saved, dated solution. Every solve produces a new version; a human
/// validates it before it is published.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimetableVersion {
    pub id: VersionId,
    pub label: String,
    pub backend: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub timetable: Timetable,
}
