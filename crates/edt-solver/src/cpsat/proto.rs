//! The subset of OR-Tools' `cp_model.proto` / `sat_parameters.proto` the
//! engine uses, serialised as proto-JSON (camelCase field names). The runner
//! parses it with the official protobuf parser, which rejects unknown fields.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpModelProto {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub variables: Vec<IntegerVariableProto>,
    pub constraints: Vec<ConstraintProto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub objective: Option<CpObjectiveProto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solution_hint: Option<PartialVariableAssignment>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub assumptions: Vec<i32>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegerVariableProto {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Sorted list of disjoint intervals `[lb0, ub0, lb1, ub1, …]`.
    pub domain: Vec<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConstraintProto {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub enforcement_literal: Vec<i32>,
    #[serde(flatten)]
    pub kind: ConstraintKind,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConstraintKind {
    BoolOr(BoolArgumentProto),
    BoolAnd(BoolArgumentProto),
    AtMostOne(BoolArgumentProto),
    ExactlyOne(BoolArgumentProto),
    Linear(LinearConstraintProto),
}

#[derive(Debug, Clone, Serialize)]
pub struct BoolArgumentProto {
    pub literals: Vec<i32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LinearConstraintProto {
    pub vars: Vec<i32>,
    pub coeffs: Vec<i64>,
    pub domain: Vec<i64>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CpObjectiveProto {
    pub vars: Vec<i32>,
    pub coeffs: Vec<i64>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct PartialVariableAssignment {
    pub vars: Vec<i32>,
    pub values: Vec<i64>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SatParameters {
    pub max_time_in_seconds: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num_workers: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub random_seed: Option<i32>,
    // Note: `repair_hint` crashes OR-Tools 9.15 on some models
    // (`heuristics.fixed_search != nullptr`); do not add it back untested.
}

#[derive(Debug, Clone, Serialize)]
pub struct RunnerRequest<'a> {
    pub model: &'a CpModelProto,
    pub parameters: &'a SatParameters,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunnerResponse {
    pub status: String,
    #[serde(default)]
    pub solution: Vec<i64>,
    #[serde(default)]
    pub objective_value: f64,
    #[serde(default)]
    pub sufficient_assumptions_for_infeasibility: Vec<i32>,
    #[serde(default)]
    pub wall_time: f64,
    #[serde(default)]
    pub solution_info: String,
}

/// Small builder over [`CpModelProto`].
#[derive(Debug, Default)]
pub struct ModelBuilder {
    pub proto: CpModelProto,
    objective: CpObjectiveProto,
}

/// Negation of a Boolean literal, in CP-SAT's encoding.
pub fn not(lit: i32) -> i32 {
    -lit - 1
}

impl ModelBuilder {
    pub fn new_var(&mut self, lb: i64, ub: i64) -> i32 {
        self.proto.variables.push(IntegerVariableProto {
            name: String::new(),
            domain: vec![lb, ub],
        });
        (self.proto.variables.len() - 1) as i32
    }

    pub fn new_bool(&mut self) -> i32 {
        self.new_var(0, 1)
    }

    fn push(&mut self, enforcement: Vec<i32>, kind: ConstraintKind) {
        self.proto.constraints.push(ConstraintProto {
            name: String::new(),
            enforcement_literal: enforcement,
            kind,
        });
    }

    pub fn exactly_one(&mut self, literals: Vec<i32>) {
        self.push(
            vec![],
            ConstraintKind::ExactlyOne(BoolArgumentProto { literals }),
        );
    }

    pub fn at_most_one(&mut self, literals: Vec<i32>) {
        if literals.len() > 1 {
            self.push(
                vec![],
                ConstraintKind::AtMostOne(BoolArgumentProto { literals }),
            );
        }
    }

    /// `lb <= sum(coeffs * vars) <= ub`, only when every enforcement literal is true.
    pub fn linear(&mut self, terms: &[(i32, i64)], lb: i64, ub: i64, enforcement: Vec<i32>) {
        let (vars, coeffs) = terms.iter().copied().unzip();
        self.push(
            enforcement,
            ConstraintKind::Linear(LinearConstraintProto {
                vars,
                coeffs,
                domain: vec![lb, ub],
            }),
        );
    }

    pub fn minimize_term(&mut self, var: i32, coeff: i64) {
        if coeff != 0 {
            self.objective.vars.push(var);
            self.objective.coeffs.push(coeff);
        }
    }

    pub fn build(mut self) -> CpModelProto {
        if !self.objective.vars.is_empty() {
            self.proto.objective = Some(self.objective);
        }
        self.proto
    }
}
