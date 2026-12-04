//! Stage 3 of the engine: `repair(event)` after an absence.
//!
//! - Short absence: for each dated session, rank the qualified teachers who
//!   are free and under their weekly ceiling ([`substitutes`]).
//! - Long absence: a temporary teacher takes the absent teacher's lessons in
//!   a period version, re-solved with as few changes as possible ([`period`]).

pub mod minimal;
pub mod period;
pub mod substitutes;

pub use minimal::{CHANGE_PENALTY, moved_count, solve_minimal_change};
pub use period::{Replan, ReplanStrategy, replan_for_substitute};
pub use substitutes::{CoverContext, CoverOption, SessionToCover, auto_assign, sessions_to_cover};
