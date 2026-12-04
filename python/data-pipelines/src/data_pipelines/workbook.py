"""The school's Excel workbook: sheet and column names, template, reading.

One sheet per kind of data, French headers, no ids: ids are assigned on
import and references use names ("M. Alami", "Mathématiques", "1AC-A").
"""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

import polars as pl

from .contract import SchoolData


@dataclass(frozen=True)
class Sheet:
    name: str
    columns: tuple[str, ...]
    required: bool = True
    help: str = ""


SUBJECTS = Sheet(
    "Matières",
    ("Matière", "Type de salle"),
    help="Type de salle : " + ", ".join(
        ["Salle de classe", "Labo de physique", "Labo de SVT", "Salle informatique",
         "Terrain de sport", "Gymnase"]
    ),
)
TEACHERS = Sheet(
    "Enseignants",
    ("Enseignant", "Matières", "Plafond hebdo (h)"),
    help="Matières séparées par des virgules ; plafond en heures par semaine.",
)
ROOMS = Sheet("Salles", ("Salle", "Type", "Capacité"))
CLASSES = Sheet("Classes", ("Classe", "Effectif"))
LESSONS = Sheet(
    "Leçons",
    ("Classe", "Matière", "Enseignant", "Séances par semaine", "Durée (h)"),
    help="Une ligne par classe et matière ; la durée est celle d'une séance.",
)
UNAVAILABILITIES = Sheet(
    "Indisponibilités",
    ("Enseignant", "Jour", "Demi-journée", "Obligatoire"),
    required=False,
    help="Jour : lundi…samedi ; demi-journée : matin, après-midi ou vide (journée) ; "
    "obligatoire : oui ou non.",
)
SHEETS = (SUBJECTS, TEACHERS, ROOMS, CLASSES, LESSONS, UNAVAILABILITIES)

ROOM_KINDS = {
    "classroom": "Salle de classe",
    "physics_lab": "Labo de physique",
    "science_lab": "Labo de SVT",
    "computer_room": "Salle informatique",
    "sports_field": "Terrain de sport",
    "gym": "Gymnase",
}
DAYS = {"MON": "lundi", "TUE": "mardi", "WED": "mercredi", "THU": "jeudi", "FRI": "vendredi",
        "SAT": "samedi"}
HALF_DAYS = {"morning": "matin", "afternoon": "après-midi"}


def frames_of(data: SchoolData) -> dict[str, pl.DataFrame]:
    """The workbook content of existing data (export, or a filled template)."""
    subjects = {s.id.root: s.name for s in data.subjects}
    teachers = {t.id.root: t.name for t in data.teachers}
    classes = {c.id.root: c.code for c in data.classes}

    lessons: dict[tuple[str, str, str, int], int] = {}
    for lesson in data.lessons:
        key = (
            classes.get(lesson.class_.root, "?"),
            subjects.get(lesson.subject.root, "?"),
            teachers.get(lesson.teacher.root, "?"),
            lesson.duration,
        )
        lessons[key] = lessons.get(key, 0) + 1

    unavailable = []
    for c in data.constraints or []:
        spec = c.spec.root
        if getattr(spec, "type", None) == "TeacherUnavailable":
            unavailable.append(
                {
                    "Enseignant": teachers.get(spec.teacher.root, "?"),
                    "Jour": DAYS[spec.day.root],
                    "Demi-journée": HALF_DAYS[spec.half_day.root] if spec.half_day else "",
                    "Obligatoire": "oui" if spec.strength.root.kind == "hard" else "non",
                }
            )

    return {
        SUBJECTS.name: pl.DataFrame(
            {"Matière": [s.name for s in data.subjects],
             "Type de salle": [ROOM_KINDS[s.room_kind.root] for s in data.subjects]}
        ),
        TEACHERS.name: pl.DataFrame(
            {
                "Enseignant": [t.name for t in data.teachers],
                "Matières": [", ".join(subjects[s.root] for s in t.subjects) for t in data.teachers],
                "Plafond hebdo (h)": [t.max_weekly_hours for t in data.teachers],
            }
        ),
        ROOMS.name: pl.DataFrame(
            {"Salle": [r.name for r in data.rooms],
             "Type": [ROOM_KINDS[r.kind.root] for r in data.rooms],
             "Capacité": [r.capacity for r in data.rooms]}
        ),
        CLASSES.name: pl.DataFrame(
            {"Classe": [c.code for c in data.classes], "Effectif": [c.size for c in data.classes]}
        ),
        LESSONS.name: pl.DataFrame(
            {
                "Classe": [k[0] for k in lessons],
                "Matière": [k[1] for k in lessons],
                "Enseignant": [k[2] for k in lessons],
                "Séances par semaine": list(lessons.values()),
                "Durée (h)": [k[3] for k in lessons],
            }
        ),
        UNAVAILABILITIES.name: pl.DataFrame(
            unavailable, schema={c: pl.String for c in UNAVAILABILITIES.columns}
        ),
    }


def empty_frames() -> dict[str, pl.DataFrame]:
    return {s.name: pl.DataFrame(schema={c: pl.String for c in s.columns}) for s in SHEETS}


def write_workbook(path: Path, frames: dict[str, pl.DataFrame]) -> None:
    """Writes one sheet per frame, plus a "Lisez-moi" sheet."""
    import xlsxwriter

    with xlsxwriter.Workbook(path) as wb:
        readme = wb.add_worksheet("Lisez-moi")
        readme.set_column(0, 0, 22)
        readme.set_column(1, 1, 100)
        readme.write(0, 0, "Feuille")
        readme.write(0, 1, "Contenu")
        for i, sheet in enumerate(SHEETS, start=1):
            readme.write(i, 0, sheet.name)
            note = ", ".join(sheet.columns)
            if sheet.help:
                note += f". {sheet.help}"
            if not sheet.required:
                note += " (feuille facultative)"
            readme.write(i, 1, note)
        for sheet in SHEETS:
            frame = frames.get(sheet.name, pl.DataFrame(schema={c: pl.String for c in sheet.columns}))
            frame.write_excel(wb, worksheet=sheet.name, autofit=True)


def read_workbook(path: Path) -> dict[str, pl.DataFrame]:
    """Every sheet of the workbook, as strings (cleaning comes next)."""
    names = {s.name for s in SHEETS}
    frames = pl.read_excel(path, sheet_id=0, infer_schema_length=0, raise_if_empty=False)
    return {name: frame for name, frame in frames.items() if name in names}
