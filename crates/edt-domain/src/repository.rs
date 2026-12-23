//! Repository traits, one per aggregate. Implemented by `edt-persistence`;
//! the application layer only sees these interfaces.

use crate::absence::{Absence, AbsenceStatus, CoverAssignment, CoverRefusal, NewAbsence};
use crate::constraint::{RecordedConstraint, StoredConstraint};
use crate::entities::{Lesson, Room, SchoolClass, Subject, Teacher};
use crate::ids::{AbsenceId, ClassId, ConstraintId, TeacherId, VersionId};
use crate::timetable::{
    NewVersion, Placement, SchoolData, Timetable, TimetableVersion, VersionInfo, VersionStatus,
};
use std::future::Future;

#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    #[error("entity not found: {0}")]
    NotFound(String),
    #[error("corrupt data: {0}")]
    Corrupt(String),
    #[error("storage error: {0}")]
    Storage(String),
}

pub type RepoResult<T> = Result<T, RepositoryError>;

pub trait TeacherRepository: Send + Sync {
    fn all_teachers(&self) -> impl Future<Output = RepoResult<Vec<Teacher>>> + Send;
    fn teacher(&self, id: TeacherId) -> impl Future<Output = RepoResult<Teacher>> + Send;
    fn save_teacher(&self, teacher: &Teacher) -> impl Future<Output = RepoResult<()>> + Send;
}

pub trait SubjectRepository: Send + Sync {
    fn all_subjects(&self) -> impl Future<Output = RepoResult<Vec<Subject>>> + Send;
    fn save_subject(&self, subject: &Subject) -> impl Future<Output = RepoResult<()>> + Send;
}

pub trait RoomRepository: Send + Sync {
    fn all_rooms(&self) -> impl Future<Output = RepoResult<Vec<Room>>> + Send;
    fn save_room(&self, room: &Room) -> impl Future<Output = RepoResult<()>> + Send;
}

pub trait ClassRepository: Send + Sync {
    fn all_classes(&self) -> impl Future<Output = RepoResult<Vec<SchoolClass>>> + Send;
    fn save_class(&self, class: &SchoolClass) -> impl Future<Output = RepoResult<()>> + Send;
}

pub trait LessonRepository: Send + Sync {
    fn all_lessons(&self) -> impl Future<Output = RepoResult<Vec<Lesson>>> + Send;
    fn lessons_by_class(
        &self,
        class: ClassId,
    ) -> impl Future<Output = RepoResult<Vec<Lesson>>> + Send;
    fn save_lessons(&self, lessons: &[Lesson]) -> impl Future<Output = RepoResult<()>> + Send;
}

pub trait ConstraintRepository: Send + Sync {
    /// In insertion order: an index in this list is an index in
    /// `Instance::constraints` (used by infeasibility cores).
    fn all_constraints(&self) -> impl Future<Output = RepoResult<Vec<StoredConstraint>>> + Send;
    fn add_constraint(
        &self,
        constraint: &RecordedConstraint,
    ) -> impl Future<Output = RepoResult<ConstraintId>> + Send;
    fn delete_constraint(&self, id: ConstraintId) -> impl Future<Output = RepoResult<()>> + Send;
}

/// Replacing the whole school at once (spreadsheet import).
pub trait SchoolDataRepository: Send + Sync {
    /// In one transaction: removes timetable versions, absences, covers and refusals,
    /// lessons, constraints, teachers, rooms, classes and subjects, then
    /// writes `data`. The calendar is kept.
    fn replace_school_data(&self, data: &SchoolData)
    -> impl Future<Output = RepoResult<()>> + Send;
}

pub trait TimetableRepository: Send + Sync {
    fn save_version(
        &self,
        version: &NewVersion,
        timetable: &Timetable,
    ) -> impl Future<Output = RepoResult<VersionId>> + Send;
    fn version(&self, id: VersionId) -> impl Future<Output = RepoResult<TimetableVersion>> + Send;
    /// Latest base version: the whole-year week, not a period version.
    fn latest_version(&self) -> impl Future<Output = RepoResult<Option<TimetableVersion>>> + Send;
    /// All versions, newest first, without placements.
    fn list_versions(&self) -> impl Future<Output = RepoResult<Vec<VersionInfo>>> + Send;
    /// Replaces the placement of `placement.lesson` in a version.
    fn update_placement(
        &self,
        id: VersionId,
        placement: &Placement,
    ) -> impl Future<Output = RepoResult<()>> + Send;
    fn set_status(
        &self,
        id: VersionId,
        status: VersionStatus,
    ) -> impl Future<Output = RepoResult<()>> + Send;
}

pub trait AbsenceRepository: Send + Sync {
    fn add_absence(
        &self,
        absence: &NewAbsence,
    ) -> impl Future<Output = RepoResult<AbsenceId>> + Send;
    fn absence(&self, id: AbsenceId) -> impl Future<Output = RepoResult<Absence>> + Send;
    /// All absences, most recent first date first.
    fn all_absences(&self) -> impl Future<Output = RepoResult<Vec<Absence>>> + Send;
    fn set_absence_status(
        &self,
        id: AbsenceId,
        status: AbsenceStatus,
        version: Option<VersionId>,
    ) -> impl Future<Output = RepoResult<()>> + Send;
    /// Covers of one absence, by date then lesson.
    fn covers(
        &self,
        id: AbsenceId,
    ) -> impl Future<Output = RepoResult<Vec<CoverAssignment>>> + Send;
    /// Covers of every absence overlapping the dates (inclusive).
    fn covers_between(
        &self,
        first: chrono::NaiveDate,
        last: chrono::NaiveDate,
    ) -> impl Future<Output = RepoResult<Vec<CoverAssignment>>> + Send;
    /// Inserts or replaces the cover of (absence, date, lesson).
    fn save_cover(&self, cover: &CoverAssignment) -> impl Future<Output = RepoResult<()>> + Send;
    /// Refusals of every absence overlapping the dates (inclusive).
    fn refusals_between(
        &self,
        first: chrono::NaiveDate,
        last: chrono::NaiveDate,
    ) -> impl Future<Output = RepoResult<Vec<CoverRefusal>>> + Send;
    /// Records a refusal (once per teacher and session).
    fn add_refusal(&self, refusal: &CoverRefusal) -> impl Future<Output = RepoResult<()>> + Send;
}
