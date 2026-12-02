use chrono::NaiveDate;
use edt_calendar::{DayKind, annual_volume, deficits, expand, presets::ecole_plus_2026_2027};
use edt_domain::*;
use std::collections::BTreeMap;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[test]
fn classifies_key_dates() {
    let cal = ecole_plus_2026_2027();
    assert_eq!(cal.classify(d(2026, 9, 4)), DayKind::StaggeredStart);
    assert_eq!(cal.classify(d(2026, 9, 6)), DayKind::Sunday);
    assert_eq!(cal.classify(d(2026, 9, 7)), DayKind::Teaching);
    assert_eq!(cal.classify(d(2026, 10, 20)), DayKind::Break);
    assert_eq!(cal.classify(d(2026, 11, 18)), DayKind::PublicHoliday);
    assert_eq!(cal.classify(d(2027, 2, 15)), DayKind::RamadanTeaching);
    assert_eq!(cal.classify(d(2027, 3, 10)), DayKind::ProvisionalHoliday);
}

#[test]
fn confirming_a_feast_moves_it() {
    let mut cal = ecole_plus_2026_2027();
    assert!(cal.confirm_holiday("Aïd Al-Fitr", 1));
    // 10 March is after the preset Ramadan range: back to a normal day.
    assert_eq!(cal.classify(d(2027, 3, 10)), DayKind::Teaching);
    assert_eq!(cal.classify(d(2027, 3, 12)), DayKind::PublicHoliday);
    assert!(!cal.confirm_holiday("Aïd Al-Fitr", 0), "already confirmed");
}

#[test]
fn expansion_skips_days_off_and_counts_ramadan_minutes() {
    let instance = Instance {
        lessons: vec![Lesson {
            id: LessonId(1),
            class: ClassId(1),
            subject: SubjectId(1),
            teacher: TeacherId(1),
            duration: 2,
        }],
        ..Default::default()
    };
    let weekly = Timetable {
        placements: vec![Placement {
            lesson: LessonId(1),
            start: Slot::new(Weekday::Mon, 0),
            room: RoomId(1),
            pinned: false,
        }],
    };
    let cal = ecole_plus_2026_2027();
    let sessions = expand(&cal, &instance, &weekly);

    assert!(sessions.iter().all(|s| cal.classify(s.date).is_teaching()));
    // 11 Jan 2027 is a Monday holiday.
    assert!(!sessions.iter().any(|s| s.date == d(2027, 1, 11)));
    let ramadan = sessions.iter().find(|s| s.date == d(2027, 2, 15)).unwrap();
    assert!(ramadan.ramadan);
    assert_eq!(ramadan.minutes, 90);

    let volume = annual_volume(&instance, &sessions);
    let planned = volume[&(ClassId(1), SubjectId(1))];
    assert_eq!(planned, sessions.iter().map(|s| s.minutes).sum::<u32>());

    let targets = BTreeMap::from([((ClassId(1), SubjectId(1)), planned + 120)]);
    let gaps = deficits(&targets, &volume);
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0].deficit_minutes(), 120);
}
