//! Problem instance and weekly solution.

use crate::constraint::{ConstraintSpec, RecordedConstraint};
use crate::entities::{Lesson, Room, SchoolClass, Subject, Teacher};
use crate::ids::{ClassId, LessonId, RoomId, SubjectId, TeacherId, VersionId};
use crate::time::{Slot, SlotGrid};
use serde::{Deserialize, Serialize};

/// Everything a backend needs to build a weekly timetable.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Instance {
    pub grid: Option<SlotGrid>,
    pub teachers: Vec<Teacher>,
    pub rooms: Vec<Room>,
    pub classes: Vec<SchoolClass>,
    pub subjects: Vec<Subject>,
    pub lessons: Vec<Lesson>,
    pub constraints: Vec<ConstraintSpec>,
}

impl Instance {
    pub fn grid(&self) -> SlotGrid {
        self.grid.clone().unwrap_or_else(SlotGrid::ecole_plus)
    }
    pub fn teacher(&self, id: TeacherId) -> Option<&Teacher> {
        self.teachers.iter().find(|t| t.id == id)
    }
    pub fn room(&self, id: RoomId) -> Option<&Room> {
        self.rooms.iter().find(|r| r.id == id)
    }
    pub fn class(&self, id: ClassId) -> Option<&SchoolClass> {
        self.classes.iter().find(|c| c.id == id)
    }
    pub fn subject(&self, id: SubjectId) -> Option<&Subject> {
        self.subjects.iter().find(|s| s.id == id)
    }
    pub fn lesson(&self, id: LessonId) -> Option<&Lesson> {
        self.lessons.iter().find(|l| l.id == id)
    }

    /// The same school with some lessons taught by another teacher (a
    /// period version covering a long absence).
    pub fn with_overrides(&self, overrides: &[TeacherOverride]) -> Instance {
        let mut out = self.clone();
        for o in overrides {
            if let Some(l) = out.lessons.iter_mut().find(|l| l.id == o.lesson) {
                l.teacher = o.teacher;
            }
        }
        out
    }

    /// Rooms that fit the lesson: right kind and enough seats.
    pub fn compatible_rooms(&self, lesson: &Lesson) -> Vec<&Room> {
        let (Some(subject), Some(class)) = (self.subject(lesson.subject), self.class(lesson.class))
        else {
            return Vec::new();
        };
        self.rooms
            .iter()
            .filter(|r| r.kind == subject.room_kind && r.capacity >= class.size)
            .collect()
    }
}

/// Where and when a lesson takes place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Placement {
    pub lesson: LessonId,
    pub start: Slot,
    pub room: RoomId,
    /// Pinned placements are kept as-is by re-solves.
    pub pinned: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Timetable {
    pub placements: Vec<Placement>,
}

/// A draft can still be edited (moves, pins); a validated version is frozen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum VersionStatus {
    Draft,
    Validated,
}

impl VersionStatus {
    pub fn code(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Validated => "validated",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "draft" => Some(Self::Draft),
            "validated" => Some(Self::Validated),
            _ => None,
        }
    }
}

/// Dates, inclusive, during which a period version replaces the base week
/// (e.g. a maternity leave covered by a temporary teacher).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Period {
    pub first: chrono::NaiveDate,
    pub last: chrono::NaiveDate,
}

impl Period {
    pub fn contains(&self, date: chrono::NaiveDate) -> bool {
        self.first <= date && date <= self.last
    }
}

/// In a period version, `lesson` is taught by `teacher` instead of the
/// lesson's usual teacher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TeacherOverride {
    pub lesson: LessonId,
    pub teacher: TeacherId,
}

/// What is recorded when a version is created.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NewVersion {
    pub label: String,
    pub backend: String,
    pub solve_ms: Option<u64>,
    pub soft_penalty: Option<u64>,
    /// Version this one was derived from (re-solve, long absence).
    pub parent: Option<VersionId>,
    /// Set for a period version; `None` for a base (whole-year) week.
    pub period: Option<Period>,
    pub overrides: Vec<TeacherOverride>,
}

/// Version metadata, without the placements.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct VersionInfo {
    pub id: VersionId,
    pub label: String,
    pub backend: String,
    pub status: VersionStatus,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub solve_ms: Option<u64>,
    pub soft_penalty: Option<u64>,
    pub parent: Option<VersionId>,
    pub period: Option<Period>,
}

/// A saved, dated solution. Every solve produces a new draft version; a
/// human validates it before it is published.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TimetableVersion {
    #[serde(flatten)]
    pub info: VersionInfo,
    pub timetable: Timetable,
    /// Lessons taught by another teacher in this version (period versions).
    pub overrides: Vec<TeacherOverride>,
}

/// The school's reference data, as imported from a spreadsheet: it
/// replaces teachers, rooms, classes, subjects, lessons and constraints.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SchoolData {
    pub teachers: Vec<Teacher>,
    pub rooms: Vec<Room>,
    pub classes: Vec<SchoolClass>,
    pub subjects: Vec<Subject>,
    pub lessons: Vec<Lesson>,
    #[serde(default)]
    pub constraints: Vec<RecordedConstraint>,
}

