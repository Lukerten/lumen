use super::*;

pub(super) fn locate_master(calendar: &IcalCst<'_>, uid: &str) -> Result<usize, MutationError> {
    let matches = calendar
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| match item {
            IcalItem::Component(component)
                if is_event(component)
                    && event_uid(component).as_deref() == Some(uid)
                    && !has_property(component, "RECURRENCE-ID") =>
            {
                Some(index)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    match matches.as_slice() {
        [index] => Ok(*index),
        [] => Err(MutationError::NotFound(uid.to_owned())),
        _ => Err(MutationError::DuplicateUid(uid.to_owned())),
    }
}

pub(super) fn find_exception(
    calendar: &IcalCst<'_>,
    uid: &str,
    recurrence_id: &str,
) -> Option<usize> {
    calendar.items.iter().enumerate().find_map(|(index, item)| {
        let IcalItem::Component(component) = item else {
            return None;
        };
        (is_event(component)
            && event_uid(component).as_deref() == Some(uid)
            && property_value(component, "RECURRENCE-ID").as_deref() == Some(recurrence_id))
        .then_some(index)
    })
}

pub(super) fn has_range(event: &IcalCst<'_>) -> bool {
    event.items.iter().any(|item| match item {
        IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case("RECURRENCE-ID") => line
            .params
            .iter()
            .any(|param| param.name.get().eq_ignore_ascii_case("RANGE")),
        _ => false,
    })
}

pub(super) fn select_scope(
    recurring: bool,
    recurrence_id: Option<&str>,
    scope: Option<RecurrenceScope>,
) -> Result<SelectedScope<'_>, MutationError> {
    if !recurring {
        if recurrence_id.is_some() || scope.is_some() {
            return Err(MutationError::Invalid(
                "recurrence options were supplied for a non-recurring event".into(),
            ));
        }
        return Ok(SelectedScope::All);
    }
    let scope = scope.ok_or_else(|| {
        MutationError::Invalid("recurring events require --scope all|upcoming|instance".into())
    })?;
    match (scope, recurrence_id) {
        (RecurrenceScope::All, None) => Ok(SelectedScope::All),
        (RecurrenceScope::All, Some(_)) => Err(MutationError::Invalid(
            "--recurrence-id is only valid with upcoming or instance scope".into(),
        )),
        (RecurrenceScope::Upcoming, Some(id)) if !id.trim().is_empty() => {
            Ok(SelectedScope::Upcoming(id))
        }
        (RecurrenceScope::Instance, Some(id)) if !id.trim().is_empty() => {
            Ok(SelectedScope::Instance(id))
        }
        (RecurrenceScope::Upcoming | RecurrenceScope::Instance, _) => Err(MutationError::Invalid(
            "--recurrence-id is required for upcoming and instance scopes".into(),
        )),
    }
}

pub(super) fn clone_exception(
    master: &IcalCst<'_>,
    recurrence_id: &str,
    upcoming: bool,
) -> Result<IcalCst<'static>, MutationError> {
    let mut event = master.clone().into_static();
    let start_line = event
        .items
        .iter()
        .find_map(|item| match item {
            IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case("DTSTART") => {
                Some(line.clone())
            }
            _ => None,
        })
        .ok_or_else(|| MutationError::Invalid("recurring event has no DTSTART".into()))?;
    if start_line.value.decode().len() < 8 || recurrence_id.len() < 8 {
        return Err(MutationError::Invalid("invalid recurrence ID".into()));
    }
    let start_value = start_line.value.decode();
    let start_date = compact_date_prefix(&start_value)?;
    let recurrence_date = compact_date_prefix(recurrence_id)?;
    let day_delta = day_delta(start_date, recurrence_date)?;
    remove_properties(
        &mut event,
        &["RRULE", "RDATE", "EXDATE", "EXRULE", "RECURRENCE-ID"],
    );
    set_property_value(&mut event, "DTSTART", recurrence_id)?;
    set_property_value(
        &mut event,
        "DTSTAMP",
        &compact_utc(&Timestamp::now().to_string())?,
    )?;
    if let Some(end) = property_value(&event, "DTEND") {
        let shifted_end = shift_date_prefix(&end, day_delta)?;
        set_property_value(&mut event, "DTEND", &shifted_end)?;
    }
    start_line_for_recurrence(&mut event, start_line, recurrence_id, upcoming)?;
    Ok(event)
}

