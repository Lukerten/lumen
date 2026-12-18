//! Backend over the vdir tree in ~/Calendars, using the calendar crate in-process.

use calendar::{
    CalendarEventOccurrence, CalendarFilter, Date, DateRange, calendar_event_details,
    events_in_calendars, load_calendars,
};
use jiff::civil::{Date as CivilDate, DateTime};

use crate::{
    actions::{self, ActionError, CalendarAction},
    backend::{CalendarBackend, Loaded},
    model::{CalendarEntry, EventDetails, Occurrence, When},
    period::Period,
};

pub use calendar::CalendarPaths;

pub struct DiskBackend {
    paths: CalendarPaths,
}

impl DiskBackend {
    pub fn new(paths: CalendarPaths) -> Self {
        Self { paths }
    }
}

impl CalendarBackend for DiskBackend {
    fn calendars(&self) -> Result<Loaded<Vec<CalendarEntry>>, ActionError> {
        let discovery = load_calendars(&self.paths.root, &self.paths.config)
            .map_err(load_error("calendars"))?;
        let warnings = discovery.warnings;
        let value = discovery
            .calendars
            .into_iter()
            .map(|calendar| {
                let color_slot = calendar.color_slot().to_owned();
                CalendarEntry {
                    id: calendar.id,
                    name: calendar.display_name,
                    visible: calendar.visible,
                    color_slot,
                }
            })
            .collect();
        Ok(Loaded { value, warnings })
    }

    fn events(
        &self,
        period: Period,
        calendar_ids: &[String],
    ) -> Result<Loaded<Vec<Occurrence>>, ActionError> {
        if calendar_ids.is_empty() {
            return Ok(Loaded {
                value: Vec::new(),
                warnings: Vec::new(),
            });
        }
        let discovery = load_calendars(&self.paths.root, &self.paths.config)
            .map_err(load_error("calendars"))?;
        let filter = CalendarFilter {
            include: calendar_ids.to_vec(),
            exclude: Vec::new(),
            include_hidden: true,
        };
        let query = events_in_calendars(&discovery.calendars, date_range(period)?, &filter)
            .map_err(load_error("events"))?;
        let mut warnings = discovery.warnings;
        warnings.extend(query.warnings);
        let mut value = Vec::with_capacity(query.events.len());
        for event in query.events {
            match occurrence(event) {
                Ok(occurrence) => value.push(occurrence),
                Err(error) => warnings.push(error),
            }
        }
        Ok(Loaded { value, warnings })
    }

    fn details(&self, calendar_id: &str, uid: &str) -> Result<Option<EventDetails>, ActionError> {
        let discovery = load_calendars(&self.paths.root, &self.paths.config)
            .map_err(load_error("calendars"))?;
        let result = calendar_event_details(&discovery.calendars, calendar_id, uid)
            .map_err(load_error("event details"))?;
        Ok(result.details.map(|found| {
            let details = found.details;
            EventDetails {
                description: details.description,
                location: details.location,
            }
        }))
    }

    fn apply(&self, action: CalendarAction) -> Result<(), ActionError> {
        actions::apply(&self.paths, action)
    }
}

/// Converts a stored occurrence. An unreadable one becomes a warning naming its event.
fn occurrence(event: CalendarEventOccurrence) -> Result<Occurrence, String> {
    let item = event.occurrence;
    let when = parse_when(item.all_day, &item.local_start, &item.local_end).map_err(|error| {
        format!(
            "skipped event {} in {}: {error}",
            item.uid, event.calendar_id
        )
    })?;
    Ok(Occurrence {
        calendar_id: event.calendar_id,
        calendar_name: event.calendar_name,
        uid: item.uid,
        title: item.title,
        recurring: item.recurring,
        recurrence_id: item.recurrence_id,
        when,
    })
}

/// Reads the crate's stored range. Storage ends all-day events exclusively; the app keeps
/// them inclusive, so the conversion happens here and nowhere else on the way in.
pub(crate) fn parse_when(all_day: bool, start: &str, end: &str) -> Result<When, String> {
    if all_day {
        let first: CivilDate = start
            .parse()
            .map_err(|error| format!("bad start date {start:?}: {error}"))?;
        let stored_end: CivilDate = end
            .parse()
            .map_err(|error| format!("bad end date {end:?}: {error}"))?;
        let last = stored_end
            .yesterday()
            .map_err(|error| format!("end date {end:?} has no previous day: {error}"))?;
        if last < first {
            return Err(format!(
                "all-day event ends before it starts ({start} to {end})"
            ));
        }
        Ok(When::AllDay { first, last })
    } else {
        let start: DateTime = start
            .parse()
            .map_err(|error| format!("bad start time {start:?}: {error}"))?;
        let end: DateTime = end
            .parse()
            .map_err(|error| format!("bad end time {end:?}: {error}"))?;
        if end < start {
            return Err(format!("event ends before it starts ({start} to {end})"));
        }
        Ok(When::Timed { start, end })
    }
}

fn date_range(period: Period) -> Result<DateRange, ActionError> {
    DateRange::new(Date::from(period.first), Date::from(period.last))
        .map_err(load_error("date range"))
}

fn load_error<E: std::fmt::Display>(what: &str) -> impl Fn(E) -> ActionError + '_ {
    move |error| ActionError(format!("Could not load {what}: {error}"))
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn stored_all_day_end_becomes_inclusive() {
        let when = parse_when(true, "2026-12-17", "2026-12-19").unwrap();
        assert_eq!(
            when,
            When::AllDay {
                first: date(2026, 12, 17),
                last: date(2026, 12, 18),
            }
        );
    }

    #[test]
    fn single_day_all_day_event_spans_its_start_day() {
        let when = parse_when(true, "2026-12-31", "2027-01-01").unwrap();
        assert_eq!(when.first_day(), date(2026, 12, 31));
        assert_eq!(when.last_day(), date(2026, 12, 31));
    }

    #[test]
    fn leap_day_all_day_event_ends_on_the_29th() {
        let when = parse_when(true, "2028-02-28", "2028-03-01").unwrap();
        assert_eq!(when.last_day(), date(2028, 2, 29));
    }

    #[test]
    fn unreadable_or_inverted_ranges_are_rejected() {
        assert!(parse_when(true, "2026-12-17", "2026-12-17").is_err());
        assert!(parse_when(true, "2026-12-18", "2026-12-17").is_err());
        assert!(parse_when(true, "2026-02-30", "2026-03-01").is_err());
        assert!(parse_when(false, "2026-12-17T10:00:00", "2026-12-17T09:00:00").is_err());
        assert!(parse_when(false, "garbage", "2026-12-17T09:00:00").is_err());
    }

    #[test]
    fn timed_range_keeps_both_moments() {
        let when = parse_when(false, "2026-12-17T22:00:00", "2026-12-18T01:30:00").unwrap();
        assert_eq!(
            when,
            When::Timed {
                start: "2026-12-17T22:00:00".parse().unwrap(),
                end: "2026-12-18T01:30:00".parse().unwrap(),
            }
        );
    }
}
