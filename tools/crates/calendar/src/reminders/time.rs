use super::*;
use ical::value::IcalValue;
use jiff::tz::TimeZone;

pub(super) fn timezone_id(component: &ical::component::IcalComponent<'_>) -> Option<String> {
    component
        .props
        .iter()
        .find(|property| &*property.name == "DTSTART")?
        .params
        .iter()
        .find_map(|parameter| match parameter {
            IcalParam::TzId(timezone) => Some(timezone.to_string()),
            _ => None,
        })
}

pub(super) fn local_datetime(seconds: i64, zone: Option<&IcalTz>) -> IcalRecurDateTime {
    zone.map_or_else(
        || IcalRecurDateTime::from_seconds(seconds),
        |zone| zone.local(seconds),
    )
}

pub(super) fn all_day_midnight(date: Date) -> Result<i64, std::io::Error> {
    let zone = TimeZone::try_system().map_err(std::io::Error::other)?;
    let timezone_id = zone
        .iana_name()
        .ok_or_else(|| std::io::Error::other("system timezone has no IANA identifier"))?;
    let local_date = date
        .to_string()
        .parse::<jiff::civil::Date>()
        .map_err(std::io::Error::other)?;
    let midnight = local_date
        .at(0, 0, 0, 0)
        .in_tz(timezone_id)
        .map_err(std::io::Error::other)?;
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
