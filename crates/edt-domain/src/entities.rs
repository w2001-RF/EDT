//! Human and material resources of the school.

use crate::ids::{ClassId, LessonId, RoomId, SubjectId, TeacherId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum RoomKind {
    Classroom,
    PhysicsLab,
    ScienceLab,
    ComputerRoom,
    SportsField,
    Gym,
}

impl RoomKind {
    pub const ALL: [RoomKind; 6] = [
        RoomKind::Classroom,
        RoomKind::PhysicsLab,
        RoomKind::ScienceLab,
        RoomKind::ComputerRoom,
        RoomKind::SportsField,
        RoomKind::Gym,
    ];

    /// Stable code used in storage and APIs.
    pub fn code(self) -> &'static str {
        match self {
            RoomKind::Classroom => "classroom",
            RoomKind::PhysicsLab => "physics_lab",
            RoomKind::ScienceLab => "science_lab",
            RoomKind::ComputerRoom => "computer_room",
            RoomKind::SportsField => "sports_field",
            RoomKind::Gym => "gym",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.code() == code)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Teacher {
    pub id: TeacherId,
    pub name: String,
    /// Subjects this teacher is qualified to teach.
    pub subjects: Vec<SubjectId>,
    /// Weekly teaching ceiling in hours (contract or legal limit).
    pub max_weekly_hours: u16,
}

impl Teacher {
    pub fn is_qualified(&self, subject: SubjectId) -> bool {
        self.subjects.contains(&subject)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Room {
    pub id: RoomId,
    pub name: String,
    pub kind: RoomKind,
    pub capacity: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SchoolClass {
    pub id: ClassId,
    /// Short code shown in the UI, e.g. `"1AC-A"`.
    pub code: String,
    pub size: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Subject {
    pub id: SubjectId,
    pub name: String,
    /// Room type required by the subject.
    pub room_kind: RoomKind,
}

/// A weekly teaching requirement: one session of `duration` consecutive
/// hours of `subject` for `class`, taught by `teacher`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Lesson {
    pub id: LessonId,
    pub class: ClassId,
    pub subject: SubjectId,
    pub teacher: TeacherId,
    /// Length in slots (e.g. 2 for a two-hour PE block).
    pub duration: u8,
}
