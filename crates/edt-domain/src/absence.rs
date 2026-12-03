//! Teacher absences and how their sessions are covered.
//!
//! A short absence is covered session by session (a qualified substitute or
//! supervised study). A long one (maternity leave, long training) creates a
//! period version of the week with a temporary teacher.

use crate::ids::{AbsenceId, LessonId, TeacherId, VersionId};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum AbsenceStatus {
    /// Some sessions still have no cover.
    ToCover,
    /// A period version with a temporary teacher was created.
    PeriodCreated,
    /// Every session has a cover.
    Covered,
}

impl AbsenceStatus {
    pub fn code(self) -> &'static str {
        match self {
            Self::ToCover => "to_cover",
            Self::PeriodCreated => "period_created",
            Self::Covered => "covered",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        [Self::ToCover, Self::PeriodCreated, Self::Covered]
            .into_iter()
            .find(|s| s.code() == code)
    }
}

/// What the school records when a teacher is absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NewAbsence {
    pub teacher: TeacherId,
    pub first: NaiveDate,
    /// Inclusive.
    pub last: NaiveDate,
    /// Free text for the school only. Never sent to the AI assistant: an
    /// absence is passed on as an anonymous unavailability.
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Absence {
    pub id: AbsenceId,
    pub teacher: TeacherId,
    pub first: NaiveDate,
    pub last: NaiveDate,
    pub reason: Option<String>,
    pub status: AbsenceStatus,
    /// Period version created for a long absence.
    pub version: Option<VersionId>,
}

impl Absence {
    pub fn contains(&self, date: NaiveDate) -> bool {
        self.first <= date && date <= self.last
    }

    /// Calendar days covered, both ends included.
    pub fn days(&self) -> i64 {
        (self.last - self.first).num_days() + 1
    }
}

/// Who takes a session of the absent teacher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Cover {
    /// A qualified teacher teaches the lesson: the hours count for the subject.
    Teacher { teacher: TeacherId },
    /// Supervised study: the class is looked after, the lesson is lost.
    Study { supervisor: Option<TeacherId> },
}

impl Cover {
    /// The teacher busy with this cover, if any.
    pub fn teacher(&self) -> Option<TeacherId> {
        match *self {
            Cover::Teacher { teacher } => Some(teacher),
            Cover::Study { supervisor } => supervisor,
        }
    }
}

/// The cover chosen for one dated session of an absence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CoverAssignment {
    pub absence: AbsenceId,
    pub date: NaiveDate,
    pub lesson: LessonId,
    pub cover: Cover,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_serialises_with_a_kind_tag() {
        let c = Cover::Teacher {
            teacher: TeacherId(4),
        };
        assert_eq!(
            serde_json::to_string(&c).unwrap(),
            r#"{"kind":"teacher","teacher":4}"#
        );
        let s: Cover = serde_json::from_str(r#"{"kind":"study","supervisor":null}"#).unwrap();
        assert_eq!(s, Cover::Study { supervisor: None });
    }

    #[test]
    fn status_codes_round_trip() {
        for s in [
            AbsenceStatus::ToCover,
            AbsenceStatus::PeriodCreated,
            AbsenceStatus::Covered,
        ] {
            assert_eq!(AbsenceStatus::from_code(s.code()), Some(s));
        }
    }
}
