use std::collections::BTreeMap;

use crate::{
    AgendaEntry, AgendaResult, Calendar, CalendarError, CalendarEventOccurrence, CalendarFilter,
    Date, DateRange, events_in_calendars,
};

const AGENDA_EXTRA_DAYS: usize = 41;

/// Agenda over the loaded calendars matching `filter`, built purely from `events_in_calendars`.
pub fn agenda_in_calendars(
    calendars: &[Calendar],
    first_day: Date,
    filter: &CalendarFilter,
) -> Result<AgendaResult, CalendarError> {
    let range = agenda_range(first_day)?;
    let query = events_in_calendars(calendars, range, filter)?;
    Ok(AgendaResult {
        days: agenda_from_events(&query.events, range),
        warnings: query.warnings,
    })
}

fn agenda_range(first_day: Date) -> Result<DateRange, CalendarError> {
    let through = first_day
        .add_days(AGENDA_EXTRA_DAYS)
        .ok_or(CalendarError::DateRangeOverflow)?;
    DateRange::new(first_day, through)
}

fn agenda_from_events(
    events: &[CalendarEventOccurrence],
    range: DateRange,
) -> BTreeMap<Date, Vec<AgendaEntry>> {
    let (first_day, through) = (range.from, range.through);
    let mut days: BTreeMap<Date, Vec<AgendaEntry>> = BTreeMap::new();
    for event in events {
        let occurrence = &event.occurrence;
        let mut day = occurrence.local_date.max(first_day);
        let last_day = occurrence.local_last_date.min(through);
        while day <= last_day {
            let time = if occurrence.all_day {
                "All day".into()
            } else if day > occurrence.local_date {
                "Continues".into()
            } else {
                occurrence.local_time.clone().unwrap_or_default()
            };
            days.entry(day).or_default().push(AgendaEntry {
                title: occurrence.title.clone(),
                time,
            });
            day = match day.next() {
                Some(next) => next,
                None => break,
            };
        }
    }
    days
}
