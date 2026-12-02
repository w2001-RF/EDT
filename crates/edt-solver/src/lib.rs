//! Stage 1 of the engine: `solve_weekly`.
//!
//! Every engine sits behind [`TimetableBackend`], so CP-SAT, Pumpkin,
//! SolverForge or a home-made LNS can be swapped without touching the rest.

pub mod greedy;

use edt_domain::{Instance, LessonId, Timetable};
use serde::Serialize;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct SolveParams {
    pub time_limit: Duration,
    /// Placements to keep as they are (pinned sessions, minimal-change re-solves).
    pub fixed: Timetable,
}

impl Default for SolveParams {
    fn default() -> Self {
        Self {
            time_limit: Duration::from_secs(60),
            fixed: Timetable::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SolveStats {
    pub backend: &'static str,
    pub elapsed: Duration,
    pub soft_penalty: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Solution {
    pub timetable: Timetable,
    pub stats: SolveStats,
}

/// Why no timetable could be produced. `conflicting` is the (ideally minimal)
/// set of elements in conflict, which the AI assistant turns into a sentence.
#[derive(Debug, Clone, Serialize, thiserror::Error)]
pub enum SolveError {
    #[error("infeasible: {reason}")]
    Infeasible {
        reason: String,
        conflicting: Vec<LessonId>,
    },
    #[error("time limit reached without a feasible solution")]
    Timeout,
    #[error("invalid instance: {0}")]
    InvalidInstance(String),
}

pub trait TimetableBackend: Send + Sync {
    fn name(&self) -> &'static str;
    fn solve(&self, instance: &Instance, params: &SolveParams) -> Result<Solution, SolveError>;
}
