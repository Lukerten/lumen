use std::{collections::BTreeSet, io, path::Path};

use crate::{
    Calendar, CalendarDetailsResult, CalendarEventDetails, CalendarEventOccurrence,
    CalendarQueryResult, DateRange, details::calendar_event_details as read_calendar_event_details,
    events::events_in_calendar, load_calendars,
};

/// Events of the requested calendars, or of every visible calendar when none
/// are requested. Hidden calendars are included only when requested by ID.
pub fn events_in_calendars(
    root: &Path,
    config: &Path,
    range: DateRange,
    calendar_ids: &[String],
) -> Result<CalendarQueryResult, io::Error> {
    let discovery = load_calendars(root, config)?;
    let selected = select_calendars(&discovery.calendars, calendar_ids)?;
    let mut result = CalendarQueryResult {
        warnings: discovery.warnings,
        ..CalendarQueryResult::default()
    };

    for calendar in selected {
        let mut query = events_in_calendar(&calendar.path, range)?;
        result.warnings.append(&mut query.warnings);
        for occurrence in query.events {
            result.events.push(CalendarEventOccurrence {
                occurrence,
                calendar_id: calendar.id.clone(),
                calendar_name: calendar.display_name.clone(),
            });
        }
    }
    result.events.sort_by(|left, right| {
        left.occurrence
            .sort_start
            .cmp(&right.occurrence.sort_start)
            .then_with(|| left.calendar_id.cmp(&right.calendar_id))
            .then_with(|| left.occurrence.uid.cmp(&right.occurrence.uid))
    });
    Ok(result)
}

pub fn calendar_event_details(
    root: &Path,
    config: &Path,
    calendar_id: &str,
    uid: &str,
) -> Result<CalendarDetailsResult, io::Error> {
    let discovery = load_calendars(root, config)?;
    let calendar = discovery
        .calendars
        .iter()
        .find(|calendar| calendar.id == calendar_id)
        .ok_or_else(|| not_found(format!("calendar {calendar_id:?} not found")))?;
    let mut result = read_calendar_event_details(&calendar.path, uid)?;
    let mut warnings = discovery.warnings;
    warnings.append(&mut result.warnings);
    Ok(CalendarDetailsResult {
        details: result.details.map(|details| CalendarEventDetails {
            details,
            calendar_id: calendar.id.clone(),
            calendar_name: calendar.display_name.clone(),
        }),
        warnings,
    })
}

fn select_calendars<'a>(
    calendars: &'a [Calendar],
    calendar_ids: &[String],
) -> Result<Vec<&'a Calendar>, io::Error> {
    if calendar_ids.is_empty() {
        return Ok(calendars
            .iter()
            .filter(|calendar| calendar.visible)
            .collect());
    }
    let requested = calendar_ids
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let selected = calendars
        .iter()
        .filter(|calendar| requested.contains(calendar.id.as_str()))
        .collect::<Vec<_>>();
    if selected.len() != requested.len() {
        let known = calendars
            .iter()
            .map(|calendar| calendar.id.as_str())
            .collect::<BTreeSet<_>>();
        if let Some(missing) = requested.iter().find(|id| !known.contains(**id)) {
            return Err(not_found(format!("calendar {missing:?} not found")));
        }
    }
    Ok(selected)
}

fn not_found(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, message)
}
