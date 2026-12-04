from fastapi.testclient import TestClient

from ai_service.app import create_app
from ai_service.llm import LlmError, LlmUnavailable
from conftest import CATALOG, COVER_FACTS


def client(fake):
    return TestClient(create_app(fake, "test-model"))


def test_health(fake):
    assert client(fake).get("/health").json() == {"status": "ok", "model": "test-model"}


def test_propose_constraint_returns_the_engine_json(fake):
    fake.answers["ConstraintDraft"] = {
        "constraint": {"type": "TeacherUnavailable", "teacher": 8, "day": "WED",
                       "half_day": "afternoon", "strength": {"kind": "hard"}},
        "explanation": "Mme Benani indisponible le mercredi après-midi.",
    }
    r = client(fake).post(
        "/v1/propose-constraint",
        json={"text": "Mme Benani ne travaille pas le mercredi après-midi", "lang": "fr",
              "catalog": CATALOG},
    )
    assert r.status_code == 200, r.text
    assert r.json()["constraint"] == {
        "type": "TeacherUnavailable", "teacher": 8, "day": "WED",
        "half_day": "afternoon", "strength": {"kind": "hard"},
    }


def test_no_constraint_is_a_valid_answer(fake):
    fake.answers["ConstraintDraft"] = {"constraint": None, "explanation": "Deux M. Alami ?"}
    r = client(fake).post(
        "/v1/propose-constraint", json={"text": "M. Alami", "lang": "fr", "catalog": CATALOG}
    )
    assert r.status_code == 200
    assert r.json()["constraint"] is None


def test_errors_map_to_503_and_502(fake):
    fake.error = LlmUnavailable("no credentials")
    r = client(fake).post("/v1/suggest-substitutes", json=COVER_FACTS)
    assert r.status_code == 503
    assert "no credentials" in r.json()["detail"]
    fake.error = LlmError("refusé")
    assert client(fake).post("/v1/suggest-substitutes", json=COVER_FACTS).status_code == 502


def test_malformed_facts_are_rejected(fake):
    r = client(fake).post("/v1/explain-conflict", json={"lang": "fr"})
    assert r.status_code == 422
    assert fake.calls == []
