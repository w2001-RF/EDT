//! Repository traits. Implemented by `edt-persistence`; the application layer
//! only sees these interfaces.

use crate::entities::{Lesson, Room, SchoolClass, Teacher};
use crate::ids::{ClassId, TeacherId};
use std::future::Future;

#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    #[error("entity not found: {0}")]
    NotFound(String),
    #[error("storage error: {0}")]
    Storage(String),
}

pub type RepoResult<T> = Result<T, RepositoryError>;

pub trait TeacherRepository: Send + Sync {
    fn all(&self) -> impl Future<Output = RepoResult<Vec<Teacher>>> + Send;
    fn by_id(&self, id: TeacherId) -> impl Future<Output = RepoResult<Teacher>> + Send;
    fn save(&self, teacher: &Teacher) -> impl Future<Output = RepoResult<()>> + Send;
}

pub trait LessonRepository: Send + Sync {
    fn by_class(&self, class: ClassId) -> impl Future<Output = RepoResult<Vec<Lesson>>> + Send;
    fn save_all(&self, lessons: &[Lesson]) -> impl Future<Output = RepoResult<()>> + Send;
}

pub trait RoomRepository: Send + Sync {
    fn all(&self) -> impl Future<Output = RepoResult<Vec<Room>>> + Send;
}

pub trait ClassRepository: Send + Sync {
    fn all(&self) -> impl Future<Output = RepoResult<Vec<SchoolClass>>> + Send;
}
