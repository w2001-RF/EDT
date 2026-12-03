//! Greedy baseline backend: places the hardest lessons first in the first
//! free slot and room. No optimisation of soft constraints. Useful for tests,
//! demos and as a starting point (hint) for better engines.

use crate::{Solution, SolveError, SolveParams, SolveStats, TimetableBackend};
use edt_domain::{ClassId, Instance, Lesson, Placement, RoomId, Slot, TeacherId, Timetable};
use edt_validator::is_teacher_blocked;
use std::collections::HashSet;
use std::time::Instant;

#[derive(Debug, Default, Clone, Copy)]
pub struct GreedyBackend;

#[derive(Default)]
struct Occupancy {
    class: HashSet<(ClassId, Slot)>,
    teacher: HashSet<(TeacherId, Slot)>,
    room: HashSet<(RoomId, Slot)>,
}

impl Occupancy {
    fn is_free(&self, lesson: &Lesson, room: RoomId, slots: &[Slot]) -> bool {
        slots.iter().all(|s| {
            !self.class.contains(&(lesson.class, *s))
                && !self.teacher.contains(&(lesson.teacher, *s))
                && !self.room.contains(&(room, *s))
        })
    }
    fn take(&mut self, lesson: &Lesson, room: RoomId, slots: &[Slot]) {
        for s in slots {
            self.class.insert((lesson.class, *s));
            self.teacher.insert((lesson.teacher, *s));
            self.room.insert((room, *s));
        }
    }
}

impl TimetableBackend for GreedyBackend {
    fn name(&self) -> &'static str {
        "greedy"
    }

    fn solve(&self, instance: &Instance, params: &SolveParams) -> Result<Solution, SolveError> {
        let started = Instant::now();
        let grid = instance.grid();
        let mut occ = Occupancy::default();
        let mut placements = Vec::new();

        for p in &params.fixed.placements {
            let lesson = instance
                .lesson(p.lesson)
                .ok_or_else(|| SolveError::invalid(format!("unknown pinned {}", p.lesson)))?;
            let slots = grid
                .block(p.start, lesson.duration)
                .ok_or_else(|| SolveError::invalid(format!("pinned {} outside grid", p.lesson)))?;
            occ.take(lesson, p.room, &slots);
            placements.push(Placement {
                pinned: true,
                ..p.clone()
            });
        }
        let fixed: HashSet<_> = params.fixed.placements.iter().map(|p| p.lesson).collect();

        // Hardest first: long blocks, then lessons with few compatible rooms.
        let mut todo: Vec<(&Lesson, Vec<RoomId>)> = instance
            .lessons
            .iter()
            .filter(|l| !fixed.contains(&l.id))
            .map(|l| {
                (
                    l,
                    instance.compatible_rooms(l).iter().map(|r| r.id).collect(),
                )
            })
            .collect();
        todo.sort_by_key(|(l, rooms)| (std::cmp::Reverse(l.duration), rooms.len(), l.id));

        let fits =
            |occ: &Occupancy, lesson: &Lesson, rooms: &[RoomId], start: Slot, room: RoomId| {
                let slots = grid.block(start, lesson.duration)?;
                let blocked = slots
                    .iter()
                    .any(|s| is_teacher_blocked(instance, lesson.teacher, *s, grid.half_day(*s)));
                (!blocked && rooms.contains(&room) && occ.is_free(lesson, room, &slots))
                    .then_some((start, room, slots))
            };
        let mut place =
            |occ: &mut Occupancy, lesson: &Lesson, choice: (Slot, RoomId, Vec<Slot>)| {
                let (start, room, slots) = choice;
                occ.take(lesson, room, &slots);
                placements.push(Placement {
                    lesson: lesson.id,
                    start,
                    room,
                    pinned: false,
                });
            };

        // Pass 1 (stability): every lesson keeps its previous position if it
        // still fits, before any lesson is moved into a free slot.
        let mut pending = Vec::new();
        for (lesson, rooms) in todo {
            let previous = params
                .hint
                .placements
                .iter()
                .find(|p| p.lesson == lesson.id)
                .and_then(|p| fits(&occ, lesson, &rooms, p.start, p.room));
            match previous {
                Some(choice) => place(&mut occ, lesson, choice),
                None => pending.push((lesson, rooms)),
            }
        }

        // Pass 2: the first free slot and room.
        let mut unplaced = Vec::new();
        for (lesson, rooms) in pending {
            if started.elapsed() > params.time_limit {
                return Err(SolveError::Timeout);
            }
            let choice = grid.open_slots().find_map(|start| {
                rooms
                    .iter()
                    .find_map(|room| fits(&occ, lesson, &rooms, start, *room))
            });
            match choice {
                Some(choice) => place(&mut occ, lesson, choice),
                None => unplaced.push(lesson.id),
            }
        }

        if !unplaced.is_empty() {
            return Err(SolveError::Infeasible {
                reason: format!("{} lesson(s) could not be placed", unplaced.len()),
                lessons: unplaced,
                constraints: Vec::new(),
            });
        }

        Ok(Solution {
            timetable: Timetable { placements },
            stats: SolveStats {
                backend: self.name(),
                elapsed_ms: started.elapsed().as_millis() as u64,
                optimal: false,
                soft_penalty: 0,
            },
        })
    }
}
