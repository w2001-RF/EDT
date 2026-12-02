//! Domain model of the timetable engine.
//!
//! This crate knows nothing about SQL, HTTP or the UI. Persistence and
//! solver backends implement traits declared here (dependency inversion).

pub mod constraint;
pub mod entities;
pub mod ids;
pub mod repository;
pub mod time;
pub mod timetable;

pub use constraint::{ConstraintSpec, HalfDay, RecordedConstraint, Strength};
pub use entities::{Lesson, Room, RoomKind, SchoolClass, Subject, Teacher};
pub use ids::{ClassId, LessonId, RoomId, SubjectId, TeacherId, VersionId};
pub use time::{Slot, SlotGrid, Weekday};
pub use timetable::{
    Instance, NewVersion, Placement, Timetable, TimetableVersion, VersionInfo, VersionStatus,
};
