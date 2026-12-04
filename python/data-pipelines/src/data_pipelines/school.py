"""Cleaning: workbook sheets -> `SchoolData`, the import payload of the API.

Real school files are messy: stray spaces, non-breaking spaces, curly
apostrophes, "mathematiques" for "Mathématiques", "24 h" for 24, the same
row twice. Names are matched on a normalised key (case, accents and
punctuation ignored); everything that cannot be fixed safely becomes an
`Issue` with its sheet and row, and nothing is imported while errors remain.
"""

from __future__ import annotations

import re
import unicodedata
from dataclasses import dataclass, field
from typing import Literal

import polars as pl

from .contract import SchoolData
from .workbook import (
    CLASSES,
    DAYS,
    HALF_DAYS,
    LESSONS,
    ROOM_KINDS,
    ROOMS,
    SHEETS,
    SUBJECTS,
    TEACHERS,
    UNAVAILABILITIES,
    Sheet,
)


@dataclass(frozen=True)
class Issue:
    level: Literal["error", "warning"]
    sheet: str
    row: int | None  # spreadsheet row (header is row 1)
    message: str

    def __str__(self) -> str:
        where = self.sheet if self.row is None else f"{self.sheet}, ligne {self.row}"
        return f"[{'erreur' if self.level == 'error' else 'attention'}] {where} : {self.message}"


@dataclass
class Cleaned:
    data: SchoolData
    issues: list[Issue] = field(default_factory=list)

    @property
    def errors(self) -> list[Issue]:
        return [i for i in self.issues if i.level == "error"]


def clean_text(value: object) -> str:
    """Trimmed, single-spaced text with straight apostrophes."""
    if value is None:
        return ""
    text = unicodedata.normalize("NFC", str(value))
    text = text.replace(" ", " ").replace("’", "'").replace("‘", "'")
    return re.sub(r"\s+", " ", text).strip()


def key(value: object) -> str:
    """Matching key: lower case, no accents, letters and digits only."""
    text = unicodedata.normalize("NFKD", clean_text(value).lower())
    text = "".join(c for c in text if not unicodedata.combining(c))
    return re.sub(r"[^a-z0-9]", "", text)


def number(value: str) -> int | None:
    """"24", "24 h", "24,0" -> 24; anything else -> None."""
    m = re.fullmatch(r"(\d+)(?:[.,]0+)?\s*(?:h|heures?)?", clean_text(value).lower())
    return int(m.group(1)) if m else None


ROOM_KIND_KEYS = {key(label): code for code, label in ROOM_KINDS.items()} | {
    key(code): code for code in ROOM_KINDS
} | {"salle": "classroom", "classe": "classroom", "labophysique": "physics_lab",
     "labosvt": "science_lab", "informatique": "computer_room", "terrain": "sports_field"}
DAY_KEYS = {key(fr): code for code, fr in DAYS.items()} | {key(c): c for c in DAYS}
HALF_DAY_KEYS = {key(fr): code for code, fr in HALF_DAYS.items()} | {
    "am": "morning", "pm": "afternoon", "apresmidi": "afternoon"}
YES = {"oui", "o", "yes", "y", "x", "1", "vrai", "true"}
NO = {"non", "n", "no", "0", "faux", "false", ""}


