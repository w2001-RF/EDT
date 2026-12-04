//! Strongly typed identifiers, so a teacher id can never be passed where a
//! room id is expected.

use serde::{Deserialize, Serialize};
use std::fmt;

macro_rules! id_type {
    ($($name:ident => $prefix:literal),* $(,)?) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
        #[serde(transparent)]
        pub struct $name(pub u32);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, concat!($prefix, "#{}"), self.0)
            }
        }
    )*};
}

id_type! {
    TeacherId => "teacher",
    ClassId => "class",
    RoomId => "room",
    SubjectId => "subject",
    LessonId => "lesson",
    VersionId => "version",
    AbsenceId => "absence",
    ConstraintId => "constraint",
}
