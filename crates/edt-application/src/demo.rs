//! Demo data modelled on the École Plus mock-ups (middle school, 5 classes).
//! Names, sizes and hours are EXAMPLES, to be replaced by the school's data.

use crate::{AppResult, SchoolStore};
use edt_domain::*;

/// (subject id, name, room kind, weekly sessions, session length in hours)
const SUBJECTS: &[(u32, &str, RoomKind, u8, u8)] = &[
    (1, "Mathématiques", RoomKind::Classroom, 5, 1),
    (2, "Arabe", RoomKind::Classroom, 5, 1),
    (3, "Français", RoomKind::Classroom, 5, 1),
    (4, "Anglais", RoomKind::Classroom, 2, 1),
    (5, "Physique-chimie", RoomKind::PhysicsLab, 2, 1),
    (6, "SVT", RoomKind::ScienceLab, 2, 1),
    (7, "Histoire-géographie", RoomKind::Classroom, 2, 1),
    (8, "Éducation islamique", RoomKind::Classroom, 2, 1),
    (9, "EPS", RoomKind::SportsField, 1, 2),
    (10, "Informatique", RoomKind::ComputerRoom, 1, 1),
];

/// (teacher id, name, subject id, classes taught)
const TEACHERS: &[(u32, &str, u32, &[u32])] = &[
    (1, "M. Alami", 1, &[1, 2, 3]),
    (2, "Mme Zahraoui", 1, &[4, 5]),
    (3, "Mme Chraibi", 2, &[1, 2, 3]),
    (4, "M. Idrissi", 2, &[4, 5]),
    (5, "M. Tazi", 3, &[1, 2, 3]),
    (6, "Mme Lahlou", 3, &[4, 5]),
    (7, "Mme El Fassi", 4, &[1, 2, 3, 4, 5]),
    (8, "Mme Benani", 5, &[1, 2, 3, 4, 5]),
    (9, "M. Ouazzani", 6, &[1, 2, 3, 4, 5]),
    (10, "M. Kettani", 7, &[1, 2, 3, 4, 5]),
    (11, "M. Berrada", 8, &[1, 2, 3, 4, 5]),
    (12, "M. Amrani", 9, &[1, 2, 3, 4, 5]),
    (13, "Mme Sqalli", 10, &[1, 2, 3, 4, 5]),
];

pub fn classes() -> Vec<SchoolClass> {
    [
        (1, "1AC-A", 32),
        (2, "1AC-B", 30),
        (3, "2AC-A", 34),
        (4, "2AC-B", 31),
        (5, "3AC-A", 29),
    ]
    .into_iter()
    .map(|(id, code, size)| SchoolClass {
        id: ClassId(id),
        code: code.into(),
        size,
    })
    .collect()
}

pub fn rooms() -> Vec<Room> {
    let mut rooms: Vec<Room> = (1..=6)
        .map(|i| Room {
            id: RoomId(i),
            name: format!("Salle 10{i}"),
            kind: RoomKind::Classroom,
            capacity: 36,
        })
        .collect();
    rooms.extend([
        Room {
            id: RoomId(7),
            name: "Labo physique".into(),
            kind: RoomKind::PhysicsLab,
            capacity: 36,
        },
        Room {
            id: RoomId(8),
            name: "Labo SVT".into(),
            kind: RoomKind::ScienceLab,
            capacity: 36,
        },
        Room {
            id: RoomId(9),
            name: "Salle informatique".into(),
            kind: RoomKind::ComputerRoom,
            capacity: 36,
        },
        Room {
            id: RoomId(10),
            name: "Terrain de sport".into(),
            kind: RoomKind::SportsField,
            capacity: 80,
        },
    ]);
    rooms
}

pub fn subjects() -> Vec<Subject> {
    SUBJECTS
        .iter()
        .map(|&(id, name, room_kind, _, _)| Subject {
            id: SubjectId(id),
            name: name.into(),
            room_kind,
        })
        .collect()
}

pub fn teachers() -> Vec<Teacher> {
    TEACHERS
        .iter()
        .map(|&(id, name, subject, _)| Teacher {
            id: TeacherId(id),
            name: name.into(),
            subjects: vec![SubjectId(subject)],
            max_weekly_hours: 44,
        })
        .collect()
}

pub fn lessons() -> Vec<Lesson> {
    let mut out = Vec::new();
    for &(teacher, _, subject, classes) in TEACHERS {
        let &(_, _, _, sessions, duration) =
            SUBJECTS.iter().find(|s| s.0 == subject).expect("subject");
        for &class in classes {
            for _ in 0..sessions {
                out.push(Lesson {
                    id: LessonId(out.len() as u32 + 1),
                    class: ClassId(class),
                    subject: SubjectId(subject),
                    teacher: TeacherId(teacher),
                    duration,
                });
            }
        }
    }
    out
}

pub fn constraints() -> Vec<RecordedConstraint> {
    vec![RecordedConstraint {
        spec: ConstraintSpec::TeacherUnavailable {
            teacher: TeacherId(5),
            day: Weekday::Mon,
            half_day: Some(HalfDay::Morning),
            strength: Strength::Hard,
        },
        source_text: Some("M. Tazi n'est pas disponible le lundi matin".into()),
        from_ai: false,
    }]
}

pub fn instance() -> Instance {
    Instance {
        grid: None,
        teachers: teachers(),
        rooms: rooms(),
        classes: classes(),
        subjects: subjects(),
        lessons: lessons(),
        constraints: constraints().into_iter().map(|c| c.spec).collect(),
    }
}

/// Writes the demo data into an (empty, migrated) store.
pub async fn seed<S: SchoolStore>(store: &S) -> AppResult<()> {
    for s in subjects() {
        store.save_subject(&s).await?;
    }
    for t in teachers() {
        store.save_teacher(&t).await?;
    }
    for r in rooms() {
        store.save_room(&r).await?;
    }
    for c in classes() {
        store.save_class(&c).await?;
    }
    store.save_lessons(&lessons()).await?;
    for c in constraints() {
        store.add_constraint(&c).await?;
    }
    store
        .save_calendar(&edt_calendar::presets::ecole_plus_2026_2027())
        .await?;
    for a in absences() {
        store.add_absence(&a).await?;
    }
    Ok(())
}

/// The three absences of the mock-up (dates are examples).
pub fn absences() -> Vec<NewAbsence> {
    let d = |y, m, day| chrono::NaiveDate::from_ymd_opt(y, m, day).expect("valid demo date");
    vec![
        NewAbsence {
            teacher: TeacherId(5), // M. Tazi
            first: d(2026, 9, 14),
            last: d(2026, 9, 15),
            reason: Some("Événement familial".into()),
            instructions: Some(
                "Continuer le chapitre 3 (pages 42-45). Exercices 1 à 4 à rendre.".into(),
            ),
        },
        NewAbsence {
            teacher: TeacherId(3), // Mme Chraibi, 14 weeks
            first: d(2026, 11, 2),
            last: d(2027, 2, 7),
            reason: Some("Congé de maternité".into()),
            instructions: None,
        },
        NewAbsence {
            teacher: TeacherId(1), // M. Alami
            first: d(2026, 9, 17),
            last: d(2026, 9, 17),
            reason: Some("Formation".into()),
            instructions: None,
        },
    ]
}
