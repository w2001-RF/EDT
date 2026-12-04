import asyncio

from ai_service import tools
from ai_service.contract import ConflictFacts, ConstraintQuestion, CoverFacts, WhatIfFacts
from conftest import CATALOG, COVER_FACTS


def test_propose_constraint_sends_the_catalog_and_the_sentence(fake):
    fake.answers["ConstraintDraft"] = {
        "constraint": {
            "type": "MaxDailyHours", "class": 1, "subject": 1, "max": 2,
            "strength": {"kind": "soft", "weight": 5},
        },
        "explanation": "Pas plus de 2 h de maths par jour en 1AC-A.",
    }
    q = ConstraintQuestion.model_validate(
        {"text": "1AC-A : pas plus de 2 h de maths par jour si possible", "lang": "fr",
         "catalog": CATALOG}
    )
    draft = asyncio.run(tools.propose_constraint(fake, q))
    assert draft.constraint.root.class_.root == 1
    # The alias survives the round trip, as the Rust engine expects it.
    assert draft.model_dump(mode="json", by_alias=True)["constraint"]["class"] == 1
    call = fake.calls[0]
    assert call["effort"] == "low"
    assert '"name": "Mme Benani"' in call["prompt"]
    assert "pas plus de 2 h de maths" in call["prompt"]
    assert "en français" in call["prompt"]
    assert "TeacherUnavailable" in call["system"]


def test_arabic_answers_are_requested_in_arabic(fake):
    fake.answers["Explanation"] = {"text": "…", "suggestions": []}
    f = ConflictFacts.model_validate(
        {"lang": "ar", "reason": "r", "lessons": ["1AC-A"], "constraints": [], "context": []}
    )
    asyncio.run(tools.explain_conflict(fake, f))
    assert "arabe standard moderne" in fake.calls[0]["prompt"]


def test_cover_prompt_never_carries_an_absence_reason(fake):
    fake.answers["SubstituteAdvice"] = {"summary": "…", "notifications": []}
    payload = dict(COVER_FACTS, reason="Congé de maternité")  # defence in depth
    payload["sessions"] = [dict(COVER_FACTS["sessions"][0], reason="malade")]
    asyncio.run(tools.suggest_substitutes(fake, CoverFacts.model_validate(payload)))
    prompt = fake.calls[0]["prompt"]
    assert "Mme Lahlou" in prompt and "M. Tazi" in prompt
    assert "maternité" not in prompt and "malade" not in prompt and "reason" not in prompt


def test_what_if_summary_includes_the_conflict_when_infeasible(fake):
    fake.answers["WhatIfSummary"] = {"text": "Impossible."}
    f = WhatIfFacts.model_validate(
        {
            "lang": "fr", "scenario": ["ajout : M. Alami n'enseigne pas le lundi"],
            "feasible": False, "moved": 0, "teacher_changed": 0, "unchanged": 0, "changes": [],
            "conflict": {"lang": "fr", "reason": "3 leçons", "lessons": ["1AC-A · Maths"],
                         "constraints": ["M. Alami n'enseigne pas le lundi"],
                         "context": ["salle de classe : 6"]},
        }
    )
    assert asyncio.run(tools.summarize_what_if(fake, f)).text == "Impossible."
    assert "salle de classe : 6" in fake.calls[0]["prompt"]
