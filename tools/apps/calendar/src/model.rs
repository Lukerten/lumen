//! App-level calendar data, decoupled from the domain crate's query types.

use jiff::civil::{Date, DateTime, Time};

#[derive(Clone, Debug, PartialEq)]
pub struct CalendarEntry {
    pub id: String,
    pub name: String,
    pub visible: bool,
    /// Resolved Base16 slot such as `base0D`.
    pub color_slot: String,
}

/// When an occurrence happens, parsed once from the calendar crate's stored text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// Whole days; `first` and `last` are both inclusive.
    AllDay { first: Date, last: Date },
    /// Local start and end; the end may fall on a later day.
    Timed { start: DateTime, end: DateTime },
}

impl When {
    /// The first day the occurrence touches.
    pub fn first_day(self) -> Date {
        match self {
            Self::AllDay { first, .. } => first,
            Self::Timed { start, .. } => start.date(),
        }
    }

    /// The last day the occurrence touches. A timed event ending exactly at midnight does not
    /// touch the day it ends on.
    pub fn last_day(self) -> Date {
        let (first, last) = match self {
            Self::AllDay { first, last } => (first, last),
            Self::Timed { start, end } => {
                let ends_at_midnight = end.time() == Time::midnight() && end.date() > start.date();
                // An end after the start's date always has a previous day.
                let last = if ends_at_midnight {
                    end.date().yesterday().unwrap_or(end.date())
                } else {
                    end.date()
                };
                (start.date(), last)
            }
        };
        last.max(first)
    }

    pub fn occurs_on(self, date: Date) -> bool {
        self.first_day() <= date && date <= self.last_day()
    }
}

/// One occurrence of an event inside the loaded range.
#[derive(Clone, Debug, PartialEq)]
pub struct Occurrence {
    pub calendar_id: String,
    pub calendar_name: String,
    pub uid: String,
    pub title: String,
    pub recurring: bool,
    pub recurrence_id: Option<String>,
    pub when: When,
}

impl Occurrence {
    pub fn all_day(&self) -> bool {
        matches!(self.when, When::AllDay { .. })
    }

    /// First and last day (inclusive) the occurrence touches.
    pub fn touched_days(&self) -> (Date, Date) {
        (self.when.first_day(), self.when.last_day())
    }

    pub fn occurs_on(&self, date: Date) -> bool {
        self.when.occurs_on(date)
    }

    /// The start as the UI and event keys spell it: `YYYY-MM-DD` for all-day events,
    /// `YYYY-MM-DDTHH:MM:SS` for timed ones.
    pub fn start_key(&self) -> String {
        match self.when {
            When::AllDay { first, .. } => first.to_string(),
            When::Timed { start, .. } => start.to_string(),
        }
    }

    /// The end as the UI spells it: the last day for all-day events, the end moment for timed.
    pub fn end_key(&self) -> String {
        match self.when {
            When::AllDay { last, .. } => last.to_string(),
            When::Timed { end, .. } => end.to_string(),
        }
    }

    pub fn is_same_event(&self, other: &EventKey) -> bool {
        self.calendar_id == other.calendar_id
            && self.uid == other.uid
            && self.start_key() == other.local_start
    }
}

/// Identifies one occurrence across reloads of the same range.
#[derive(Clone, Debug, PartialEq)]
pub struct EventKey {
    pub calendar_id: String,
    pub uid: String,
    pub local_start: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EventDetails {
    pub description: Option<String>,
    pub location: Option<String>,
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn timed(start: &str, end: &str) -> When {
        When::Timed {
            start: start.parse().expect("test start"),
            end: end.parse().expect("test end"),
        }
    }

    #[test]
    fn all_day_range_is_inclusive() {
        let when = When::AllDay {
            first: date(2026, 12, 17),
            last: date(2026, 12, 18),
        };
        assert!(when.occurs_on(date(2026, 12, 18)));
        assert!(!when.occurs_on(date(2026, 12, 19)));
    }

    #[test]
    fn timed_event_spanning_midnight_occurs_on_both_days() {
        let when = timed("2026-12-17T22:00:00", "2026-12-18T01:00:00");
        assert!(when.occurs_on(date(2026, 12, 18)));
        assert!(!when.occurs_on(date(2026, 12, 19)));
    }

    #[test]
    fn timed_event_ending_at_midnight_does_not_leak_into_next_day() {
        let when = timed("2026-12-17T22:00:00", "2026-12-18T00:00:00");
        assert_eq!(when.last_day(), date(2026, 12, 17));
        assert!(!when.occurs_on(date(2026, 12, 18)));
    }

    #[test]
    fn last_day_never_precedes_first_day() {
        let when = When::AllDay {
            first: date(2026, 12, 17),
            last: date(2026, 12, 16),
        };
        assert_eq!(when.last_day(), date(2026, 12, 17));
    }
}
