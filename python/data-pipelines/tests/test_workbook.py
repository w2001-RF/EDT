import polars as pl

from data_pipelines.checks import check
from data_pipelines.school import clean, key, number
from data_pipelines.workbook import empty_frames, frames_of, read_workbook, write_workbook


def test_round_trip_through_excel(tmp_path, demo):
    path = tmp_path / "ecole.xlsx"
    write_workbook(path, frames_of(demo))
    cleaned = clean(read_workbook(path))
    assert cleaned.issues == []
    d = cleaned.data
    assert [t.name for t in d.teachers] == ["M. Alami", "Mme Benani"]
    assert [s.room_kind.root for s in d.subjects] == ["classroom", "physics_lab"]
    assert len(d.lessons) == 4
    assert sorted(l.duration for l in d.lessons) == [1, 2, 2, 2]
    (c,) = d.constraints
    spec = c.spec.root
    assert (spec.day.root, spec.half_day.root, spec.strength.root.kind) == ("WED", "afternoon", "hard")
    assert check(d) == []


def test_blank_template_has_every_sheet(tmp_path):
    path = tmp_path / "vide.xlsx"
    write_workbook(path, empty_frames())
    frames = read_workbook(path)
    assert set(frames) == {"Matières", "Enseignants", "Salles", "Classes", "Leçons",
                           "Indisponibilités"}
    cleaned = clean(frames)
    assert cleaned.errors == []
    assert cleaned.data.lessons == []


def test_keys_and_numbers():
    assert key("  Mathématiques ") == key("mathematiques") == key("MATHÉMATIQUES")
    assert key("Mme  Benani") == key("mme benani")
    assert number("24 h") == 24 and number("24,0") == 24 and number("2") == 2
    assert number("deux") is None and number("") is None


def messy() -> dict[str, pl.DataFrame]:
    s = pl.String
    return {
        "Matières": pl.DataFrame({"Matière": [" Mathématiques", "Physique"],
                                  "Type de salle": ["salle de classe", "Labo de physique"]},
                                 schema={"Matière": s, "Type de salle": s}),
        "Enseignants": pl.DataFrame(
            {"Enseignant": ["M. Alami", "Mme Benani", "M. Chraibi", "m. alami"],
             "Matières": ["mathematiques", "Mathématiques; physique", "maths", "Physique"],
             "Plafond hebdo (h)": ["20 h", "18", "x", "10"]},
            schema={"Enseignant": s, "Matières": s, "Plafond hebdo (h)": s}),
        "Salles": pl.DataFrame({"Salle": ["S1", "Labo"], "Type": ["Salle", "labo physique"],
                                "Capacité": ["35", "30"]},
                               schema={"Salle": s, "Type": s, "Capacité": s}),
        "Classes": pl.DataFrame({"Classe": ["1AC-A", "1AC-A", ""], "Effectif": ["30", "30", ""]},
                                schema={"Classe": s, "Effectif": s}),
        "Leçons": pl.DataFrame(
            {"Classe": ["1ac-a", "1AC-A", "2AC"],
             "Matière": ["Mathematiques", "Physique", "Mathématiques"],
             "Enseignant": ["m. alami", "M. Alami", "Mme Benani"],
             "Séances par semaine": ["2", "1", "1"],
             "Durée (h)": ["2", "1", "2"]},
            schema={c: s for c in ("Classe", "Matière", "Enseignant", "Séances par semaine",
                                   "Durée (h)")}),
        "Notes": pl.DataFrame({"a": ["b"]}),
    }


def test_messy_sheet_is_cleaned_and_reported():
    cleaned = clean(messy())
    messages = [str(i) for i in cleaned.issues]
    # Spaces, accents and case are forgiven.
    assert [t.name for t in cleaned.data.teachers] == ["M. Alami", "Mme Benani", "M. Chraibi"]
    assert cleaned.data.teachers[1].subjects[1].root == 2
    assert cleaned.data.teachers[0].max_weekly_hours == 20
    # Exact duplicate: warning; second "M. Alami": error.
    assert any("Classes, ligne 3 : doublon de la ligne 2" in m for m in messages)
    assert any("Enseignants, ligne 5" in m and "existe déjà" in m for m in messages)
    # Unknown subject alias, unknown class, teacher without the subject.
    assert any("matière inconnue « maths »" in m for m in messages)
    assert any("Leçons, ligne 4" in m and "classe inconnu(e) « 2AC »" in m for m in messages)
    assert any("M. Alami n'enseigne pas Physique" in m for m in messages)
    assert any("Enseignants, ligne 4 : Plafond hebdo (h) : « x »" in m for m in messages)
    assert any("Notes" in m and "feuille inconnue" in m for m in messages)
    assert len(cleaned.data.lessons) == 2  # the valid math row, twice a week
    assert cleaned.errors


def test_checks_find_impossible_data(demo):
    data = demo.model_copy(deep=True)
    data.teachers[0].max_weekly_hours = 3  # 4 h of lessons
    data.rooms = [r for r in data.rooms if r.kind.root != "physics_lab"]
    data.classes[1].size = 50  # bigger than any classroom
    messages = [i.message for i in check(data)]
    assert "M. Alami : 4 h de cours pour un plafond de 3 h" in messages
    assert any("aucune salle de type « Labo de physique »" in m for m in messages)
    assert any("1AC-B (50 élèves)" in m for m in messages)
    assert all(i.level == "error" for i in check(data))


def test_checks_room_supply(demo):
    data = demo.model_copy(deep=True)
    messages = [i.message for i in check(data, open_slots=3)]
    # 6 h of classroom lessons in 1 room x 3 slots.
    assert "« Salle de classe » : 6 h demandées pour 3 h disponibles (1 salle(s))" in messages
    assert any("1AC-A : 5 h par semaine pour 3 créneaux ouverts" in m for m in messages)