impl SchoolData {
    /// Every problem that would make the data unusable, in French (shown
    /// as is to the person importing the file). Empty when the data is fine.
    pub fn problems(&self) -> Vec<String> {
        use std::collections::HashSet;
        let mut out = Vec::new();
        fn dupes<T: Copy + Eq + std::hash::Hash + std::fmt::Display>(
            ids: impl Iterator<Item = T>,
            what: &str,
            out: &mut Vec<String>,
        ) -> HashSet<T> {
            let mut seen = HashSet::new();
            for id in ids {
                if !seen.insert(id) {
                    out.push(format!("{what} en double : {id}"));
                }
            }
            seen
        }
        let teachers = dupes(self.teachers.iter().map(|t| t.id), "enseignant", &mut out);
        dupes(self.rooms.iter().map(|r| r.id), "salle", &mut out);
        let classes = dupes(self.classes.iter().map(|c| c.id), "classe", &mut out);
        let subjects = dupes(self.subjects.iter().map(|s| s.id), "matière", &mut out);
        dupes(self.lessons.iter().map(|l| l.id), "leçon", &mut out);

        for t in &self.teachers {
            if t.name.trim().is_empty() {
                out.push(format!("{} : nom vide", t.id));
            }
            for s in &t.subjects {
                if !subjects.contains(s) {
                    out.push(format!("{} ({}) : matière inconnue {s}", t.id, t.name));
                }
            }
        }
        for c in &self.classes {
            if c.size == 0 {
                out.push(format!("classe {} : effectif nul", c.code));
            }
        }
        for l in &self.lessons {
            let teacher = self.teachers.iter().find(|t| t.id == l.teacher);
            if !classes.contains(&l.class) {
                out.push(format!("{} : classe inconnue {}", l.id, l.class));
            }
            if !subjects.contains(&l.subject) {
                out.push(format!("{} : matière inconnue {}", l.id, l.subject));
            }
            match teacher {
                None => out.push(format!("{} : enseignant inconnu {}", l.id, l.teacher)),
                Some(t) if !t.is_qualified(l.subject) => out.push(format!(
                    "{} : {} n'est pas qualifié(e) pour {}",
                    l.id, t.name, l.subject
                )),
                Some(_) => {}
            }
            if l.duration == 0 {
                out.push(format!("{} : durée nulle", l.id));
            }
        }
        for (i, c) in self.constraints.iter().enumerate() {
            let n = i + 1;
            match &c.spec {
                ConstraintSpec::TeacherUnavailable { teacher, .. }
                | ConstraintSpec::TeacherMaxGaps { teacher, .. } => {
                    if !teachers.contains(teacher) {
                        out.push(format!("contrainte {n} : enseignant inconnu {teacher}"));
                    }
                }
                ConstraintSpec::SubjectInMorning { subject, .. } => {
                    if !subjects.contains(subject) {
                        out.push(format!("contrainte {n} : matière inconnue {subject}"));
                    }
                }
                ConstraintSpec::MaxDailyHours { class, subject, .. } => {
                    if !classes.contains(class) {
                        out.push(format!("contrainte {n} : classe inconnue {class}"));
                    }
                    if !subjects.contains(subject) {
                        out.push(format!("contrainte {n} : matière inconnue {subject}"));
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::RoomKind;

    fn data() -> SchoolData {
        SchoolData {
            teachers: vec![Teacher {
                id: TeacherId(1),
                name: "M. Alami".into(),
                subjects: vec![SubjectId(1)],
                max_weekly_hours: 24,
            }],
            rooms: vec![Room {
                id: RoomId(1),
                name: "Salle 101".into(),
                kind: RoomKind::Classroom,
                capacity: 36,
            }],
            classes: vec![SchoolClass {
                id: ClassId(1),
                code: "1AC-A".into(),
                size: 32,
            }],
            subjects: vec![Subject {
                id: SubjectId(1),
                name: "Mathématiques".into(),
                room_kind: RoomKind::Classroom,
            }],
            lessons: vec![Lesson {
                id: LessonId(1),
                class: ClassId(1),
                subject: SubjectId(1),
                teacher: TeacherId(1),
                duration: 1,
            }],
            constraints: vec![],
        }
    }

    #[test]
    fn clean_data_has_no_problem() {
        assert_eq!(data().problems(), Vec::<String>::new());
    }

    #[test]
    fn broken_references_are_reported() {
        let mut d = data();
        d.lessons.push(Lesson {
            id: LessonId(1),
            class: ClassId(9),
            subject: SubjectId(2),
            teacher: TeacherId(1),
            duration: 0,
        });
        let problems = d.problems().join(
            "
",
        );
        for expected in [
            "leçon en double",
            "classe inconnue",
            "matière inconnue",
            "pas qualifié",
            "durée nulle",
        ] {
            assert!(
                problems.contains(expected),
                "{expected} missing in {problems}"
            );
        }
    }
}