pub(super) fn start_line_for_recurrence<'a>(
    event: &mut IcalCst<'a>,
    mut start_line: ical::tree::line::IcalLine<'a>,
    recurrence_id: &str,
    upcoming: bool,
) -> Result<(), MutationError> {
    start_line.name.set("RECURRENCE-ID");
    start_line.value.set(&[recurrence_id]);
    start_line
        .params
        .retain(|parameter| !parameter.name.get().eq_ignore_ascii_case("RANGE"));
    if upcoming {
        start_line
            .params
            .push(ical::tree::param::node::IcalParamNode::parse(
                "RANGE=THISANDFUTURE",
            ));
    }
    event.push_line(start_line);
    Ok(())
}

pub(super) fn set_recurrence_range(
    event: &mut IcalCst<'_>,
    upcoming: bool,
) -> Result<(), MutationError> {
    let line = event
        .items
        .iter_mut()
        .find_map(|item| match item {
            IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case("RECURRENCE-ID") => {
                Some(line)
            }
            _ => None,
        })
        .ok_or_else(|| MutationError::Invalid("exception is missing RECURRENCE-ID".into()))?;
    line.params
        .retain(|parameter| !parameter.name.get().eq_ignore_ascii_case("RANGE"));
    if upcoming {
        line.params
            .push(ical::tree::param::node::IcalParamNode::parse(
                "RANGE=THISANDFUTURE",
            ));
    }
    Ok(())
}

pub(super) fn add_exdate(
    master: &mut IcalCst<'_>,
    recurrence_id: &str,
) -> Result<(), MutationError> {
    if master.items.iter().any(|item| match item {
        IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case("EXDATE") => line
            .value
            .decode_list()
            .iter()
            .any(|value| value == recurrence_id),
        _ => false,
    }) {
        return Ok(());
    }
    let mut line = master
        .items
        .iter()
        .find_map(|item| match item {
            IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case("DTSTART") => {
                Some(line.clone())
            }
            _ => None,
        })
        .ok_or_else(|| MutationError::Invalid("recurring event has no DTSTART".into()))?;
    line.name.set("EXDATE");
    line.value.set(&[recurrence_id]);
    master.push_line(line);
    Ok(())
}

pub(super) fn day_delta(start: &str, recurrence_id: &str) -> Result<i64, MutationError> {
    Ok(days_since_epoch(recurrence_id)? - days_since_epoch(start)?)
}

pub(super) fn shift_date_prefix(value: &str, days: i64) -> Result<String, MutationError> {
    if value.len() < 8 || !value.as_bytes()[..8].iter().all(u8::is_ascii_digit) {
        return Err(MutationError::Invalid(
            "unsupported iCalendar date value".into(),
        ));
    }
    let current = days_since_epoch(&value[..8])?;
    let (year, month, day) = civil_from_days(current + days)?;
    Ok(format!("{year:04}{month:02}{day:02}{}", &value[8..]))
}

pub(super) fn days_since_epoch(value: &str) -> Result<i64, MutationError> {
    if value.len() != 8 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(MutationError::Invalid(
            "recurrence ID must use YYYYMMDD or YYYYMMDDTHHMMSS form".into(),
        ));
    }
    let year = value[0..4].parse::<i64>().map_err(invalid_number)?;
    let month = value[4..6].parse::<i64>().map_err(invalid_number)?;
    let day = value[6..8].parse::<i64>().map_err(invalid_number)?;
    let date = format!("{year:04}-{month:02}-{day:02}");
    parse_date(&date)?;
    let mut y = year;
    y -= i64::from(month <= 2);
    let era = y.div_euclid(400);
    let year_of_era = y - era * 400;
    let adjusted_month = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * adjusted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    Ok(era * 146097 + day_of_era)
}

pub(super) fn compact_date_prefix(value: &str) -> Result<&str, MutationError> {
    if value.len() < 8 || !value.as_bytes()[..8].iter().all(u8::is_ascii_digit) {
        return Err(MutationError::Invalid(
            "recurrence ID must begin with a compact YYYYMMDD date".into(),
        ));
    }
    Ok(&value[..8])
}

pub(super) fn civil_from_days(days: i64) -> Result<(i64, i64, i64), MutationError> {
    let era = days.div_euclid(146097);
    let day_of_era = days - era * 146097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    if !(1..=9999).contains(&year) {
        return Err(MutationError::Invalid(
            "date outside supported RFC 5545 range".into(),
        ));
    }
    Ok((year, month, day))
}
