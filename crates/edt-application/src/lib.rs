//! Application layer: use cases orchestrating repositories, solver and
//! calendar. Knows the domain traits only, never a concrete database.

pub mod demo;
pub mod use_cases;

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
    #[error("internal error: {0}")]
    Internal(String),
}

pub type AppResult<T> = Result<T, AppError>;
