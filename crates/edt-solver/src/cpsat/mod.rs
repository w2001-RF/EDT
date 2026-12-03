//! CP-SAT backend. The model is built here, in Rust; an OR-Tools runner
//! process (`python/cpsat-runner`) only solves it. The runner is a separate
//! process so OR-Tools never has to be compiled into the Rust binaries.

mod model;
pub mod proto;

use crate::{Solution, SolveError, SolveParams, SolveStats, TimetableBackend};
use edt_domain::Instance;
use proto::{RunnerRequest, RunnerResponse, SatParameters};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

pub use model::Weights;

#[derive(Debug, Clone)]
pub struct CpSatBackend {
    /// Program and arguments that start the runner.
    pub command: Vec<String>,
    pub num_workers: Option<i32>,
    pub weights: Weights,
}

impl CpSatBackend {
    pub fn new(command: Vec<String>) -> Self {
        Self {
            command,
            num_workers: None,
            weights: Weights::default(),
        }
    }

    /// Uses the virtual environment created by `uv sync` in `runner_dir`
    /// (`python/cpsat-runner`).
    pub fn from_runner_dir(runner_dir: &Path) -> Self {
        let python = venv_python(runner_dir);
        Self::new(vec![
            python.to_string_lossy().into_owned(),
            "-m".into(),
            "cpsat_runner".into(),
        ])
    }

    /// True if the runner's interpreter exists (does not start it).
    pub fn is_installed(&self) -> bool {
        self.command
            .first()
            .is_some_and(|p| Path::new(p).exists() || which(p))
    }

    fn run(&self, request: &RunnerRequest<'_>) -> Result<RunnerResponse, SolveError> {
        let (program, args) =
            self.command
                .split_first()
                .ok_or_else(|| SolveError::Unavailable {
                    message: "empty runner command".into(),
                })?;
        let unavailable = |e: std::io::Error| SolveError::Unavailable {
            message: format!("{program}: {e}"),
        };
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(unavailable)?;
        let body = serde_json::to_vec(request).map_err(|e| SolveError::invalid(e.to_string()))?;
        // Debugging aid: EDT_CPSAT_DUMP=path writes the request, to replay it with
        // `python -m cpsat_runner < path` (add "logSearchProgress": true).
        if let Some(path) = std::env::var_os("EDT_CPSAT_DUMP") {
            let _ = std::fs::write(path, &body);
        }
        child
            .stdin
            .take()
            .expect("piped stdin")
            .write_all(&body)
            .map_err(unavailable)?;
        let out = child.wait_with_output().map_err(unavailable)?;
        if !out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            return Err(SolveError::Unavailable {
                message: format!(
                    "runner exited with {}: {stdout} {}",
                    out.status,
                    stderr.trim()
                ),
            });
        }
        serde_json::from_slice(&out.stdout).map_err(|e| SolveError::Unavailable {
            message: format!("unreadable runner output: {e}"),
        })
    }
}

impl TimetableBackend for CpSatBackend {
    fn name(&self) -> &'static str {
        "cpsat"
    }

    fn solve(&self, instance: &Instance, params: &SolveParams) -> Result<Solution, SolveError> {
        let started = Instant::now();
        // Warm start: without a previous solution, the greedy baseline gives
        // CP-SAT a feasible point in milliseconds. It ignores soft
        // constraints; CP-SAT then improves on it.
        let warm;
        let params = if params.hint.placements.is_empty() {
            match crate::greedy::GreedyBackend.solve(instance, params) {
                Ok(s) => {
                    warm = SolveParams {
                        hint: s.timetable,
                        // Changes are counted against the caller's hint only.
                        change_penalty: 0,
                        ..params.clone()
                    };
                    &warm
                }
                Err(_) => params,
            }
        } else {
            params
        };
        let built = model::build(instance, params, &self.weights, false)?;
        let parameters = SatParameters {
            max_time_in_seconds: params.time_limit.as_secs_f64(),
            num_workers: self.num_workers,
            random_seed: Some(1),
        };
        let mut response = self.run(&RunnerRequest {
            model: &built.proto,
            parameters: &parameters,
        })?;

        // Infeasible: solve again with each hard school constraint behind an
        // assumption (single worker, so the core is reported) to explain why.
        let mut built = built;
        if response.status == "INFEASIBLE" {
            let explained = model::build(instance, params, &self.weights, true)?;
            if !explained.proto.assumptions.is_empty() {
                let mut p = parameters.clone();
                p.num_workers = Some(1);
                let mut feasibility = explained.proto.clone();
                feasibility.objective = None;
                response = self.run(&RunnerRequest {
                    model: &feasibility,
                    parameters: &p,
                })?;
                built = explained;
            }
        }

        match response.status.as_str() {
            "OPTIMAL" | "FEASIBLE" => Ok(Solution {
                timetable: built.decode(&response.solution),
                stats: SolveStats {
                    backend: self.name(),
                    elapsed_ms: started.elapsed().as_millis() as u64,
                    soft_penalty: response.objective_value.max(0.0).round() as u64,
                    optimal: response.status == "OPTIMAL",
                },
            }),
            "INFEASIBLE" => {
                let core = self.minimize_core(
                    &built.proto,
                    response.sufficient_assumptions_for_infeasibility,
                    params,
                )?;
                let constraints = built.constraints_in_core(&core);
                let reason = if constraints.is_empty() {
                    "the timetable is infeasible with the current resources (rooms, teachers, grid)"
                        .to_owned()
                } else {
                    format!("{} school constraint(s) conflict", constraints.len())
                };
                Err(SolveError::Infeasible {
                    reason,
                    lessons: Vec::new(),
                    constraints,
                })
            }
            // No solution reported in time (slow machine, heavy load): never
            // return worse than the warm start when it is a valid timetable.
            "UNKNOWN" => match hint_fallback(instance, params, &built.proto) {
                Some(soft_penalty) => Ok(Solution {
                    timetable: params.hint.clone(),
                    stats: SolveStats {
                        backend: self.name(),
                        elapsed_ms: started.elapsed().as_millis() as u64,
                        soft_penalty,
                        optimal: false,
                    },
                }),
                None => Err(SolveError::Timeout),
            },
            other => Err(SolveError::invalid(format!(
                "CP-SAT status {other}: {}",
                response.solution_info
            ))),
        }
    }
}

