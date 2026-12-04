//! Constraint DSL entered by the school (by hand or through the AI
//! assistant). Defined once here; serialised with serde and, later, exported
//! as JSON Schema for LLM tool calling.

use crate::ids::{ClassId, ConstraintId, SubjectId, TeacherId};
use crate::time::Weekday;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum HalfDay {
    Morning,
    Afternoon,
}

/// Hard constraints must hold; soft ones carry a penalty weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Strength {
    #[cfg_attr(feature = "openapi", schema(title = "Hard"))]
    Hard,
    #[cfg_attr(feature = "openapi", schema(title = "Soft"))]
    Soft { weight: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type")]
pub enum ConstraintSpec {
    /// The teacher cannot teach on this day (whole day if `half_day` is `None`).
    #[cfg_attr(feature = "openapi", schema(title = "TeacherUnavailable"))]
    TeacherUnavailable {
        teacher: TeacherId,
        day: Weekday,
        half_day: Option<HalfDay>,
        strength: Strength,
    },
    /// Sessions of the subject should be scheduled in the morning.
    #[cfg_attr(feature = "openapi", schema(title = "SubjectInMorning"))]
    SubjectInMorning {
        subject: SubjectId,
        strength: Strength,
    },
    /// At most `max` hours of the subject per day for the class.
    #[cfg_attr(feature = "openapi", schema(title = "MaxDailyHours"))]
    MaxDailyHours {
        class: ClassId,
        subject: SubjectId,
        max: u8,
        strength: Strength,
    },
    /// Limit idle gaps in a teacher's day.
    #[cfg_attr(feature = "openapi", schema(title = "TeacherMaxGaps"))]
    TeacherMaxGaps {
        teacher: TeacherId,
        max_per_week: u8,
        strength: Strength,
    },
}

impl ConstraintSpec {
    pub fn strength(&self) -> Strength {
        match self {
            Self::TeacherUnavailable { strength, .. }
            | Self::SubjectInMorning { strength, .. }
            | Self::MaxDailyHours { strength, .. }
            | Self::TeacherMaxGaps { strength, .. } => *strength,
        }
    }

    pub fn is_hard(&self) -> bool {
        matches!(self.strength(), Strength::Hard)
    }
}

/// A constraint as stored: the structured form plus the original sentence
/// typed by the user, kept for audit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RecordedConstraint {
    pub spec: ConstraintSpec,
    pub source_text: Option<String>,
    pub from_ai: bool,
}

/// A recorded constraint with its storage id (to delete it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct StoredConstraint {
    pub id: ConstraintId,
    #[serde(flatten)]
    pub constraint: RecordedConstraint,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constraint_round_trips_through_json() {
        let c = ConstraintSpec::TeacherUnavailable {
            teacher: TeacherId(7),
            day: Weekday::Wed,
            half_day: Some(HalfDay::Afternoon),
            strength: Strength::Hard,
        };
        let json = serde_json::to_string(&c).unwrap();
        assert!(json.contains(r#""type":"TeacherUnavailable""#));
        assert_eq!(serde_json::from_str::<ConstraintSpec>(&json).unwrap(), c);
    }

    #[test]
    fn unknown_constraint_is_rejected() {
        let bad = r#"{"type":"MakeEveryoneHappy"}"#;
        assert!(serde_json::from_str::<ConstraintSpec>(bad).is_err());
    }
}
