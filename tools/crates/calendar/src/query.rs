use std::collections::BTreeSet;

use crate::{
    Calendar, CalendarDetailsResult, CalendarError, CalendarEventDetails, CalendarEventOccurrence,
    CalendarQueryResult, DateRange, details::calendar_event_details as read_calendar_event_details,
    events::events_in_calendar,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CalendarFilter {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub include_hidden: bool,
}

/// Events of the calendars matching `filter`. Hidden calendars are excluded
/// unless `filter.include_hidden` is set.
pub fn events_in_calendars(
    calendars: &[Calendar],
    range: DateRange,
    filter: &CalendarFilter,
) -> Result<CalendarQueryResult, CalendarError> {
    let selected = select_calendars(calendars, filter)?;
    let mut result = CalendarQueryResult::default();

    for calendar in selected {
        let mut query = events_in_calendar(&calendar.path, range)?;
        result.warnings.append(&mut query.warnings);
        for occurrence in query.events {
            result.events.push(CalendarEventOccurrence {
                occurrence,
                calendar_id: calendar.id.clone(),
                calendar_name: calendar.display_name.clone(),
                color_slot: calendar.color_slot().to_owned(),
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
    calendars: &[Calendar],
    calendar_id: &str,
    uid: &str,
) -> Result<CalendarDetailsResult, CalendarError> {
    let calendar = calendars
        .iter()
        .find(|calendar| calendar.id == calendar_id)
        .ok_or_else(|| CalendarError::CalendarNotFound(calendar_id.to_owned()))?;
    let result = read_calendar_event_details(&calendar.path, uid)?;
    Ok(CalendarDetailsResult {
        details: result.details.map(|details| CalendarEventDetails {
            details,
            calendar_id: calendar.id.clone(),
            calendar_name: calendar.display_name.clone(),
        }),
        warnings: result.warnings,
    })
}

fn select_calendars<'a>(
    calendars: &'a [Calendar],
    filter: &CalendarFilter,
) -> Result<Vec<&'a Calendar>, CalendarError> {
    let known = calendars
        .iter()
        .map(|calendar| calendar.id.as_str())
        .collect::<BTreeSet<_>>();
    for id in filter.include.iter().chain(&filter.exclude) {
        if !known.contains(id.as_str()) {
            return Err(CalendarError::CalendarNotFound(id.clone()));
        }
    }
    let included = filter
        .include
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let excluded = filter
        .exclude
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    Ok(calendars
        .iter()
        .filter(|calendar| {
            (included.is_empty() || included.contains(calendar.id.as_str()))
                && !excluded.contains(calendar.id.as_str())
                && (filter.include_hidden || calendar.visible)
        })
        .collect())
}
