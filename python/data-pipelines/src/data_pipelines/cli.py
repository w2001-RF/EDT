"""`edt-data`: the school's spreadsheet in and out of the engine.

    edt-data template ecole.xlsx [--api URL]     blank workbook, or the current school
    edt-data check ecole.xlsx [--json OUT]       cleaning + consistency report
                                                 (--json: the cleaned school, for the desktop app)
    edt-data import ecole.xlsx --api URL [--replace]
    edt-data stats --api URL [--out DIR]         volumes, loads, covers (CSV with --out)
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

import polars as pl

from .api import Api, ApiError
from .checks import check
from .school import Cleaned, clean
from .stats import compute
from .workbook import empty_frames, frames_of, read_workbook, write_workbook

DEFAULT_API = "http://127.0.0.1:8080"


def load(path: Path) -> Cleaned:
    cleaned = clean(read_workbook(path))
    if not cleaned.errors:
        cleaned.issues.extend(check(cleaned.data))
    return cleaned


def report(cleaned: Cleaned, out=None) -> None:
    out = out or sys.stdout
    d = cleaned.data
    print(
        f"{len(d.teachers)} enseignant(s), {len(d.subjects)} matière(s), {len(d.rooms)} salle(s), "
        f"{len(d.classes)} classe(s), {len(d.lessons)} séance(s) par semaine, "
        f"{len(d.constraints or [])} indisponibilité(s)",
        file=out,
    )
    for issue in cleaned.issues:
        print(f"  {issue}", file=out)
    errors = len(cleaned.errors)
    print("Aucune erreur." if not errors else f"{errors} erreur(s) : import impossible.", file=out)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="edt-data", description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("template", help="classeur vide, ou l'école actuelle avec --api")
    p.add_argument("file", type=Path)
    p.add_argument("--api", help="URL de l'API pour exporter l'école actuelle")
    p = sub.add_parser("check", help="nettoie et contrôle un classeur")
    p.add_argument("file", type=Path)
    p.add_argument("--json", type=Path, dest="json_out",
                   help="écrire l'école nettoyée en JSON (si aucune erreur)")
    p = sub.add_parser("import", help="contrôle puis remplace l'école dans le moteur")
    p.add_argument("file", type=Path)
    p.add_argument("--api", default=DEFAULT_API)
    p.add_argument("--replace", action="store_true",
                   help="supprimer aussi les versions validées")
    p = sub.add_parser("stats", help="volumes dispensés, charges, remplacements")
    p.add_argument("--api", default=DEFAULT_API)
    p.add_argument("--out", type=Path, help="dossier où écrire les CSV")
    args = parser.parse_args(argv)
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):  # French text on Windows pipes
            stream.reconfigure(encoding="utf-8")

    pl.Config.set_tbl_rows(100)
    pl.Config.set_tbl_cols(12)
    pl.Config.set_tbl_hide_dataframe_shape(True)
    pl.Config.set_tbl_hide_column_data_types(True)
    pl.Config.set_tbl_width_chars(160)
    pl.Config.set_fmt_str_lengths(40)
    try:
        if args.command == "template":
            frames = frames_of(Api(args.api).school_data()) if args.api else empty_frames()
            write_workbook(args.file, frames)
            print(f"Classeur écrit : {args.file}")
            return 0
        if args.command == "check":
            cleaned = load(args.file)
            report(cleaned)
            if cleaned.errors:
                return 1
            if args.json_out:
                args.json_out.write_text(
                    cleaned.data.model_dump_json(by_alias=True), encoding="utf-8")
            return 0
        if args.command == "import":
            cleaned = load(args.file)
            report(cleaned)
            if cleaned.errors:
                return 1
            done = Api(args.api).import_school(cleaned.data, replace=args.replace)
            print(
                f"Importé : {done.teachers} enseignant(s), {done.lessons} séance(s) ; "
                f"{done.versions_removed} version(s) et {done.absences_removed} absence(s) "
                "supprimée(s). Relancez la génération de la semaine type."
            )
            return 0
        if args.command == "stats":
            api = Api(args.api)
            stats = compute(api.get("/api/instance"), api.get("/api/calendar/annual"),
                            api.get("/api/absences"))
            for title, frame, name in (
                ("Volumes annuels par matière", stats.volumes, "volumes"),
                ("Charge des enseignants", stats.teachers, "charges"),
                ("Remplacements", stats.covers, "remplacements"),
            ):
                print(f"\n{title}\n{frame}")
                if args.out:
                    args.out.mkdir(parents=True, exist_ok=True)
                    frame.write_csv(args.out / f"{name}.csv", separator=";")
            return 0
    except ApiError as e:
        print(f"Erreur de l'API : {e}", file=sys.stderr)
        return 2
    except FileNotFoundError as e:
        print(f"Fichier introuvable : {e.filename}", file=sys.stderr)
        return 2
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
