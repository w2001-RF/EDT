//! Stage 1 of the engine: `solve_weekly`.
//!
//! Every engine sits behind [`TimetableBackend`], so CP-SAT, Pumpkin,
//! SolverForge or a home-made LNS can be swapped without touching the rest.

pub mod cpsat;
pub mod greedy;

use edt_domain::{Instance, LessonId, Timetable};
use serde::Serialize;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct SolveParams {
    pub time_limit: Duration,
    /// Placements to keep as they are (pinned sessions, minimal-change re-solves).
    pub fixed: Timetable,
    /// Previous solution, used as a starting point (stability).
    pub hint: Timetable,
    /// Penalty per lesson placed elsewhere than in `hint` (minimal
    /// perturbation, e.g. when re-solving after a long absence). 0 = free.
    pub change_penalty: u32,
}

impl Default for SolveParams {
    fn default() -> Self {
        Self {
            time_limit: Duration::from_secs(60),
            fixed: Timetable::default(),
            hint: Timetable::default(),
            change_penalty: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SolveStats {
    pub backend: &'static str,
    pub elapsed_ms: u64,
    /// Weighted sum of soft-constraint penalties (0 when not optimised).
    pub soft_penalty: u64,
    /// True when the solver proved the penalty is minimal.
    pub optimal: bool,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Solution {
    pub timetable: Timetable,
    pub stats: SolveStats,
}

/// Why no timetable could be produced. The conflicting lessons and school
/// constraints (indices into `Instance::constraints`) form, ideally, a
/// minimal set that the AI assistant turns into a sentence.
#[derive(Debug, Clone, Serialize, thiserror::Error)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SolveError {
    #[error("infeasible: {reason}")]
    Infeasible {
        reason: String,
        lessons: Vec<LessonId>,
        constraints: Vec<usize>,
    },
    #[error("time limit reached without a feasible solution")]
    Timeout,
    #[error("invalid instance: {message}")]
    InvalidInstance { message: String },
    #[error("solver unavailable: {message}")]
    Unavailable { message: String },
}

impl SolveError {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::InvalidInstance {
            message: message.into(),
        }
    }
}

pub trait TimetableBackend: Send + Sync {
    fn name(&self) -> &'static str;
    fn solve(&self, instance: &Instance, params: &SolveParams) -> Result<Solution, SolveError>;
}
