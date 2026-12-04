from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any

import pytest
from pydantic import BaseModel


@dataclass
class FakeLlm:
    """Returns canned answers (by output type) and records every call."""

    answers: dict[str, Any] = field(default_factory=dict)
    calls: list[dict[str, Any]] = field(default_factory=list)
    error: Exception | None = None
    name: str = "fake"

    async def structured(self, *, system, prompt, output: type[BaseModel], effort):
        self.calls.append({"system": system, "prompt": prompt, "output": output, "effort": effort})
        if self.error is not None:
            raise self.error
        return output.model_validate(self.answers[output.__name__])


@pytest.fixture
def fake() -> FakeLlm:
    return FakeLlm()


CATALOG = {
    "teachers": [
        {"id": 1, "name": "M. Alami", "subjects": ["Mathématiques"]},
        {"id": 8, "name": "Mme Benani", "subjects": ["Physique-chimie"]},
    ],
    "subjects": [{"id": 1, "name": "Mathématiques"}, {"id": 5, "name": "Physique-chimie"}],
    "classes": [{"id": 1, "name": "1AC-A"}],
}

COVER_FACTS = {
    "lang": "fr",
    "absent_teacher": "M. Tazi",
    "first": "2026-09-14",
    "last": "2026-09-15",
    "sessions": [
        {
            "date": "2026-09-14",
            "when": "lundi 09:00, 1 h",
            "what": "1AC-A · Français",
            "assigned": None,
            "options": [
                {"teacher": 6, "label": "Mme Lahlou", "qualified": True, "week_hours": 10,
                 "max_weekly_hours": 24},
                {"teacher": None, "label": "étude surveillée", "qualified": False,
                 "week_hours": 0, "max_weekly_hours": 0},
            ],
        }
    ],
}
