"""Consistency checks before import: what makes a timetable impossible, found
in seconds rather than after a solver run.

Polars lazy queries over the cleaned data. The default week has 40 open
one-hour slots (École Plus grid: 6 days × 8 slots, Wednesday and Saturday
afternoons off).
"""

from __future__ import annotations

import polars as pl

from .contract import SchoolData
from .school import Issue
from .workbook import ROOM_KINDS

OPEN_SLOTS = 40


def tables(data: SchoolData) -> dict[str, pl.LazyFrame]:
    d = data.model_dump(mode="json", by_alias=True)
    return {
        "teachers": pl.LazyFrame(
            [{"teacher": t["id"], "teacher_name": t["name"], "max_hours": t["max_weekly_hours"]}
             for t in d["teachers"]],
            schema={"teacher": pl.Int64, "teacher_name": pl.String, "max_hours": pl.Int64},
        ),
        "subjects": pl.LazyFrame(
            [{"subject": s["id"], "subject_name": s["name"], "room_kind": s["room_kind"]}
             for s in d["subjects"]],
            schema={"subject": pl.Int64, "subject_name": pl.String, "room_kind": pl.String},
        ),
        "rooms": pl.LazyFrame(
            [{"room": r["id"], "room_kind": r["kind"], "capacity": r["capacity"]}
             for r in d["rooms"]],
            schema={"room": pl.Int64, "room_kind": pl.String, "capacity": pl.Int64},
        ),
        "classes": pl.LazyFrame(
            [{"class": c["id"], "class_code": c["code"], "size": c["size"]} for c in d["classes"]],
            schema={"class": pl.Int64, "class_code": pl.String, "size": pl.Int64},
        ),
        "lessons": pl.LazyFrame(
            d["lessons"],
            schema={"id": pl.Int64, "class": pl.Int64, "subject": pl.Int64, "teacher": pl.Int64,
                    "duration": pl.Int64},
        ),
    }


def check(data: SchoolData, open_slots: int = OPEN_SLOTS) -> list[Issue]:
    t = tables(data)
    issues: list[Issue] = []

    # Teachers over their weekly ceiling.
    load = (
        t["lessons"].group_by("teacher").agg(pl.col("duration").sum().alias("hours"))
        .join(t["teachers"], on="teacher", how="right")
        .with_columns(pl.col("hours").fill_null(0))
    ).collect()
    for r in load.filter(pl.col("hours") > pl.col("max_hours")).iter_rows(named=True):
        issues.append(Issue("error", "Leçons", None,
                            f"{r['teacher_name']} : {r['hours']} h de cours pour un plafond "
                            f"de {r['max_hours']} h"))
    for r in load.filter(pl.col("hours") == 0).iter_rows(named=True):
        issues.append(Issue("warning", "Enseignants", None, f"{r['teacher_name']} n'a aucune leçon"))

    # Classes with more hours than the week has.
    class_hours = (
        t["lessons"].group_by("class").agg(pl.col("duration").sum().alias("hours"))
        .join(t["classes"], on="class", how="right")
        .with_columns(pl.col("hours").fill_null(0))
    ).collect()
    for r in class_hours.filter(pl.col("hours") > open_slots).iter_rows(named=True):
        issues.append(Issue("error", "Leçons", None,
                            f"{r['class_code']} : {r['hours']} h par semaine pour {open_slots} "
                            "créneaux ouverts"))
    for r in class_hours.filter(pl.col("hours") == 0).iter_rows(named=True):
        issues.append(Issue("warning", "Classes", None, f"{r['class_code']} n'a aucune leçon"))

    # Every lesson needs a room of the right kind, large enough for the class.
    rooms_by_kind = t["rooms"].group_by("room_kind").agg(
        pl.col("capacity").max().alias("largest"), pl.len().alias("rooms")
    )
    needs = (
        t["lessons"].join(t["subjects"], on="subject").join(t["classes"], on="class")
        .group_by("class_code", "size", "subject_name", "room_kind").agg(pl.len().alias("n"))
        .join(rooms_by_kind, on="room_kind", how="left")
    ).collect()
    for r in needs.iter_rows(named=True):
        kind = ROOM_KINDS.get(r["room_kind"], r["room_kind"])
        if r["rooms"] is None:
            issues.append(Issue("error", "Salles", None,
                                f"aucune salle de type « {kind} » pour {r['subject_name']} "
                                f"({r['class_code']})"))
        elif r["largest"] < r["size"]:
            issues.append(Issue("error", "Salles", None,
                                f"{r['class_code']} ({r['size']} élèves) : la plus grande "
                                f"« {kind} » n'a que {r['largest']} places ({r['subject_name']})"))

    # Room kinds asked for more hours than their rooms offer.
    demand = (
        t["lessons"].join(t["subjects"], on="subject")
        .group_by("room_kind").agg(pl.col("duration").sum().alias("hours"))
        .join(rooms_by_kind, on="room_kind", how="inner")
        .with_columns((pl.col("rooms") * open_slots).alias("supply"))
    ).collect()
    for r in demand.filter(pl.col("hours") > pl.col("supply")).iter_rows(named=True):
        kind = ROOM_KINDS.get(r["room_kind"], r["room_kind"])
        issues.append(Issue("error", "Salles", None,
                            f"« {kind} » : {r['hours']} h demandées pour {r['supply']} h "
                            f"disponibles ({r['rooms']} salle(s))"))
    return issues
