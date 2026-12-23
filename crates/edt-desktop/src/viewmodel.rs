//! ViewModel of the main window: plain Rust state and derived views, no
//! Slint type, so it is tested without opening a window. `ui.rs` copies
//! these views into the Slint properties.

use crate::service::{Mode, ServiceError, ServiceResult, Snapshot, SolveSummary};
use crate::texts::{Lang, Texts};
use edt_application::school::ImportReport;
use edt_domain::{ClassId, Instance, Placement, RoomId, SchoolData, Slot, TeacherId, Weekday};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    Teacher(TeacherId),
    Class(ClassId),
    Room(RoomId),
}

impl Selection {
    /// Key used by the view (`t:3`, `c:1`, `r:2`).
    pub fn key(self) -> String {
        match self {
            Selection::Teacher(id) => format!("t:{}", id.0),
            Selection::Class(id) => format!("c:{}", id.0),
            Selection::Room(id) => format!("r:{}", id.0),
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        let (kind, id) = key.split_once(':')?;
        let id: u32 = id.parse().ok()?;
        match kind {
            "t" => Some(Selection::Teacher(TeacherId(id))),
            "c" => Some(Selection::Class(ClassId(id))),
            "r" => Some(Selection::Room(RoomId(id))),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Busy {
    Load,
    Solve,
    Import,
    Export,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub error: bool,
    /// The notice offers "Remplacer quand même" (import over validated versions).
    pub can_replace: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarItem {
    pub key: String,
    pub label: String,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarSection {
    pub title: String,
    pub items: Vec<SidebarItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellState {
    Free,
    Busy,
    /// Not taught (Wednesday and Saturday afternoons).
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub text: String,
    pub state: CellState,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WeekView {
    pub title: String,
    /// "22 h / 44 h · 2 trous" for a teacher.
    pub summary: String,
    pub days: Vec<String>,
    pub times: Vec<String>,
    /// One row per hour of the day, one cell per day.
    pub rows: Vec<Vec<Cell>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolvePanel {
    pub violations: String,
    pub ok: bool,
    pub lines: Vec<String>,
}

pub struct DesktopViewModel {
    pub lang: Lang,
    pub mode: Mode,
    /// SQLite file or server URL.
    pub location: String,
    pub solver: String,
    pub online: bool,
    pub busy: Option<Busy>,
    pub notice: Option<Notice>,
    snapshot: Option<Snapshot>,
    last_solve: Option<SolveSummary>,
    selection: Option<Selection>,
    pending_import: Option<SchoolData>,
    cores: Option<usize>,
}

impl DesktopViewModel {
    pub fn new(lang: Lang, mode: Mode) -> Self {
        Self {
            lang,
            mode,
            location: String::new(),
            solver: String::new(),
            online: mode == Mode::Standalone,
            busy: None,
            notice: None,
            snapshot: None,
            last_solve: None,
            selection: None,
            pending_import: None,
            cores: std::thread::available_parallelism().ok().map(|n| n.get()),
        }
    }

    pub fn t(&self) -> &'static Texts {
        self.lang.texts()
    }

    pub fn instance(&self) -> Option<&Instance> {
        self.snapshot.as_ref().map(|s| &s.instance)
    }

    pub fn selection(&self) -> Option<Selection> {
        self.selection
    }

    // ------------------------------------------------------------ commands

    /// The active service changed (start-up or mode switch).
    pub fn service_changed(&mut self, mode: Mode, location: String, solver: String) {
        self.mode = mode;
        self.location = location;
        self.solver = solver;
        self.snapshot = None;
        self.last_solve = None;
        self.pending_import = None;
        self.notice = None;
        self.online = mode == Mode::Standalone;
    }

    pub fn loaded(&mut self, result: ServiceResult<Snapshot>) {
        self.busy = None;
        match result {
            Ok(snapshot) => {
                self.online = true;
                self.snapshot = Some(snapshot);
                self.keep_or_pick_selection();
                if self.instance().is_some_and(|i| i.teachers.is_empty()) {
                    self.info(self.t().empty.to_owned());
                }
            }
            Err(e) => self.fail(e),
        }
    }

    pub fn solved(&mut self, result: ServiceResult<SolveSummary>) {
        self.busy = None;
        match result {
            Ok(summary) => {
                self.info(self.lang.solved(&summary.label, summary.placed));
                self.last_solve = Some(summary);
            }
            Err(e) => self.fail(e),
        }
    }

    /// Result of an import of `data`. When validated versions would be lost,
    /// `data` is kept so the user can confirm with "Remplacer quand même".
    pub fn imported(&mut self, data: SchoolData, result: ServiceResult<ImportReport>) {
        self.busy = None;
        match result {
            Ok(report) => {
                self.pending_import = None;
                self.last_solve = None;
                self.info(self.lang.imported(report.teachers, report.lessons));
            }
            Err(ServiceError::NeedsReplace(detail)) => {
                self.notice = Some(Notice {
                    text: self.lang.needs_replace(&detail),
                    error: true,
                    can_replace: true,
                });
                self.pending_import = Some(data);
            }
            Err(e) => self.fail(e),
        }
    }

    /// The import waiting for "Remplacer quand même", if any.
    pub fn take_pending_import(&mut self) -> Option<SchoolData> {
        self.notice = None;
        self.pending_import.take()
    }

    pub fn exported(&mut self, result: Result<String, String>) {
        self.busy = None;
        match result {
            Ok(path) => self.info(self.lang.exported(&path)),
            Err(e) => self.fail(ServiceError::Failed(e)),
        }
    }

    pub fn select(&mut self, key: &str) {
        if let Some(s) = Selection::parse(key).filter(|s| self.exists(*s)) {
            self.selection = Some(s);
        }
    }

    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
    }

    pub fn dismiss(&mut self) {
        self.notice = None;
        self.pending_import = None;
    }

    pub fn fail(&mut self, e: ServiceError) {
        self.busy = None;
        let text = match &e {
            ServiceError::Offline(detail) => {
                self.online = false;
                self.lang.offline_error(detail)
            }
            ServiceError::NeedsReplace(detail) | ServiceError::Failed(detail) => {
                self.lang.failed(detail)
            }
        };
        self.notice = Some(Notice {
            text,
            error: true,
            can_replace: false,
        });
    }

    fn info(&mut self, text: String) {
        self.notice = Some(Notice {
            text,
            error: false,
            can_replace: false,
        });
    }

    fn exists(&self, s: Selection) -> bool {
        let Some(i) = self.instance() else {
            return false;
        };
        match s {
            Selection::Teacher(id) => i.teacher(id).is_some(),
            Selection::Class(id) => i.class(id).is_some(),
            Selection::Room(id) => i.room(id).is_some(),
        }
    }

    fn keep_or_pick_selection(&mut self) {
        if self.selection.is_some_and(|s| self.exists(s)) {
            return;
        }
        self.selection = self
            .instance()
            .and_then(|i| i.teachers.first())
            .map(|t| Selection::Teacher(t.id));
    }

    // --------------------------------------------------------------- views

    pub fn sidebar(&self) -> Vec<SidebarSection> {
        let Some(i) = self.instance() else {
            return Vec::new();
        };
        let t = self.t();
        let item = |s: Selection, label: String| SidebarItem {
            key: s.key(),
            label,
            selected: self.selection == Some(s),
        };
        let mut teachers: Vec<_> = i
            .teachers
            .iter()
            .map(|x| {
                let subject = x
                    .subjects
                    .first()
                    .and_then(|s| i.subject(*s))
                    .map(|s| format!(" · {}", s.name))
                    .unwrap_or_default();
                item(Selection::Teacher(x.id), format!("{}{subject}", x.name))
            })
            .collect();
        teachers.sort_by(|a, b| a.label.cmp(&b.label));
        vec![
            SidebarSection {
                title: t.teachers.into(),
                items: teachers,
            },
            SidebarSection {
                title: t.classes.into(),
                items: i
                    .classes
                    .iter()
                    .map(|c| {
                        item(
                            Selection::Class(c.id),
                            format!("{} · {}", c.code, self.lang.students(c.size)),
                        )
                    })
                    .collect(),
            },
            SidebarSection {
                title: t.rooms.into(),
                items: i
                    .rooms
                    .iter()
                    .map(|r| {
                        item(
                            Selection::Room(r.id),
                            format!("{} · {}", r.name, self.lang.places(r.capacity)),
                        )
                    })
                    .collect(),
            },
        ]
    }

    /// Week of the selected teacher, class or room.
    pub fn week(&self) -> WeekView {
        self.week_in(self.lang)
    }

    /// The week in `lang` (the PDF export is always in French).
    pub fn week_in(&self, lang: Lang) -> WeekView {
        let (Some(snapshot), Some(selection)) = (&self.snapshot, self.selection) else {
            return WeekView::default();
        };
        // A period version may hand lessons to a substitute teacher.
        let instance = match &snapshot.version {
            Some(v) => snapshot.instance.with_overrides(&v.overrides),
            None => snapshot.instance.clone(),
        };
        let grid = instance.grid();
        let placements: &[Placement] = snapshot
            .version
            .as_ref()
            .map_or(&[], |v| &v.timetable.placements);

        // Placements of the selection, with the text of their cells.
        let mine: Vec<(&Placement, u8, String)> = placements
            .iter()
            .filter_map(|p| {
                let l = instance.lesson(p.lesson)?;
                let class = instance.class(l.class).map_or("?", |c| c.code.as_str());
                let subject = instance.subject(l.subject).map_or("?", |s| s.name.as_str());
                let room = instance.room(p.room).map_or("?", |r| r.name.as_str());
                let text = match selection {
                    Selection::Teacher(id) if l.teacher == id => format!("{class} · {room}"),
                    Selection::Class(id) if l.class == id => format!("{subject} · {room}"),
                    Selection::Room(id) if p.room == id => format!("{class} · {subject}"),
                    _ => return None,
                };
                Some((p, l.duration, text))
            })
            .collect();
        let covering = |slot: Slot| {
            mine.iter().filter(move |(p, len, _)| {
                p.start.day == slot.day
                    && p.start.index <= slot.index
                    && slot.index < p.start.index + len
            })
        };

        let rows = (0..grid.slots_per_day())
            .map(|index| {
                Weekday::ALL
                    .iter()
                    .map(|&day| {
                        let slot = Slot::new(day, index);
                        let texts: Vec<&str> = covering(slot).map(|(_, _, t)| t.as_str()).collect();
                        let state = if !texts.is_empty() {
                            CellState::Busy
                        } else if grid.is_open(slot) {
                            CellState::Free
                        } else {
                            CellState::Closed
                        };
                        Cell {
                            text: texts.join(" / "),
                            state,
                        }
                    })
                    .collect()
            })
            .collect();
        let hours: u32 = mine.iter().map(|(_, len, _)| u32::from(*len)).sum();

        let (name, summary) = match selection {
            Selection::Teacher(id) => {
                let t = instance.teacher(id);
                let busy: Vec<Slot> = grid
                    .open_slots()
                    .filter(|s| covering(*s).next().is_some())
                    .collect();
                (
                    t.map_or(String::new(), |t| t.name.clone()),
                    format!(
                        "{} / {} · {}",
                        lang.hours(hours),
                        lang.hours(t.map_or(0, |t| u32::from(t.max_weekly_hours))),
                        lang.gaps(gaps(&grid, &busy))
                    ),
                )
            }
            Selection::Class(id) => {
                let c = instance.class(id);
                (
                    c.map_or(String::new(), |c| c.code.clone()),
                    format!(
                        "{} · {}",
                        lang.hours(hours),
                        lang.students(c.map_or(0, |c| c.size))
                    ),
                )
            }
            Selection::Room(id) => {
                let r = instance.room(id);
                (
                    r.map_or(String::new(), |r| r.name.clone()),
                    format!(
                        "{} · {}",
                        lang.occupied(hours),
                        lang.places(r.map_or(0, |r| r.capacity))
                    ),
                )
            }
        };
        WeekView {
            title: lang.week_title(&name),
            summary,
            days: lang.texts().days.iter().map(|d| (*d).to_owned()).collect(),
            times: (0..grid.slots_per_day())
                .filter_map(|i| grid.start_label(Slot::new(Weekday::Mon, i)))
                .collect(),
            rows,
        }
    }

    /// Right column: the last solve, or the latest version when none ran
    /// in this session.
    pub fn solve_panel(&self) -> Option<SolvePanel> {
        let local = self.mode == Mode::Standalone;
        let cores = if local { self.cores } else { None };
        if let Some(s) = &self.last_solve {
            return Some(SolvePanel {
                violations: self.lang.violations(s.violations),
                ok: s.violations == 0,
                lines: vec![
                    self.lang.duration(s.elapsed_ms, cores),
                    self.lang.version(&s.label, local),
                ],
            });
        }
        let snapshot = self.snapshot.as_ref()?;
        let v = snapshot.version.as_ref()?;
        let mut lines = Vec::new();
        if let Some(ms) = v.info.solve_ms {
            lines.push(self.lang.duration(ms, None));
        }
        lines.push(self.lang.version(&v.info.label, local));
        Some(SolvePanel {
            violations: self.lang.violations(snapshot.violations),
            ok: snapshot.violations == 0,
            lines,
        })
    }

    /// Text under the week when there is nothing to show.
    /// Label of the version shown, for the PDF footer.
    pub fn version_label(&self) -> Option<&str> {
        let v = self.snapshot.as_ref()?.version.as_ref()?;
        Some(v.info.label.as_str())
    }

    pub fn placeholder(&self) -> Option<&'static str> {
        let t = self.t();
        match &self.snapshot {
            None if self.busy == Some(Busy::Load) => Some(t.loading),
            None => None,
            Some(s) if s.instance.teachers.is_empty() => Some(t.empty),
            Some(s) if s.version.is_none() => Some(t.no_version),
            Some(_) => None,
        }
    }

    pub fn solve_label(&self) -> &'static str {
        let t = self.t();
        match (self.busy, self.mode) {
            (Some(Busy::Solve), _) => t.solving,
            (_, Mode::Standalone) => t.solve_local,
            (_, Mode::Connected) => t.solve_server,
        }
    }

    pub fn sync_text(&self) -> &'static str {
        match self.mode {
            Mode::Standalone => self.t().sync_standalone,
            Mode::Connected => self.t().sync_connected,
        }
    }

    /// Status bar, left part.
    pub fn status(&self) -> Vec<String> {
        let t = self.t();
        let standalone = self.mode == Mode::Standalone;
        vec![
            self.lang.location(standalone, &self.location),
            self.lang.solver_line(&self.solver),
            if standalone || !self.online {
                t.offline.into()
            } else {
                t.online.into()
            },
        ]
    }
}

/// Free open slots between a teacher's first and last session of each day.
fn gaps(grid: &edt_domain::SlotGrid, busy: &[Slot]) -> u32 {
    Weekday::ALL
        .iter()
        .map(|&day| {
            let hours: Vec<u8> = busy
                .iter()
                .filter(|s| s.day == day)
                .map(|s| s.index)
                .collect();
            let (Some(&first), Some(&last)) = (hours.iter().min(), hours.iter().max()) else {
                return 0;
            };
            (first..=last)
                .filter(|&i| grid.is_open(Slot::new(day, i)) && !hours.contains(&i))
                .count() as u32
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use edt_domain::{
        Placement, Timetable, TimetableVersion, VersionId, VersionInfo, VersionStatus,
    };

    /// The demo school with two of M. Alami's lessons on Monday at 08:00
    /// and 10:00 (one free hour between them).
    fn snapshot(with_version: bool) -> Snapshot {
        let instance = edt_application::demo::instance();
        let alami: Vec<_> = instance
            .lessons
            .iter()
            .filter(|l| l.teacher == TeacherId(1))
            .take(2)
            .collect();
        let room = instance.rooms[0].id;
        let placements = alami
            .iter()
            .zip([0, 2])
            .map(|(l, index)| Placement {
                lesson: l.id,
                start: Slot::new(Weekday::Mon, index),
                room,
                pinned: false,
            })
            .collect();
        let version = with_version.then(|| TimetableVersion {
            info: VersionInfo {
                id: VersionId(12),
                label: "v12".into(),
                backend: "greedy".into(),
                status: VersionStatus::Draft,
                created_at: chrono::Utc::now(),
                solve_ms: Some(41_000),
                soft_penalty: None,
                parent: None,
                period: None,
            },
            timetable: Timetable { placements },
            overrides: Vec::new(),
        });
        Snapshot {
            instance,
            version,
            violations: 0,
        }
    }

    fn loaded(lang: Lang) -> DesktopViewModel {
        let mut vm = DesktopViewModel::new(lang, Mode::Standalone);
        vm.service_changed(Mode::Standalone, "edt.sqlite".into(), "greedy".into());
        vm.loaded(Ok(snapshot(true)));
        vm
    }

    #[test]
    fn lists_teachers_classes_and_rooms_and_selects_the_first_teacher() {
        let vm = loaded(Lang::Fr);
        let sidebar = vm.sidebar();
        let titles: Vec<_> = sidebar.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["ENSEIGNANTS", "CLASSES", "SALLES"]);
        let selected: Vec<_> = sidebar[0].items.iter().filter(|i| i.selected).collect();
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].key, "t:1");
        assert!(selected[0].label.starts_with("M. Alami · "));
        assert!(sidebar[1].items[0].label.ends_with(" élèves"));
        assert!(sidebar[2].items[0].label.ends_with(" places"));
    }

    #[test]
    fn teacher_week_shows_classes_rooms_hours_and_gaps() {
        let vm = loaded(Lang::Fr);
        let week = vm.week();
        assert_eq!(week.title, "M. Alami — semaine type");
        assert_eq!(week.days, ["Lun", "Mar", "Mer", "Jeu", "Ven", "Sam"]);
        assert_eq!(week.times.first().map(String::as_str), Some("08:00"));
        assert_eq!(week.rows.len(), 8);
        let monday_8 = &week.rows[0][0];
        assert_eq!(monday_8.state, CellState::Busy);
        let instance = edt_application::demo::instance();
        let room = &instance.rooms[0].name;
        assert!(
            monday_8.text.ends_with(&format!(" · {room}")),
            "{}",
            monday_8.text
        );
        // Wednesday afternoon is not taught.
        assert_eq!(week.rows[5][2].state, CellState::Closed);
        assert_eq!(week.rows[5][1].state, CellState::Free);

        let durations: u32 = instance
            .lessons
            .iter()
            .filter(|l| l.teacher == TeacherId(1))
            .take(2)
            .map(|l| u32::from(l.duration))
            .sum();
        // 08:00 + 10:00: one free hour between them unless the first lesson
        // lasts two hours.
        let gap = if week.rows[1][0].state == CellState::Busy {
            "aucun trou"
        } else {
            "1 trou"
        };
        assert_eq!(week.summary, format!("{durations} h / 44 h · {gap}"));
    }

    #[test]
    fn class_and_room_weeks_and_unknown_keys() {
        let mut vm = loaded(Lang::Fr);
        let instance = edt_application::demo::instance();
        let lesson = instance
            .lessons
            .iter()
            .find(|l| l.teacher == TeacherId(1))
            .unwrap();
        let class = instance.class(lesson.class).unwrap();
        vm.select(&format!("c:{}", class.id.0));
        let week = vm.week();
        assert_eq!(week.title, format!("{} — semaine type", class.code));
        assert!(week.summary.ends_with(&format!("{} élèves", class.size)));
        assert_eq!(week.rows[0][0].state, CellState::Busy);

        vm.select(&format!("r:{}", instance.rooms[0].id.0));
        assert!(vm.week().summary.contains(" h occupées · "));
        assert!(vm.week().rows[0][0].text.starts_with(&class.code));

        vm.select("t:999");
        vm.select("x:1");
        assert_eq!(vm.selection(), Some(Selection::Room(instance.rooms[0].id)));
    }

    #[test]
    fn arabic_texts() {
        let mut vm = loaded(Lang::Fr);
        vm.set_lang(Lang::Ar);
        let week = vm.week();
        assert_eq!(week.title, "M. Alami — الأسبوع النموذجي");
        assert_eq!(week.days[0], "الإثنين");
        assert_eq!(vm.sidebar()[0].title, "الأساتذة");
        assert_eq!(vm.solve_label(), "الحل على هذا الجهاز");
        assert_eq!(vm.status()[0], "القاعدة المحلية: edt.sqlite");
        assert!(vm.lang.is_rtl());
        // The PDF stays in French.
        assert_eq!(vm.week_in(Lang::Fr).days[0], "Lun");
    }

    #[test]
    fn solve_panel_and_status_bar() {
        let mut vm = loaded(Lang::Fr);
        let panel = vm.solve_panel().unwrap();
        assert_eq!(panel.violations, "0 violation");
        assert!(panel.ok);
        assert_eq!(panel.lines, ["Durée : 41 s", "Version locale : v12"]);
        assert_eq!(
            vm.status(),
            [
                "Base locale : edt.sqlite",
                "Solveur : glouton (embarqué)",
                "Hors ligne"
            ]
        );

        vm.busy = Some(Busy::Solve);
        assert_eq!(vm.solve_label(), "Résolution…");
        vm.solved(Ok(SolveSummary {
            label: "v13".into(),
            backend: "greedy".into(),
            elapsed_ms: 1500,
            placed: 120,
            violations: 2,
        }));
        assert_eq!(vm.busy, None);
        let panel = vm.solve_panel().unwrap();
        assert_eq!(panel.violations, "2 violations");
        assert!(!panel.ok);
        assert!(
            panel.lines[0].starts_with("Durée : 2 s"),
            "{}",
            panel.lines[0]
        );
        assert_eq!(panel.lines[1], "Version locale : v13");
        assert_eq!(
            vm.notice.as_ref().unwrap().text,
            "v13 enregistrée : 120 séances placées."
        );

        vm.service_changed(Mode::Connected, "http://ecole:8080".into(), "server".into());
        vm.loaded(Ok(snapshot(true)));
        assert_eq!(
            vm.status(),
            [
                "Serveur : http://ecole:8080",
                "Solveur : celui du serveur",
                "En ligne"
            ]
        );
        assert_eq!(
            vm.solve_panel().unwrap().lines[1],
            "Version du serveur : v12"
        );
        vm.fail(ServiceError::Offline("http://ecole:8080".into()));
        assert_eq!(vm.status()[2], "Hors ligne");
        assert!(
            vm.notice
                .as_ref()
                .unwrap()
                .text
                .starts_with("Serveur injoignable")
        );
    }

    #[test]
    fn import_over_validated_versions_waits_for_confirmation() {
        let mut vm = loaded(Lang::Fr);
        let data = SchoolData::default();
        vm.busy = Some(Busy::Import);
        vm.imported(
            data,
            Err(ServiceError::NeedsReplace(
                "des versions validées existent".into(),
            )),
        );
        let notice = vm.notice.clone().unwrap();
        assert!(notice.error && notice.can_replace);
        assert!(vm.take_pending_import().is_some());
        assert!(vm.notice.is_none() && vm.take_pending_import().is_none());

        vm.imported(
            SchoolData::default(),
            Ok(ImportReport {
                teachers: 5,
                rooms: 2,
                classes: 3,
                subjects: 4,
                lessons: 60,
                constraints: 1,
                versions_removed: 1,
                absences_removed: 0,
            }),
        );
        assert_eq!(
            vm.notice.as_ref().unwrap().text,
            "Import terminé : 5 enseignant(s), 60 séance(s). Relancez la résolution."
        );
    }

    #[test]
    fn placeholders() {
        let mut vm = DesktopViewModel::new(Lang::Fr, Mode::Standalone);
        vm.busy = Some(Busy::Load);
        assert_eq!(vm.placeholder(), Some("Chargement…"));
        vm.loaded(Ok(snapshot(false)));
        assert_eq!(
            vm.placeholder(),
            Some("Aucune version : lancez une résolution.")
        );
        assert!(vm.solve_panel().is_none());
        vm.loaded(Ok(Snapshot::default()));
        assert_eq!(
            vm.placeholder(),
            Some(DesktopViewModel::new(Lang::Fr, Mode::Standalone).t().empty)
        );
        assert_eq!(vm.week(), WeekView::default());
    }
}