class Cleaner:
    def __init__(self, frames: dict[str, pl.DataFrame]):
        self.frames = frames
        self.issues: list[Issue] = []

    def error(self, sheet: Sheet, row: int | None, message: str) -> None:
        self.issues.append(Issue("error", sheet.name, row, message))

    def warn(self, sheet: Sheet, row: int | None, message: str) -> None:
        self.issues.append(Issue("warning", sheet.name, row, message))

    def rows(self, sheet: Sheet) -> list[tuple[int, dict[str, str]]]:
        """Cleaned, non-empty rows with their spreadsheet row number, exact
        duplicates removed (with a warning)."""
        frame = self.frames.get(sheet.name)
        if frame is None:
            if sheet.required:
                self.error(sheet, None, "feuille absente")
            return []
        headers = {key(c): c for c in frame.columns}
        missing = [c for c in sheet.columns if key(c) not in headers]
        if missing:
            self.error(sheet, None, f"colonne(s) absente(s) : {', '.join(missing)}")
            return []
        out: list[tuple[int, dict[str, str]]] = []
        seen: dict[tuple[str, ...], int] = {}
        for i, raw in enumerate(frame.iter_rows(named=True)):
            row = {c: clean_text(raw[headers[key(c)]]) for c in sheet.columns}
            if not any(row.values()):
                continue
            n = i + 2
            signature = tuple(key(v) for v in row.values())
            if signature in seen:
                self.warn(sheet, n, f"doublon de la ligne {seen[signature]}, ignoré")
                continue
            seen[signature] = n
            out.append((n, row))
        return out

    def positive(self, sheet: Sheet, n: int, column: str, value: str) -> int | None:
        v = number(value)
        if v is None or v <= 0:
            self.error(sheet, n, f"{column} : « {value} » n'est pas un entier positif")
            return None
        return v

    def clean(self) -> Cleaned:
        subjects_rows = self.rows(SUBJECTS)
        subjects: dict[str, int] = {}
        subject_list = []
        for n, row in subjects_rows:
            name, kind_text = row["Matière"], row["Type de salle"]
            if not name:
                self.error(SUBJECTS, n, "matière vide")
                continue
            if key(name) in subjects:
                self.error(SUBJECTS, n, f"« {name} » existe déjà")
                continue
            kind = ROOM_KIND_KEYS.get(key(kind_text))
            if kind is None:
                self.error(SUBJECTS, n, f"type de salle inconnu « {kind_text} »")
                continue
            subjects[key(name)] = len(subjects) + 1
            subject_list.append({"id": subjects[key(name)], "name": name, "room_kind": kind})

        teachers: dict[str, int] = {}
        teacher_list = []
        for n, row in self.rows(TEACHERS):
            name = row["Enseignant"]
            if not name:
                self.error(TEACHERS, n, "nom vide")
                continue
            if key(name) in teachers:
                self.error(TEACHERS, n, f"« {name} » existe déjà")
                continue
            ids = []
            for s in filter(None, (clean_text(x) for x in re.split(r"[,;/]", row["Matières"]))):
                sid = subjects.get(key(s))
                if sid is None:
                    self.error(TEACHERS, n, f"matière inconnue « {s} »")
                elif sid not in ids:
                    ids.append(sid)
            if not ids:
                self.warn(TEACHERS, n, f"{name} n'a aucune matière")
            hours = self.positive(TEACHERS, n, "Plafond hebdo (h)", row["Plafond hebdo (h)"])
            teachers[key(name)] = len(teachers) + 1
            teacher_list.append(
                {"id": teachers[key(name)], "name": name, "subjects": ids,
                 "max_weekly_hours": hours or 0}
            )

        room_list = []
        room_names: set[str] = set()
        for n, row in self.rows(ROOMS):
            name = row["Salle"]
            if not name or key(name) in room_names:
                self.error(ROOMS, n, f"salle vide ou en double « {name} »")
                continue
            kind = ROOM_KIND_KEYS.get(key(row["Type"]))
            if kind is None:
                self.error(ROOMS, n, f"type de salle inconnu « {row['Type']} »")
                continue
            capacity = self.positive(ROOMS, n, "Capacité", row["Capacité"])
            room_names.add(key(name))
            room_list.append({"id": len(room_list) + 1, "name": name, "kind": kind,
                              "capacity": capacity or 0})

        classes: dict[str, int] = {}
        class_list = []
        for n, row in self.rows(CLASSES):
            code = row["Classe"]
            if not code or key(code) in classes:
                self.error(CLASSES, n, f"classe vide ou en double « {code} »")
                continue
            size = self.positive(CLASSES, n, "Effectif", row["Effectif"])
            classes[key(code)] = len(classes) + 1
            class_list.append({"id": classes[key(code)], "code": code, "size": size or 0})

        lesson_list = []
        for n, row in self.rows(LESSONS):
            cid = classes.get(key(row["Classe"]))
            sid = subjects.get(key(row["Matière"]))
            tid = teachers.get(key(row["Enseignant"]))
            for value, label in ((cid, "classe"), (sid, "matière"), (tid, "enseignant")):
                if value is None:
                    column = {"classe": "Classe", "matière": "Matière", "enseignant": "Enseignant"}
                    self.error(LESSONS, n, f"{label} inconnu(e) « {row[column[label]]} »")
            count = self.positive(LESSONS, n, "Séances par semaine", row["Séances par semaine"])
            duration = self.positive(LESSONS, n, "Durée (h)", row["Durée (h)"])
            if None in (cid, sid, tid, count, duration):
                continue
            teacher = teacher_list[tid - 1]
            if sid not in teacher["subjects"]:
                self.error(LESSONS, n, f"{teacher['name']} n'enseigne pas {row['Matière']} "
                           "(voir la feuille Enseignants)")
                continue
            for _ in range(count):
                lesson_list.append({"id": len(lesson_list) + 1, "class": cid, "subject": sid,
                                    "teacher": tid, "duration": duration})

        constraints = []
        for n, row in self.rows(UNAVAILABILITIES):
            tid = teachers.get(key(row["Enseignant"]))
            day = DAY_KEYS.get(key(row["Jour"]))
            half = HALF_DAY_KEYS.get(key(row["Demi-journée"])) if row["Demi-journée"] else None
            hard = key(row["Obligatoire"])
            if tid is None:
                self.error(UNAVAILABILITIES, n, f"enseignant inconnu « {row['Enseignant']} »")
                continue
            if day is None:
                self.error(UNAVAILABILITIES, n, f"jour inconnu « {row['Jour']} »")
                continue
            if row["Demi-journée"] and half is None:
                self.error(UNAVAILABILITIES, n, f"demi-journée inconnue « {row['Demi-journée']} »")
                continue
            if hard not in YES | NO:
                self.error(UNAVAILABILITIES, n, f"obligatoire : oui ou non, pas « {row['Obligatoire']} »")
                continue
            constraints.append(
                {
                    "spec": {
                        "type": "TeacherUnavailable", "teacher": tid, "day": day, "half_day": half,
                        "strength": {"kind": "hard"} if hard in YES else {"kind": "soft", "weight": 5},
                    },
                    "source_text": f"{row['Enseignant']} indisponible le {row['Jour']} "
                    f"{row['Demi-journée']}".strip(),
                    "from_ai": False,
                }
            )

        data = SchoolData.model_validate(
            {"subjects": subject_list, "teachers": teacher_list, "rooms": room_list,
             "classes": class_list, "lessons": lesson_list, "constraints": constraints}
        )
        return Cleaned(data=data, issues=self.issues)


def clean(frames: dict[str, pl.DataFrame]) -> Cleaned:
    unknown = [name for name in frames if name not in {s.name for s in SHEETS}]
    cleaned = Cleaner(frames).clean()
    for name in unknown:
        cleaned.issues.append(Issue("warning", name, None, "feuille inconnue, ignorée"))
    return cleaned
