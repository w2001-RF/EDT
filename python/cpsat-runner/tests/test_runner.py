import pytest
from cpsat_runner import solve


def test_solves_small_model():
    model = {
        "variables": [{"domain": [0, 1]}, {"domain": [0, 1]}],
        "constraints": [{"exactlyOne": {"literals": [0, 1]}}],
        "objective": {"vars": [0], "coeffs": [5]},
    }
    out = solve({"model": model, "parameters": {"maxTimeInSeconds": 5}})
    assert out["status"] == "OPTIMAL"
    assert out["solution"] == [0, 1]


def test_reports_assumption_core():
    # a -> x, b -> not x, both assumed: infeasible, core = {a, b}.
    model = {
        "variables": [{"domain": [0, 1]}] * 3,
        "constraints": [
            {"enforcementLiteral": [1], "boolAnd": {"literals": [0]}},
            {"enforcementLiteral": [2], "boolAnd": {"literals": [-1]}},
        ],
        "assumptions": [1, 2],
    }
    out = solve({"model": model, "parameters": {"numWorkers": 1}})
    assert out["status"] == "INFEASIBLE"
    assert sorted(out["sufficientAssumptionsForInfeasibility"]) == [1, 2]


def test_rejects_unknown_field():
    with pytest.raises(Exception):
        solve({"model": {"variablez": []}})
