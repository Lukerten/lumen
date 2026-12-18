use jiff::civil::{Date, DateTime, Time};

#[derive(Clone, Debug, PartialEq)]
pub struct CalendarEntry {
    pub id: String,
    pub name: String,
    pub visible: bool,
    pub color_slot: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    AllDay { first: Date, last: Date },
    Timed { start: DateTime, end: DateTime },
}

impl When {
    pub fn first_day(self) -> Date {
        match self {
            Self::AllDay { first, .. } => first,
            Self::Timed { start, .. } => start.date(),
        }
    }

    pub fn last_day(self) -> Date {
        let (first, last) = match self {
            Self::AllDay { first, last } => (first, last),
            Self::Timed { start, end } => {
                let ends_at_midnight = end.time() == Time::midnight() && end.date() > start.date();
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

    pub fn touched_days(&self) -> (Date, Date) {
        (self.when.first_day(), self.when.last_day())
    }

    pub fn occurs_on(&self, date: Date) -> bool {
        self.when.occurs_on(date)
    }

    pub fn start_key(&self) -> String {
        match self.when {
            When::AllDay { first, .. } => first.to_string(),
            When::Timed { start, .. } => start.to_string(),
        }
    }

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

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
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
