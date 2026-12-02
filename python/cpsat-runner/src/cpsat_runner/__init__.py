"""Runs a CP-SAT model built by the Rust engine (`edt-solver`, backend `cpsat`).

The model is entirely built in Rust; this process only solves it.

Protocol
--------
stdin  : {"model": <CpModelProto as proto-JSON>, "parameters": <SatParameters as proto-JSON>}
stdout : {"status": "OPTIMAL" | "FEASIBLE" | "INFEASIBLE" | "MODEL_INVALID" | "UNKNOWN",
          "solution": [int, ...], "objectiveValue": float, "bestObjectiveBound": float,
          "sufficientAssumptionsForInfeasibility": [int, ...], "wallTime": float,
          "solutionInfo": str}
On a malformed request: exit code 2 and {"error": "..."} on stdout.

Parsing goes through the official protobuf JSON parser, which rejects unknown
fields: a typo in the Rust model fails loudly instead of being ignored.
"""

from __future__ import annotations

import json
import sys

from google.protobuf import json_format, text_format
from ortools.sat import cp_model_pb2, sat_parameters_pb2
from ortools.sat.python import cp_model


def solve(request: dict) -> dict:
    model_pb = json_format.ParseDict(request["model"], cp_model_pb2.CpModelProto())
    params_pb = json_format.ParseDict(request.get("parameters", {}), sat_parameters_pb2.SatParameters())

    model = cp_model.CpModel()
    model.proto.parse_text_format(text_format.MessageToString(model_pb))
    solver = cp_model.CpSolver()
    solver.parameters.merge_text_format(text_format.MessageToString(params_pb))
    solver.solve(model)

    response = text_format.Parse(str(solver.response_proto), cp_model_pb2.CpSolverResponse())
    return {
        "status": cp_model_pb2.CpSolverStatus.Name(response.status),
        "solution": list(response.solution),
        "objectiveValue": response.objective_value,
        "bestObjectiveBound": response.best_objective_bound,
        "sufficientAssumptionsForInfeasibility": list(response.sufficient_assumptions_for_infeasibility),
        "wallTime": response.wall_time,
        "solutionInfo": response.solution_info,
    }


def main() -> None:
    try:
        request = json.load(sys.stdin)
        result = solve(request)
    except (KeyError, ValueError, json_format.ParseError, text_format.ParseError) as exc:
        json.dump({"error": f"{type(exc).__name__}: {exc}"}, sys.stdout)
        sys.exit(2)
    json.dump(result, sys.stdout)


if __name__ == "__main__":
    main()
