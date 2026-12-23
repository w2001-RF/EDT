import json

import httpx

from data_pipelines import cli
from data_pipelines.api import Api
from data_pipelines.stats import compute
from data_pipelines.workbook import frames_of, write_workbook

from .conftest import DEMO

INSTANCE = {k: DEMO[k] for k in ("teachers", "rooms", "classes", "subjects", "lessons")}
ANNUAL = {
    "version": 1, "period_versions": [], "sessions": 100, "teaching_days": 150,
    "lines": [
        {"class": 1, "subject": 1, "target_minutes": 6000, "nominal_minutes": 7000,
         "planned_minutes": 5400, "lost_holidays": 600, "lost_provisional": 0,
         "lost_exceptional": 0, "lost_ramadan": 600, "lost_absences": 400},
        {"class": 1, "subject": 2, "target_minutes": 1200, "nominal_minutes": 1200,
         "planned_minutes": 1200, "lost_holidays": 0, "lost_provisional": 0,
         "lost_exceptional": 0, "lost_ramadan": 0, "lost_absences": 0},
    ],
}
ABSENCES = [
    {"id": 1, "teacher": 1, "teacher_name": "M. Alami", "first": "2026-11-02",
     "last": "2026-11-03", "status": "covered", "reason": "raison familiale", "sessions": 4,
     "covered": 3, "suggest_period": False},
    {"id": 2, "teacher": 2, "teacher_name": "Mme Benani", "first": "2026-11-02",
     "last": "2026-12-20", "status": "period_created", "reason": None, "sessions": 60,
     "covered": 0, "suggest_period": True},
]


def fake_api(seen: list[httpx.Request]) -> httpx.Client:
    def handler(request: httpx.Request) -> httpx.Response:
        seen.append(request)
        path = request.url.path
        if path == "/api/instance/import":
            body = json.loads(request.content)
            if request.url.params.get("replace") != "true":
                return httpx.Response(409, json={"error": "versions validées"})
            return httpx.Response(200, json={
                "teachers": len(body["teachers"]), "rooms": len(body["rooms"]),
                "classes": len(body["classes"]), "subjects": len(body["subjects"]),
                "lessons": len(body["lessons"]), "constraints": len(body["constraints"]),
                "versions_removed": 2, "absences_removed": 1})
        if path == "/api/instance":
            return httpx.Response(200, json=INSTANCE)
        if path == "/api/constraints":
            return httpx.Response(200, json=[{"id": 1, **DEMO["constraints"][0]}])
        if path == "/api/calendar/annual":
            return httpx.Response(200, json=ANNUAL)
        if path == "/api/absences":
            return httpx.Response(200, json=ABSENCES)
        return httpx.Response(404, json={"error": "introuvable"})

    return httpx.Client(base_url="http://edt", transport=httpx.MockTransport(handler))


def use_fake(monkeypatch, seen):
    monkeypatch.setattr(cli, "Api", lambda url: Api(url, client=fake_api(seen)))


def test_import_posts_the_cleaned_data(tmp_path, demo, monkeypatch, capsys):
    path = tmp_path / "ecole.xlsx"
    write_workbook(path, frames_of(demo))
    seen: list[httpx.Request] = []
    use_fake(monkeypatch, seen)

    assert cli.main(["import", str(path), "--api", "http://edt"]) == 2
    assert "409 versions validées" in capsys.readouterr().err

    assert cli.main(["import", str(path), "--api", "http://edt", "--replace"]) == 0
    out = capsys.readouterr().out
    assert "Aucune erreur." in out and "2 version(s) et 1 absence(s)" in out
    body = json.loads(seen[-1].content)
    assert len(body["lessons"]) == 4 and body["constraints"][0]["spec"]["day"] == "WED"


def test_import_refuses_a_file_with_errors(tmp_path, demo, monkeypatch, capsys):
    data = demo.model_copy(deep=True)
    data.teachers[0].max_weekly_hours = 1
    path = tmp_path / "ecole.xlsx"
    write_workbook(path, frames_of(data))
    seen: list[httpx.Request] = []
    use_fake(monkeypatch, seen)
    assert cli.main(["import", str(path), "--api", "http://edt", "--replace"]) == 1
    assert seen == []
    assert "import impossible" in capsys.readouterr().out


def test_template_exports_the_current_school(tmp_path, monkeypatch):
    seen: list[httpx.Request] = []
    use_fake(monkeypatch, seen)
    path = tmp_path / "export.xlsx"
    assert cli.main(["template", str(path), "--api", "http://edt"]) == 0
    assert cli.main(["check", str(path)]) == 0


def test_check_writes_the_cleaned_school_as_json(tmp_path, demo):
    path = tmp_path / "ecole.xlsx"
    write_workbook(path, frames_of(demo))
    out = tmp_path / "ecole.json"
    assert cli.main(["check", str(path), "--json", str(out)]) == 0
    body = json.loads(out.read_text(encoding="utf-8"))
    assert len(body["lessons"]) == 4 and body["constraints"][0]["spec"]["day"] == "WED"

    data = demo.model_copy(deep=True)
    data.teachers[0].max_weekly_hours = 1
    write_workbook(path, frames_of(data))
    out.unlink()
    assert cli.main(["check", str(path), "--json", str(out)]) == 1
    assert not out.exists(), "nothing written when the file has errors"


def test_check_missing_file(tmp_path, capsys):
    assert cli.main(["check", str(tmp_path / "absent.xlsx")]) == 2


def test_stats(tmp_path, monkeypatch, capsys):
    s = compute(INSTANCE, ANNUAL, ABSENCES)
    maths = s.volumes.row(0, named=True)
    assert maths["Matière"] == "Mathématiques"
    assert maths["Taux (%)"] == 90.0 and maths["Écart (h)"] == -10.0
    alami = s.teachers.filter(s.teachers["Enseignant"] == "M. Alami").row(0, named=True)
    assert alami["Heures / semaine"] == 4 and alami["Charge (%)"] == 20.0
    covers = {r["Enseignant absent"]: r for r in s.covers.iter_rows(named=True)}
    assert covers["M. Alami"]["Taux de remplacement (%)"] == 75.0
    assert covers["Mme Benani"]["Périodes (vacataire)"] == 1
    assert not any("raison" in c.lower() for c in s.covers.columns)

    seen: list[httpx.Request] = []
    use_fake(monkeypatch, seen)
    assert cli.main(["stats", "--api", "http://edt", "--out", str(tmp_path / "out")]) == 0
    out = capsys.readouterr().out
    assert "familiale" not in out
    assert (tmp_path / "out" / "volumes.csv").read_text(encoding="utf8").startswith("Matière;")
