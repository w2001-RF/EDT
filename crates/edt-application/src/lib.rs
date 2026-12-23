//! Application layer: use cases orchestrating repositories, solver and
//! calendar. Knows the domain traits only, never a concrete database.

pub mod annual;
pub mod assistant;
pub mod demo;
pub mod fet;
pub mod school;
pub mod teacher;
pub mod use_cases;

use edt_calendar::CalendarRepository;
use edt_domain::repository::*;

/// Everything the use cases need from storage.
pub trait SchoolStore:
    TeacherRepository
    + SubjectRepository
    + RoomRepository
    + ClassRepository
    + LessonRepository
    + ConstraintRepository
    + TimetableRepository
    + AbsenceRepository
    + CalendarRepository
    + SchoolDataRepository
{
}

impl<T> SchoolStore for T where
    T: TeacherRepository
        + SubjectRepository
        + RoomRepository
        + ClassRepository
        + LessonRepository
        + ConstraintRepository
        + TimetableRepository
        + AbsenceRepository
        + CalendarRepository
        + SchoolDataRepository
{
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Repository(#[from] RepositoryError),
    #[error(transparent)]
    Solve(#[from] edt_solver::SolveError),
    #[error("no timetable version yet")]
    NoVersion,
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("bad request: {0}")]
    BadRequest(String),
    /// A dependency (the AI service) is not configured or not reachable.
    #[error("unavailable: {0}")]
    Unavailable(String),
    /// A dependency answered something unusable.
    #[error("upstream error: {0}")]
    Upstream(String),
    #[error("internal error: {0}")]
    Internal(String),
}

pub type AppResult<T> = Result<T, AppError>;
