import pytest

from data_pipelines.contract import SchoolData

DEMO = {
    "subjects": [
        {"id": 1, "name": "Mathématiques", "room_kind": "classroom"},
        {"id": 2, "name": "Physique-chimie", "room_kind": "physics_lab"},
    ],
    "teachers": [
        {"id": 1, "name": "M. Alami", "subjects": [1], "max_weekly_hours": 20},
        {"id": 2, "name": "Mme Benani", "subjects": [1, 2], "max_weekly_hours": 18},
    ],
    "rooms": [
        {"id": 1, "name": "Salle 1", "kind": "classroom", "capacity": 35},
        {"id": 2, "name": "Labo 1", "kind": "physics_lab", "capacity": 30},
    ],
    "classes": [{"id": 1, "code": "1AC-A", "size": 30}, {"id": 2, "code": "1AC-B", "size": 28}],
    "lessons": [
        {"id": 1, "class": 1, "subject": 1, "teacher": 1, "duration": 2},
        {"id": 2, "class": 1, "subject": 1, "teacher": 1, "duration": 2},
        {"id": 3, "class": 2, "subject": 1, "teacher": 2, "duration": 2},
        {"id": 4, "class": 1, "subject": 2, "teacher": 2, "duration": 1},
    ],
    "constraints": [
        {
            "spec": {"type": "TeacherUnavailable", "teacher": 2, "day": "WED",
                     "half_day": "afternoon", "strength": {"kind": "hard"}},
            "source_text": "Mme Benani indisponible le mercredi après-midi",
            "from_ai": False,
        }
    ],
}


@pytest.fixture
def demo() -> SchoolData:
    return SchoolData.model_validate(DEMO)
