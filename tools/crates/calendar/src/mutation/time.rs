use ical::tree::cst::IcalCst;

use super::cst::{property_value, remove_properties, set_time_property, time_property};
use crate::{
    CalendarError,
    ical_time::{IcalTime, Length, Shape, duration_seconds, parse_input, system_zone},
};

/// Moves DTSTART (and DTEND) to `new_start`/`new_end`, keeping the event's length unless an
/// end is given. Returns the zone and anchor when the event became timed, so the caller can
/// make sure its VTIMEZONE exists.
pub(super) fn move_component(
    event: &mut IcalCst<'_>,
    new_start: &str,
    new_end: Option<&str>,
) -> Result<Option<(String, i64)>, CalendarError> {
    let old_start = time_property(event, "DTSTART")?
        .ok_or_else(|| CalendarError::Invalid("event has no DTSTART".into()))?;
    let old_end = time_property(event, "DTEND")?;
    let duration = property_value(event, "DURATION")
        .as_deref()
        .map(duration_seconds)
        .transpose()?;
    let all_day_input = !new_start.contains('T');
    let changes_kind = matches!(old_start, IcalTime::Date(_)) != all_day_input;

    // Moving between all-day and timed takes the zone from the system.
    let shape = match (&old_start, all_day_input) {
        (_, true) => Shape::Date,
        (IcalTime::Date(_), false) => Shape::Zoned(system_zone()?),
        (time, false) => time.shape(),
    };
    let start = parse_input(new_start, &shape)?;
    let explicit_end = new_end
        .map(|value| parse_input(value, &shape))
        .transpose()?;
    let write_end = explicit_end.is_some() || old_end.is_some() || duration.is_some();

    let end = match explicit_end {
        Some(end) => Some(end),
        None if changes_kind => return Err(CalendarError::ExplicitEndRequired),
        None => match stored_length(&old_start, old_end.as_ref(), duration)? {
            Some(length) => Some(start.shifted(length)?),
            None if all_day_input => Some(start.shifted(Length::Days(1))?),
            None => None,
        },
    };
    if let Some(end) = &end {
        match start.length_to(end)? {
            Length::Days(days) if days <= 0 => return Err(CalendarError::AllDayEndBeforeStart),
            Length::Seconds(seconds) if seconds <= 0 => return Err(CalendarError::EndBeforeStart),
            _ => {}
        }
    }

    set_time_property(event, "DTSTART", &start)?;
    if let (true, Some(end)) = (write_end, &end) {
        remove_properties(event, &["DURATION"]);
        set_time_property(event, "DTEND", end)?;
    }

    if changes_kind && matches!(start, IcalTime::Zoned(..)) {
        let anchor = start.instant()?.as_second();
        if let Some(zone) = start.tzid() {
            return Ok(Some((zone.to_owned(), anchor)));
        }
    }
    Ok(None)
}

/// The length the event already has: its stored DURATION, or the span to its stored DTEND.
fn stored_length(
    start: &IcalTime,
    end: Option<&IcalTime>,
    duration: Option<i64>,
) -> Result<Option<Length>, CalendarError> {
    match (duration, end) {
        (Some(seconds), _) => match start {
            IcalTime::Date(_) if seconds % 86_400 == 0 => Ok(Some(Length::Days(seconds / 86_400))),
            IcalTime::Date(_) => Err(CalendarError::Invalid(
                "all-day DURATION must be a whole number of days".into(),
            )),
            _ => Ok(Some(Length::Seconds(seconds))),
        },
        (None, Some(end)) => start.length_to(end).map(Some),
        (None, None) => Ok(None),
    }
}
