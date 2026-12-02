//! Weekly time grid: days, half-days and one-hour slots.

use serde::{Deserialize, Serialize};

/// School days. Sunday is never a teaching day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Weekday {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
}

impl Weekday {
    pub const ALL: [Weekday; 6] = [
        Weekday::Mon,
        Weekday::Tue,
        Weekday::Wed,
        Weekday::Thu,
        Weekday::Fri,
        Weekday::Sat,
    ];

    /// 0 = Monday … 5 = Saturday (storage format).
    pub fn index(self) -> u8 {
        self as u8
    }

    pub fn from_index(i: u8) -> Option<Self> {
        Self::ALL.get(usize::from(i)).copied()
    }

    /// Converts a calendar weekday; returns `None` for Sunday.
    pub fn from_chrono(day: chrono::Weekday) -> Option<Self> {
        use chrono::Weekday as C;
        match day {
            C::Mon => Some(Self::Mon),
            C::Tue => Some(Self::Tue),
            C::Wed => Some(Self::Wed),
            C::Thu => Some(Self::Thu),
            C::Fri => Some(Self::Fri),
            C::Sat => Some(Self::Sat),
            C::Sun => None,
        }
    }
}

/// One teaching slot: a day and the index of the hour within that day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Slot {
    pub day: Weekday,
    pub index: u8,
}

impl Slot {
    pub const fn new(day: Weekday, index: u8) -> Self {
        Self { day, index }
    }
}

/// Description of the weekly grid: which hours exist and which are taught.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SlotGrid {
    /// Start time of each slot of the day, in minutes after midnight.
    pub slot_starts: Vec<u16>,
    /// Slot length in minutes.
    pub slot_minutes: u16,
    /// Index of the first afternoon slot (morning = `0..afternoon_start`).
    pub afternoon_start: u8,
    /// Slots that are not taught (e.g. Wednesday and Saturday afternoons).
    pub closed: Vec<Slot>,
}

impl SlotGrid {
    /// École Plus grid: 08:00–12:00 and 14:00–18:00, free Wednesday and
    /// Saturday afternoons.
    pub fn ecole_plus() -> Self {
        let slot_starts = vec![480, 540, 600, 660, 840, 900, 960, 1020];
        let closed = [Weekday::Wed, Weekday::Sat]
            .into_iter()
            .flat_map(|d| (4..8).map(move |i| Slot::new(d, i)))
            .collect();
        Self {
            slot_starts,
            slot_minutes: 60,
            afternoon_start: 4,
            closed,
        }
    }

    pub fn slots_per_day(&self) -> u8 {
        self.slot_starts.len() as u8
    }

    pub fn is_open(&self, slot: Slot) -> bool {
        slot.index < self.slots_per_day() && !self.closed.contains(&slot)
    }

    pub fn half_day(&self, slot: Slot) -> crate::HalfDay {
        if slot.index < self.afternoon_start {
            crate::HalfDay::Morning
        } else {
            crate::HalfDay::Afternoon
        }
    }

    /// All open slots of the week, in order.
    pub fn open_slots(&self) -> impl Iterator<Item = Slot> + '_ {
        Weekday::ALL
            .into_iter()
            .flat_map(move |d| (0..self.slots_per_day()).map(move |i| Slot::new(d, i)))
            .filter(|s| self.is_open(*s))
    }

    /// Slots covered by a block of `len` hours starting at `start`, or `None`
    /// if the block would cross the lunch break, leave the day or hit a
    /// closed slot.
    pub fn block(&self, start: Slot, len: u8) -> Option<Vec<Slot>> {
        let slots: Vec<Slot> = (0..len)
            .map(|k| Slot::new(start.day, start.index + k))
            .collect();
        let half = self.half_day(start);
        slots
            .iter()
            .all(|s| self.is_open(*s) && self.half_day(*s) == half)
            .then_some(slots)
    }

    /// Human-readable start time, e.g. `"08:00"`.
    pub fn start_label(&self, slot: Slot) -> Option<String> {
        let m = *self.slot_starts.get(slot.index as usize)?;
        Some(format!("{:02}:{:02}", m / 60, m % 60))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecole_plus_grid_has_40_open_slots() {
        // 6 days x 8 slots, minus 2 free afternoons x 4 slots.
        assert_eq!(SlotGrid::ecole_plus().open_slots().count(), 40);
    }

    #[test]
    fn block_cannot_cross_lunch_break() {
        let g = SlotGrid::ecole_plus();
        assert!(g.block(Slot::new(Weekday::Mon, 2), 2).is_some());
        assert!(g.block(Slot::new(Weekday::Mon, 3), 2).is_none());
        assert!(g.block(Slot::new(Weekday::Wed, 4), 1).is_none());
    }

    #[test]
    fn start_label_formats_time() {
        let g = SlotGrid::ecole_plus();
        assert_eq!(
            g.start_label(Slot::new(Weekday::Tue, 4)).as_deref(),
            Some("14:00")
        );
    }
}
