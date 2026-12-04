"""Statistics for the school's management, computed with DuckDB over data
read from the API: hours actually taught against the targets, teachers'
loads, and how absences were covered."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

import duckdb
import polars as pl


@dataclass
class Stats:
    volumes: pl.DataFrame
    teachers: pl.DataFrame
    covers: pl.DataFrame


def compute(instance: dict[str, Any], annual: dict[str, Any], absences: list[dict[str, Any]]) -> Stats:
    con = duckdb.connect()
    con.register("subjects", pl.DataFrame(
        [{"subject": s["id"], "subject_name": s["name"]} for s in instance["subjects"]],
        schema={"subject": pl.Int64, "subject_name": pl.String}))
    con.register("classes", pl.DataFrame(
        [{"class": c["id"], "class_code": c["code"]} for c in instance["classes"]],
        schema={"class": pl.Int64, "class_code": pl.String}))
    con.register("teachers", pl.DataFrame(
        [{"teacher": t["id"], "teacher_name": t["name"], "max_hours": t["max_weekly_hours"]}
         for t in instance["teachers"]],
        schema={"teacher": pl.Int64, "teacher_name": pl.String, "max_hours": pl.Int64}))
    con.register("lessons", pl.DataFrame(
        instance["lessons"],
        schema={"id": pl.Int64, "class": pl.Int64, "subject": pl.Int64, "teacher": pl.Int64,
                "duration": pl.Int64}))
    con.register("volume", pl.DataFrame(
        annual["lines"],
        schema={"class": pl.Int64, "subject": pl.Int64, "target_minutes": pl.Int64,
                "nominal_minutes": pl.Int64, "planned_minutes": pl.Int64,
                "lost_holidays": pl.Int64, "lost_provisional": pl.Int64,
                "lost_exceptional": pl.Int64, "lost_ramadan": pl.Int64,
                "lost_absences": pl.Int64}))
    # The reason of an absence is never read: only dates and counts.
    con.register("absences", pl.DataFrame(
        [{"teacher": a["teacher"], "teacher_name": a["teacher_name"], "status": a["status"],
          "sessions": a["sessions"], "covered": a["covered"]} for a in absences],
        schema={"teacher": pl.Int64, "teacher_name": pl.String, "status": pl.String,
                "sessions": pl.Int64, "covered": pl.Int64}))

    volumes = con.sql("""
        SELECT s.subject_name AS "Matière",
               round(sum(v.target_minutes) / 60.0, 1) AS "Cible (h)",
               round(sum(v.planned_minutes) / 60.0, 1) AS "Dispensé (h)",
               round(sum(v.planned_minutes - v.target_minutes) / 60.0, 1) AS "Écart (h)",
               round(100.0 * sum(v.planned_minutes) / nullif(sum(v.target_minutes), 0), 1)
                   AS "Taux (%)",
               round(sum(v.lost_holidays + v.lost_provisional) / 60.0, 1) AS "Fériés (h)",
               round(sum(v.lost_exceptional) / 60.0, 1) AS "Exceptionnels (h)",
               round(sum(v.lost_ramadan) / 60.0, 1) AS "Ramadan (h)",
               round(sum(v.lost_absences) / 60.0, 1) AS "Absences (h)"
        FROM volume v JOIN subjects s USING (subject)
        GROUP BY s.subject_name
        ORDER BY "Taux (%)", "Matière"
    """).pl()

    teachers = con.sql("""
        SELECT t.teacher_name AS "Enseignant",
               coalesce(sum(l.duration), 0) AS "Heures / semaine",
               t.max_hours AS "Plafond (h)",
               round(100.0 * coalesce(sum(l.duration), 0) / nullif(t.max_hours, 0), 1)
                   AS "Charge (%)",
               count(DISTINCT l.class) AS "Classes"
        FROM teachers t LEFT JOIN lessons l USING (teacher)
        GROUP BY t.teacher_name, t.max_hours
        ORDER BY "Charge (%)" DESC, "Enseignant"
    """).pl()

    covers = con.sql("""
        SELECT teacher_name AS "Enseignant absent",
               count(*) AS "Absences",
               sum(sessions) FILTER (WHERE status <> 'period_created') AS "Séances à couvrir",
               sum(covered) FILTER (WHERE status <> 'period_created') AS "Séances couvertes",
               round(100.0 * sum(covered) FILTER (WHERE status <> 'period_created')
                     / nullif(sum(sessions) FILTER (WHERE status <> 'period_created'), 0), 1)
                   AS "Taux de remplacement (%)",
               count(*) FILTER (WHERE status = 'period_created') AS "Périodes (vacataire)"
        FROM absences
        GROUP BY teacher_name
        ORDER BY "Enseignant absent"
    """).pl()
    return Stats(volumes=volumes, teachers=teachers, covers=covers)
