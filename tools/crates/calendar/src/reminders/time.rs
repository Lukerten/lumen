use ical::{recur::IcalRecurDateTime, value::IcalValue};

use crate::{CalendarError, Date, ical_time::system_zone};

/// The instant at which an all-day event starts: local midnight in the system zone.
pub(super) fn all_day_midnight(date: Date) -> Result<i64, CalendarError> {
    let zone = system_zone()?;
    let day = date
        .to_jiff()
        .ok_or_else(|| CalendarError::InvalidDate(date.to_string()))?;
    let midnight = day
        .at(0, 0, 0, 0)
        .in_tz(&zone)
        .map_err(|error| CalendarError::Invalid(error.to_string()))?;
    Ok(midnight.timestamp().as_second())
}

pub(super) fn context_for(
    component: &ical::component::IcalComponent<'_>,
    occurrence: Option<IcalRecurDateTime>,
) -> String {
    let date_only = is_all_day(component);
    let datetime = occurrence.or_else(|| start_datetime(component));
    datetime.map_or_else(
        || "event time unavailable".into(),
        |datetime| local_context(datetime, date_only),
    )
}

fn start_datetime(component: &ical::component::IcalComponent<'_>) -> Option<IcalRecurDateTime> {
    component
        .props
        .iter()
        .find(|property| &*property.name == "DTSTART")
        .and_then(|property| match &property.value {
            IcalValue::Date(value) => IcalRecurDateTime::parse(&value.0).ok(),
            IcalValue::DateTime(value) => IcalRecurDateTime::parse(&value.0).ok(),
            _ => None,
        })
}

fn is_all_day(component: &ical::component::IcalComponent<'_>) -> bool {
    component
        .props
        .iter()
        .find(|property| &*property.name == "DTSTART")
        .is_some_and(|property| matches!(property.value, IcalValue::Date(_)))
}

pub(super) fn local_context(datetime: IcalRecurDateTime, date_only: bool) -> String {
    if date_only {
        format!(
            "{:04}-{:02}-{:02}",
            datetime.year, datetime.month, datetime.day
        )
    } else {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            datetime.year, datetime.month, datetime.day, datetime.hour, datetime.minute
        )
    }
}
