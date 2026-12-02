//! Export to FET's `.fet` XML format, to benchmark our engine against FET
//! (<https://lalescu.ro/liviu/fet/>). FET is AGPL: it is only ever run as an
//! external program (`fet-cl --inputfile=…`), never linked or vendored.
//!
//! Mapping:
//! - days and hours come from the slot grid; the lunch break becomes a FET
//!   "break" hour (so no activity spans it) and closed slots are breaks too;
//! - each lesson is an activity, with its compatible rooms as preferred rooms;
//! - pinned placements of the given timetable are locked start time and room;
//! - hard `TeacherUnavailable` → `ConstraintTeacherNotAvailableTimes`,
//!   `SubjectInMorning` → `ConstraintActivitiesPreferredTimeSlots`.
//!
//! Constraints with no faithful FET equivalent are listed in an XML comment.

use edt_domain::*;
use std::fmt::Write as _;

const DAYS: [&str; 6] = ["Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi"];
const LUNCH: &str = "Pause déjeuner";

/// FET hour index of a grid slot index (the lunch hour is inserted).
fn fet_hour(grid: &SlotGrid, index: u8) -> u8 {
    if index >= grid.afternoon_start {
        index + 1
    } else {
        index
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn hour_name(grid: &SlotGrid, h: u8) -> String {
    if h == grid.afternoon_start {
        return LUNCH.into();
    }
    let index = if h > grid.afternoon_start { h - 1 } else { h };
    grid.start_label(Slot::new(Weekday::Mon, index))
        .unwrap_or_default()
}

/// Writes `instance` (and the pinned sessions of `timetable`) as a `.fet` file.
pub fn to_fet(instance: &Instance, school: &str, timetable: Option<&Timetable>) -> String {
    let grid = instance.grid();
    let hours = grid.slots_per_day() + 1;
    let mut o = String::new();
    let mut skipped = Vec::new();

    o.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<fet version=\"6.9.0\">\n");
    let _ = writeln!(o, "<Institution_Name>{}</Institution_Name>", esc(school));
    o.push_str("<Comments>Exporté par le moteur EDT École Plus pour comparaison.</Comments>\n");

    let _ = writeln!(
        o,
        "<Days_List>\n<Number_of_Days>{}</Number_of_Days>",
        DAYS.len()
    );
    for d in DAYS {
        let _ = writeln!(o, "<Day><Name>{d}</Name></Day>");
    }
    o.push_str("</Days_List>\n");
    let _ = writeln!(
        o,
        "<Hours_List>\n<Number_of_Hours>{hours}</Number_of_Hours>"
    );
    for h in 0..hours {
        let _ = writeln!(o, "<Hour><Name>{}</Name></Hour>", esc(&hour_name(&grid, h)));
    }
    o.push_str("</Hours_List>\n");

    o.push_str("<Subjects_List>\n");
    for s in &instance.subjects {
        let _ = writeln!(
            o,
            "<Subject><Name>{}</Name><Comments></Comments></Subject>",
            esc(&s.name)
        );
    }
    o.push_str("</Subjects_List>\n<Activity_Tags_List>\n</Activity_Tags_List>\n<Teachers_List>\n");
    for t in &instance.teachers {
        let _ = writeln!(
            o,
            "<Teacher><Name>{}</Name><Target_Number_of_Hours>{}</Target_Number_of_Hours><Qualified_Subjects></Qualified_Subjects><Comments></Comments></Teacher>",
            esc(&t.name),
            t.max_weekly_hours
        );
    }
    o.push_str("</Teachers_List>\n<Students_List>\n");
    for c in &instance.classes {
        let _ = writeln!(
            o,
            "<Year><Name>{}</Name><Number_of_Students>{}</Number_of_Students><Comments></Comments></Year>",
            esc(&c.code),
            c.size
        );
    }
    o.push_str("</Students_List>\n<Activities_List>\n");
    for l in &instance.lessons {
        let (Some(t), Some(s), Some(c)) = (
            instance.teacher(l.teacher),
            instance.subject(l.subject),
            instance.class(l.class),
        ) else {
            continue;
        };
        let _ = writeln!(
            o,
            "<Activity><Teacher>{}</Teacher><Subject>{}</Subject><Students>{}</Students><Duration>{d}</Duration><Total_Duration>{d}</Total_Duration><Id>{}</Id><Activity_Group_Id>0</Activity_Group_Id><Active>true</Active><Comments></Comments></Activity>",
            esc(&t.name),
            esc(&s.name),
            esc(&c.code),
            l.id.0,
            d = l.duration
        );
    }
    o.push_str("</Activities_List>\n<Buildings_List>\n</Buildings_List>\n<Rooms_List>\n");
    for r in &instance.rooms {
        let _ = writeln!(
            o,
            "<Room><Name>{}</Name><Building></Building><Capacity>{}</Capacity><Virtual>false</Virtual><Comments></Comments></Room>",
            esc(&r.name),
            r.capacity
        );
    }
    o.push_str("</Rooms_List>\n");

    // ---- time constraints ----
    o.push_str("<Time_Constraints_List>\n<ConstraintBasicCompulsoryTime><Weight_Percentage>100</Weight_Percentage><Active>true</Active><Comments></Comments></ConstraintBasicCompulsoryTime>\n");
    let mut breaks: Vec<(usize, u8)> = (0..DAYS.len()).map(|d| (d, grid.afternoon_start)).collect();
    for s in &grid.closed {
        breaks.push((usize::from(s.day.index()), fet_hour(&grid, s.index)));
    }
    breaks.sort_unstable();
    let _ = write!(
        o,
        "<ConstraintBreakTimes><Weight_Percentage>100</Weight_Percentage><Number_of_Break_Times>{}</Number_of_Break_Times>",
        breaks.len()
    );
    for (d, h) in &breaks {
        let _ = write!(
            o,
            "<Break_Time><Day>{}</Day><Hour>{}</Hour></Break_Time>",
            DAYS[*d],
            esc(&hour_name(&grid, *h))
        );
    }
    o.push_str("<Active>true</Active><Comments></Comments></ConstraintBreakTimes>\n");

    let slot_xml = |slots: &[Slot], tag: &str, day_tag: &str, hour_tag: &str| {
        let mut x = String::new();
        for s in slots {
            let _ = write!(
                x,
                "<{tag}><{day_tag}>{}</{day_tag}><{hour_tag}>{}</{hour_tag}></{tag}>",
                DAYS[usize::from(s.day.index())],
                esc(&hour_name(&grid, fet_hour(&grid, s.index)))
            );
        }
        x
    };

    for (i, spec) in instance.constraints.iter().enumerate() {
        match spec {
            ConstraintSpec::TeacherUnavailable {
                teacher,
                day,
                half_day,
                strength: Strength::Hard,
            } => {
                let Some(t) = instance.teacher(*teacher) else {
                    continue;
                };
                let slots: Vec<Slot> = (0..grid.slots_per_day())
                    .map(|i| Slot::new(*day, i))
                    .filter(|s| grid.is_open(*s))
                    .filter(|s| half_day.is_none_or(|h| grid.half_day(*s) == h))
                    .collect();
                let _ = writeln!(
                    o,
                    "<ConstraintTeacherNotAvailableTimes><Weight_Percentage>100</Weight_Percentage><Teacher>{}</Teacher><Number_of_Not_Available_Times>{}</Number_of_Not_Available_Times>{}<Active>true</Active><Comments></Comments></ConstraintTeacherNotAvailableTimes>",
                    esc(&t.name),
                    slots.len(),
                    slot_xml(&slots, "Not_Available_Time", "Day", "Hour"),
                );
            }
            ConstraintSpec::SubjectInMorning { subject, strength } => {
                let Some(s) = instance.subject(*subject) else {
                    continue;
                };
                let weight = match strength {
                    Strength::Hard => 100,
                    Strength::Soft { .. } => 90,
                };
                let slots: Vec<Slot> = grid
                    .open_slots()
                    .filter(|s| s.index < grid.afternoon_start)
                    .collect();
                let _ = writeln!(
                    o,
                    "<ConstraintActivitiesPreferredTimeSlots><Weight_Percentage>{weight}</Weight_Percentage><Teacher_Name></Teacher_Name><Students_Name></Students_Name><Subject_Name>{}</Subject_Name><Activity_Tag_Name></Activity_Tag_Name><Number_of_Preferred_Time_Slots>{}</Number_of_Preferred_Time_Slots>{}<Active>true</Active><Comments></Comments></ConstraintActivitiesPreferredTimeSlots>",
                    esc(&s.name),
                    slots.len(),
                    slot_xml(
                        &slots,
                        "Preferred_Time_Slot",
                        "Preferred_Day",
                        "Preferred_Hour"
                    )
                );
            }
            other => skipped.push(format!("#{i} {}", constraint_kind(other))),
        }
    }
    let pinned: Vec<&Placement> = timetable
        .map(|t| t.placements.iter().filter(|p| p.pinned).collect())
        .unwrap_or_default();
    for p in &pinned {
        let _ = writeln!(
            o,
            "<ConstraintActivityPreferredStartingTime><Weight_Percentage>100</Weight_Percentage><Activity_Id>{}</Activity_Id><Preferred_Day>{}</Preferred_Day><Preferred_Hour>{}</Preferred_Hour><Permanently_Locked>true</Permanently_Locked><Active>true</Active><Comments>épinglée</Comments></ConstraintActivityPreferredStartingTime>",
            p.lesson.0,
            DAYS[usize::from(p.start.day.index())],
            esc(&hour_name(&grid, fet_hour(&grid, p.start.index)))
        );
    }
    o.push_str("</Time_Constraints_List>\n");

    // ---- space constraints ----
    o.push_str("<Space_Constraints_List>\n<ConstraintBasicCompulsorySpace><Weight_Percentage>100</Weight_Percentage><Active>true</Active><Comments></Comments></ConstraintBasicCompulsorySpace>\n");
    for l in &instance.lessons {
        let rooms = instance.compatible_rooms(l);
        let _ = write!(
            o,
            "<ConstraintActivityPreferredRooms><Weight_Percentage>100</Weight_Percentage><Activity_Id>{}</Activity_Id><Number_of_Preferred_Rooms>{}</Number_of_Preferred_Rooms>",
            l.id.0,
            rooms.len()
        );
        for r in rooms {
            let _ = write!(o, "<Preferred_Room>{}</Preferred_Room>", esc(&r.name));
        }
        o.push_str(
            "<Active>true</Active><Comments></Comments></ConstraintActivityPreferredRooms>\n",
        );
    }
    for p in &pinned {
        if let Some(r) = instance.room(p.room) {
            let _ = writeln!(
                o,
                "<ConstraintActivityPreferredRoom><Weight_Percentage>100</Weight_Percentage><Activity_Id>{}</Activity_Id><Room>{}</Room><Permanently_Locked>true</Permanently_Locked><Active>true</Active><Comments>épinglée</Comments></ConstraintActivityPreferredRoom>",
                p.lesson.0,
                esc(&r.name)
            );
        }
    }
    o.push_str("</Space_Constraints_List>\n");
    if !skipped.is_empty() {
        let _ = writeln!(
            o,
            "<!-- Contraintes non exportées (pas d'équivalent FET fidèle) : {} -->",
            skipped.join(", ")
        );
    }
    o.push_str("</fet>\n");
    o
}

fn constraint_kind(c: &ConstraintSpec) -> &'static str {
    match c {
        ConstraintSpec::TeacherUnavailable { .. } => "TeacherUnavailable (souple)",
        ConstraintSpec::SubjectInMorning { .. } => "SubjectInMorning",
        ConstraintSpec::MaxDailyHours { .. } => "MaxDailyHours",
        ConstraintSpec::TeacherMaxGaps { .. } => "TeacherMaxGaps",
    }
}
