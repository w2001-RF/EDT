//! Domain model of the timetable engine.
//!
//! This crate knows nothing about SQL, HTTP or the UI. Persistence and
//! solver backends implement traits declared here (dependency inversion).

pub mod absence;
pub mod constraint;
pub mod diff;
pub mod entities;
pub mod ids;
pub mod repository;
pub mod time;
pub mod timetable;

pub use absence::{
    Absence, AbsenceStatus, Cover, CoverAssignment, CoverRefusal, CoverStatus, NewAbsence,
};
pub use constraint::{ConstraintSpec, HalfDay, RecordedConstraint, StoredConstraint, Strength};
pub use diff::{PlacementChange, SessionAt, TimetableDiff};
pub use entities::{Lesson, Room, RoomKind, SchoolClass, Subject, Teacher};
pub use ids::{
    AbsenceId, ClassId, ConstraintId, LessonId, RoomId, SubjectId, TeacherId, VersionId,
};
pub use time::{Slot, SlotGrid, Weekday};
pub use timetable::{
    Instance, NewVersion, Period, Placement, SchoolData, TeacherOverride, Timetable,
    TimetableVersion, VersionInfo, VersionStatus,
};