/// The warm start's soft penalty if it is a complete, valid timetable.
/// The penalty is the model objective evaluated on the (complete) hint.
fn hint_fallback(
    instance: &Instance,
    params: &SolveParams,
    proto: &proto::CpModelProto,
) -> Option<u64> {
    let hint = &params.hint;
    let complete = hint.placements.len() == instance.lessons.len();
    if !complete || !edt_validator::validate(instance, hint).is_empty() {
        return None;
    }
    let values: std::collections::HashMap<i32, i64> = proto
        .solution_hint
        .as_ref()
        .map(|h| {
            h.vars
                .iter()
                .copied()
                .zip(h.values.iter().copied())
                .collect()
        })
        .unwrap_or_default();
    let value = |r: i32| {
        if r >= 0 {
            values.get(&r).copied()
        } else {
            values.get(&(-r - 1)).map(|v| -v)
        }
    };
    let penalty = match &proto.objective {
        Some(o) => o
            .vars
            .iter()
            .zip(&o.coeffs)
            .map(|(r, c)| value(*r).map(|v| v * c))
            .sum::<Option<i64>>()?,
        None => 0,
    };
    Some(penalty.max(0) as u64)
}

impl CpSatBackend {
    /// Deletion-based minimisation: drops each assumption in turn and keeps
    /// it out if the model stays infeasible. CP-SAT's own core is sufficient
    /// but not always minimal; the explanation shown to users should be.
    fn minimize_core(
        &self,
        proto: &proto::CpModelProto,
        core: Vec<i32>,
        params: &SolveParams,
    ) -> Result<Vec<i32>, SolveError> {
        const MAX_CHECKS: usize = 30;
        if core.len() <= 1 {
            return Ok(core);
        }
        let mut feasibility = proto.clone();
        feasibility.objective = None;
        feasibility.solution_hint = None;
        let parameters = SatParameters {
            max_time_in_seconds: (params.time_limit.as_secs_f64() / 4.0).max(1.0),
            num_workers: Some(1),
            random_seed: Some(1),
        };
        let mut core = core;
        for lit in core.clone().into_iter().take(MAX_CHECKS) {
            if !core.contains(&lit) {
                continue;
            }
            let candidate: Vec<i32> = core.iter().copied().filter(|l| *l != lit).collect();
            feasibility.assumptions = candidate.clone();
            let r = self.run(&RunnerRequest {
                model: &feasibility,
                parameters: &parameters,
            })?;
            if r.status == "INFEASIBLE" {
                // Still infeasible without `lit`: shrink to the new core when CP-SAT gives one.
                let smaller: Vec<i32> = r
                    .sufficient_assumptions_for_infeasibility
                    .into_iter()
                    .filter(|l| candidate.contains(l))
                    .collect();
                core = if smaller.is_empty() {
                    candidate
                } else {
                    smaller
                };
            }
            // Feasible or unknown: `lit` is needed (or we cannot tell): keep it.
        }
        Ok(core)
    }
}

fn venv_python(dir: &Path) -> PathBuf {
    if cfg!(windows) {
        dir.join(".venv").join("Scripts").join("python.exe")
    } else {
        dir.join(".venv").join("bin").join("python")
    }
}

fn which(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| {
            dir.join(program).exists()
                || (cfg!(windows) && dir.join(format!("{program}.exe")).exists())
        })
    })
}
