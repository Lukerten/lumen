use std::path::Path;

use crate::{
    AgendaEntry, AgendaResult, Calendar, Date, DateRange, EventOccurrence,
    events::events_in_calendar, events_in_range,
};

const AGENDA_EXTRA_DAYS: usize = 41;

/// Agenda over every `.ics` file beneath `directory`, recursively.
pub fn agenda_in_range(directory: &Path, first_day: Date) -> Result<AgendaResult, std::io::Error> {
    let range = agenda_range(first_day)?;
    let query = events_in_range(directory, range)?;
    let mut result = AgendaResult {
        warnings: query.warnings,
        ..AgendaResult::default()
    };
    add_events(&mut result, query.events, range);
    Ok(result)
}

/// Agenda over the given calendars, reading only each calendar's own folder so
/// nested child calendars are never counted as part of their parent.
pub fn agenda_in_calendars<'a>(
    calendars: impl IntoIterator<Item = &'a Calendar>,
    first_day: Date,
) -> Result<AgendaResult, std::io::Error> {
    let range = agenda_range(first_day)?;
    let mut result = AgendaResult::default();
    for calendar in calendars {
        let mut query = events_in_calendar(calendar.path(), range)?;
        result.warnings.append(&mut query.warnings);
        add_events(&mut result, query.events, range);
    }
    Ok(result)
}

fn agenda_range(first_day: Date) -> Result<DateRange, std::io::Error> {
    let through = first_day.add_days(AGENDA_EXTRA_DAYS).ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "agenda date is too late")
    })?;
    DateRange::new(first_day, through)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidInput, error))
}

fn add_events(result: &mut AgendaResult, events: Vec<EventOccurrence>, range: DateRange) {
    let (first_day, through) = (range.from, range.through);
    for event in events {
        let mut day = event.local_date.max(first_day);
        let last_day = event.local_last_date.min(through);
        while day <= last_day {
            let time = if event.all_day {
                "All day".into()
            } else if day > event.local_date {
                "Continues".into()
            } else {
                event.local_time.clone().unwrap_or_default()
            };
            result
                .days
                .entry(day.to_string())
                .or_default()
                .push(AgendaEntry {
                    title: event.title.clone(),
                    time,
                });
            day = match day.next() {
                Some(next) => next,
                None => break,
            };
        }
    }
}
