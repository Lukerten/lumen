//! App-level calendar data, decoupled from the domain crate's query types.

use std::str::FromStr;

use jiff::civil::{Date, DateTime};

#[derive(Clone, Debug, PartialEq)]
pub struct CalendarEntry {
    pub id: String,
    pub name: String,
    pub visible: bool,
    /// Base16 slot such as `base0D`; `None` falls back to a slot derived from the position.
    pub color_slot: Option<String>,
}

/// One occurrence of an event inside the loaded range.
/// `local_start`/`local_end` keep the crate's format: `YYYY-MM-DD` for all-day
/// events (end exclusive) and `YYYY-MM-DDTHH:MM:SS` for timed events.
#[derive(Clone, Debug, PartialEq)]
pub struct Occurrence {
    pub calendar_id: String,
    pub calendar_name: String,
    pub uid: String,
    pub title: String,
    pub all_day: bool,
    pub recurring: bool,
    pub recurrence_id: Option<String>,
    pub local_start: String,
    pub local_end: String,
}

impl Occurrence {
    pub fn start(&self) -> Option<DateTime> {
        parse_moment(&self.local_start)
    }

    pub fn end(&self) -> Option<DateTime> {
        parse_moment(&self.local_end)
    }

    pub fn start_date(&self) -> Option<Date> {
        self.start().map(|start| start.date())
    }

    /// First and last day (inclusive) the occurrence touches, consistent with `occurs_on`:
    /// exclusive all-day ends and timed ends at midnight do not touch their end date.
    pub fn touched_days(&self) -> Option<(Date, Date)> {
        let (start, end) = (self.start()?, self.end()?);
        let ends_at_midnight =
            end.time() == jiff::civil::Time::midnight() && end.date() > start.date();
        let last = if self.all_day || ends_at_midnight {
            end.date().yesterday().ok()?
        } else {
            end.date()
        };
        Some((start.date(), last.max(start.date())))
    }

    pub fn occurs_on(&self, date: Date) -> bool {
        let (Some(start), Some(end)) = (self.start(), self.end()) else {
            return false;
        };
        let day_start = date.to_datetime(jiff::civil::Time::midnight());
        if self.all_day {
            return start.date() <= date && end.date() > date;
        }
        start.date() <= date && end > day_start
    }

    pub fn is_same_event(&self, other: &EventKey) -> bool {
        self.calendar_id == other.calendar_id
            && self.uid == other.uid
            && self.local_start == other.local_start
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
    pub organizer: Option<String>,
    pub url: Option<String>,
    pub status: Option<String>,
    pub recurrence_rule: Option<String>,
}

fn parse_moment(value: &str) -> Option<DateTime> {
    DateTime::from_str(value).ok().or_else(|| {
        Date::from_str(value)
            .ok()
            .map(|date| date.to_datetime(jiff::civil::Time::midnight()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn occurrence(start: &str, end: &str, all_day: bool) -> Occurrence {
        Occurrence {
            calendar_id: "work".into(),
            calendar_name: "Work".into(),
            uid: "a".into(),
            title: "A".into(),
            all_day,
            recurring: false,
            recurrence_id: None,
            local_start: start.into(),
            local_end: end.into(),
        }
    }

    #[test]
    fn all_day_end_is_exclusive() {
        let event = occurrence("2026-12-17", "2026-12-19", true);
        assert!(event.occurs_on(jiff::civil::date(2026, 12, 18)));
        assert!(!event.occurs_on(jiff::civil::date(2026, 12, 19)));
    }

    #[test]
    fn timed_event_spanning_midnight_occurs_on_both_days() {
        let event = occurrence("2026-12-17T22:00:00", "2026-12-18T01:00:00", false);
        assert!(event.occurs_on(jiff::civil::date(2026, 12, 18)));
        assert!(!event.occurs_on(jiff::civil::date(2026, 12, 19)));
    }

    #[test]
    fn timed_event_ending_at_midnight_does_not_leak_into_next_day() {
        let event = occurrence("2026-12-17T22:00:00", "2026-12-18T00:00:00", false);
        assert!(!event.occurs_on(jiff::civil::date(2026, 12, 18)));
    }
}
