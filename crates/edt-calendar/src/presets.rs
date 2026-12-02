//! Calendar data. These values come from official decisions and change every
//! year: in production they are loaded from the database, never hard-coded.
//! This preset exists for tests and demos.

use crate::{CalendarEntry, EntryKind, SchoolCalendar};
use chrono::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).expect("valid preset date")
}

/// 2026-2027 school year (MENPS decision 047.26 + École Plus internal calendar).
///
/// To confirm: last day of classes, exact Ramadan dates, lunar holidays.
pub fn ecole_plus_2026_2027() -> SchoolCalendar {
    use EntryKind::*;
    let e = CalendarEntry::new;
    SchoolCalendar {
        name: "École Plus 2026-2027".into(),
        first_day: d(2026, 9, 7),
        last_day: d(2027, 6, 30), // à confirmer
        ramadan_slot_minutes: 45, // à confirmer avec la direction
        entries: vec![
            e(
                "Rentrée maternelle et primaire",
                StaggeredStart,
                d(2026, 9, 3),
                d(2026, 9, 3),
            ),
            e(
                "Rentrée collège",
                StaggeredStart,
                d(2026, 9, 4),
                d(2026, 9, 4),
            ),
            e("Vacances 1", Break, d(2026, 10, 18), d(2026, 10, 25)),
            e("Vacances 2", Break, d(2026, 12, 6), d(2026, 12, 13)),
            e("Vacances 3", Break, d(2027, 1, 24), d(2027, 1, 31)),
            e("Vacances 4", Break, d(2027, 3, 21), d(2027, 3, 28)),
            e("Vacances 5", Break, d(2027, 5, 9), d(2027, 5, 16)),
            e(
                "Marche verte",
                PublicHoliday,
                d(2026, 11, 6),
                d(2026, 11, 6),
            ),
            e(
                "Fête de l'Indépendance",
                PublicHoliday,
                d(2026, 11, 18),
                d(2026, 11, 18),
            ),
            e("Nouvel an", PublicHoliday, d(2027, 1, 1), d(2027, 1, 1)),
            e(
                "Manifeste de l'Indépendance",
                PublicHoliday,
                d(2027, 1, 11),
                d(2027, 1, 11),
            ),
            e(
                "Nouvel an amazigh",
                PublicHoliday,
                d(2027, 1, 14),
                d(2027, 1, 14),
            ),
            e(
                "Fête du Travail",
                PublicHoliday,
                d(2027, 5, 1),
                d(2027, 5, 1),
            ),
            e("Ramadan", Ramadan, d(2027, 2, 9), d(2027, 3, 9)),
            e(
                "Aïd Al-Fitr",
                ProvisionalHoliday,
                d(2027, 3, 10),
                d(2027, 3, 11),
            ),
            e(
                "Aïd Al-Adha",
                ProvisionalHoliday,
                d(2027, 5, 17),
                d(2027, 5, 18),
            ),
            e(
                "1er Moharram",
                ProvisionalHoliday,
                d(2027, 6, 6),
                d(2027, 6, 6),
            ),
        ],
    }
}
