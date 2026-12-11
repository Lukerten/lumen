use std::path::Path;

use crate::{AgendaEntry, AgendaResult, Date, DateRange, events_in_range};

/// Returns menu-ready entries over 42 inclusive days starting at `first_day`.
pub fn agenda_in_range(directory: &Path, first_day: Date) -> Result<AgendaResult, std::io::Error> {
    let through = first_day.add_days(41).ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "agenda date is too late")
    })?;
    let range = DateRange::new(first_day, through)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidInput, error))?;
    let query = events_in_range(directory, range)?;
    let mut result = AgendaResult {
        warnings: query.warnings,
        ..AgendaResult::default()
    };

    for event in query.events {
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

    Ok(result)
}
