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

#[test]
fn volume_breakdown_charges_every_lost_hour_to_its_cause() {
    let lesson = |id, class, day: Weekday| {
        (
            Lesson {
                id: LessonId(id),
                class: ClassId(class),
                subject: SubjectId(1),
                teacher: TeacherId(1),
                duration: 1,
            },
            Placement {
                lesson: LessonId(id),
                start: Slot::new(day, 0),
                room: RoomId(1),
                pinned: false,
            },
        )
    };
    let (l1, p1) = lesson(1, 1, Weekday::Mon);
    let (l2, p2) = lesson(2, 2, Weekday::Mon);
    let instance = Instance {
        lessons: vec![l1, l2],
        ..Default::default()
    };
    let weekly = Timetable {
        placements: vec![p1.clone(), p2],
    };
    // From February on, class 1's Monday lesson moves to Tuesday (period version).
    let period = Timetable {
        placements: vec![
            Placement {
                start: Slot::new(Weekday::Tue, 0),
                ..p1
            },
            weekly.placements[1].clone(),
        ],
    };
    let mut cal = ecole_plus_2026_2027();
    cal.add_exceptional_day("Journée pédagogique", d(2026, 9, 14)); // a Monday
    let absent = d(2026, 9, 21); // Monday, class 2's teacher absent, no substitute
    let targets = BTreeMap::from([((ClassId(2), SubjectId(1)), 60 * 60)]);

    let lines = edt_calendar::volume_breakdown(
        &cal,
        |date| {
            if date >= d(2027, 2, 1) {
                (&instance, &period)
            } else {
                (&instance, &weekly)
            }
        },
        &targets,
        |date, lesson| date == absent && lesson == LessonId(2),
    );
    assert_eq!(lines.len(), 2);
    for l in &lines {
        assert_eq!(
            l.nominal_minutes,
            l.planned_minutes
                + l.lost_holidays
                + l.lost_provisional
                + l.lost_exceptional
                + l.lost_ramadan
                + l.lost_absences,
            "{l:?}"
        );
        assert_eq!(l.lost_exceptional, 60);
        assert!(l.lost_holidays >= 60, "11 January is a Monday holiday");
    }
    let (c1, c2) = (&lines[0], &lines[1]);
    assert_eq!((c1.lost_absences, c2.lost_absences), (0, 60));
    assert_eq!(c1.target_minutes, c1.nominal_minutes, "no official target");
    assert_eq!(c2.target_minutes, 3600);

    // From February the period version is in effect: class 1 on Tuesdays.
    let sessions = edt_calendar::expand_with(&cal, |date| {
        if date >= d(2027, 2, 1) {
            (&instance, &period)
        } else {
            (&instance, &weekly)
        }
    });
    let on = |date| {
        sessions
            .iter()
            .filter(|s| s.date == date && s.lesson == LessonId(1))
            .count()
    };
    assert_eq!((on(d(2026, 9, 7)), on(d(2026, 9, 8))), (1, 0));
    assert_eq!((on(d(2027, 2, 1)), on(d(2027, 2, 2))), (0, 1));
}
