use super::*;

pub(super) fn move_component(
    event: &mut IcalCst<'_>,
    new_start: &str,
    new_end: Option<&str>,
) -> Result<Option<(String, i64)>, MutationError> {
    let start_line = property_line(event, "DTSTART")
        .ok_or_else(|| MutationError::Invalid("event has no DTSTART".into()))?;
    let old_start = start_line.value.decode().into_owned();
    let tzid: Option<String> = start_line.params.iter().find_map(|parameter| {
        if !parameter.name.get().eq_ignore_ascii_case("TZID") {
            return None;
        }
        parameter
            .values
            .first()
            .map(|value| value.get().trim_matches('"').to_owned())
    });
    let old_end = property_value(event, "DTEND");
    let duration_value = property_value(event, "DURATION");
    let duration_seconds = duration_value
        .as_deref()
        .map(parse_ical_duration_seconds)
        .transpose()?;
    let was_all_day = old_start.len() == 8;
    let is_all_day = !new_start.contains('T');

    if was_all_day && !is_all_day {
        let end = new_end.ok_or_else(|| {
            MutationError::Invalid(
                "moving an all-day event to timed requires an explicit --end".into(),
            )
        })?;
        let zone = TimeZone::try_system().map_err(|error| {
            MutationError::Invalid(format!("system timezone unavailable: {error}"))
        })?;
        let timezone_id = zone
            .iana_name()
            .ok_or_else(|| MutationError::Invalid("system timezone has no IANA identifier".into()))?
            .to_owned();
        let start = parse_datetime(new_start)?;
        let end = parse_datetime(end)?;
        let start_zoned = start
            .in_tz(&timezone_id)
            .map_err(|error| MutationError::Invalid(error.to_string()))?;
        let end_zoned = end
            .in_tz(&timezone_id)
            .map_err(|error| MutationError::Invalid(error.to_string()))?;
        if end_zoned.timestamp() <= start_zoned.timestamp() {
            return Err(MutationError::Invalid("--end must be after --start".into()));
        }
        set_timed_property(
            event,
            "DTSTART",
            &compact_datetime(&start.to_string())?,
            &timezone_id,
        )?;
        set_timed_property(
            event,
            "DTEND",
            &compact_datetime(&end.to_string())?,
            &timezone_id,
        )?;
        return Ok(Some((timezone_id, start_zoned.timestamp().as_second())));
    }

    if !was_all_day && is_all_day {
        let end = new_end.ok_or_else(|| {
            MutationError::Invalid(
                "moving a timed event to all-day requires an explicit exclusive --end".into(),
            )
        })?;
        let start = compact_date(new_start)?;
        let end = compact_date(end)?;
        if day_delta(&start, &end)? <= 0 {
            return Err(MutationError::Invalid(
                "all-day end date must be later than start date".into(),
            ));
        }
        set_date_property(event, "DTSTART", &start)?;
        remove_properties(event, &["DURATION"]);
        set_date_property(event, "DTEND", &end)?;
        return Ok(None);
    }

    if was_all_day {
        let new_start = compact_date(new_start)?;
        let length = match old_end.as_deref() {
            Some(old_end) => day_delta(&old_start, old_end)?,
            None => match duration_seconds {
                Some(seconds) if seconds % 86_400 == 0 => seconds / 86_400,
                Some(_) => {
                    return Err(MutationError::Invalid(
                        "all-day DURATION must be a whole number of days".into(),
                    ));
                }
                None => 1,
            },
        };
        if length <= 0 {
            return Err(MutationError::Invalid(
                "all-day DTEND must be exclusive and later than DTSTART".into(),
            ));
        }
        let end = match new_end {
            Some(end) => compact_date(end)?,
            None => shift_date_prefix(&new_start, length)?,
        };
        if day_delta(&new_start, &end)? <= 0 {
            return Err(MutationError::Invalid(
                "all-day end date must be later than start date".into(),
            ));
        }
        set_property_value(event, "DTSTART", &new_start)?;
        if old_end.is_some() || new_end.is_some() {
            remove_properties(event, &["DURATION"]);
            set_or_insert_property(event, "DTEND", &end)?;
        }
        return Ok(None);
    }

    let has_end = old_end.is_some();
    let has_duration = duration_seconds.is_some();
    let old_end = old_end.unwrap_or_else(|| old_start.clone());
    if let Some(tzid) = tzid {
        let old_start_instant = zoned_instant(&old_start, &tzid)?;
        let old_end_instant = zoned_instant(&old_end, &tzid)?;
        let start = parse_datetime(new_start)?;
        let start_instant = start
            .in_tz(&tzid)
            .map_err(|error| {
                MutationError::Invalid(format!("invalid start in TZID {tzid:?}: {error}"))
            })?
            .timestamp();
        if !has_end && !has_duration && new_end.is_none() {
            set_property_value(event, "DTSTART", &compact_datetime(&start.to_string())?)?;
            return Ok(None);
        }
        let end = match new_end {
            Some(value) => {
                let end = parse_datetime(value)?;
                let end_instant = end
                    .in_tz(&tzid)
                    .map_err(|error| {
                        MutationError::Invalid(format!("invalid end in TZID {tzid:?}: {error}"))
                    })?
                    .timestamp();
                if end_instant <= start_instant {
                    return Err(MutationError::Invalid("--end must be after --start".into()));
                }
                end
            }
            None if let Some(duration) = duration_seconds => start_instant
                .checked_add(jiff::Span::new().seconds(duration))
                .map_err(|error| MutationError::Invalid(error.to_string()))?
                .in_tz(&tzid)
                .map_err(|error| MutationError::Invalid(error.to_string()))?
                .datetime(),
            None => {
                let duration = old_end_instant.as_second() - old_start_instant.as_second();
                if duration <= 0 {
                    return Err(MutationError::Invalid(
                        "stored event duration is not positive".into(),
                    ));
                }
                start_instant
                    .checked_add(jiff::Span::new().seconds(duration))
                    .map_err(|error| MutationError::Invalid(error.to_string()))?
                    .in_tz(&tzid)
                    .map_err(|error| MutationError::Invalid(error.to_string()))?
                    .datetime()
            }
        };
        set_property_value(event, "DTSTART", &compact_datetime(&start.to_string())?)?;
        if has_end || has_duration || new_end.is_some() {
            remove_properties(event, &["DURATION"]);
            set_or_insert_property(event, "DTEND", &compact_datetime(&end.to_string())?)?;
        }
        return Ok(None);
    }

    if old_start.ends_with('Z') {
        let old_start_instant = parse_utc_ical(&old_start)?;
        let old_end_instant = parse_utc_ical(&old_end)?;
        let start_instant = parse_utc_input(new_start)?;
        if !has_end && !has_duration && new_end.is_none() {
            set_property_value(event, "DTSTART", &compact_utc(&start_instant.to_string())?)?;
            return Ok(None);
        }
        let end_instant = match new_end {
            Some(value) => parse_utc_input(value)?,
            None if let Some(duration) = duration_seconds => start_instant
                .checked_add(jiff::Span::new().seconds(duration))
                .map_err(|error| MutationError::Invalid(error.to_string()))?,
            None => start_instant
                .checked_add(
                    jiff::Span::new()
                        .seconds(old_end_instant.as_second() - old_start_instant.as_second()),
                )
                .map_err(|error| MutationError::Invalid(error.to_string()))?,
        };
        if end_instant <= start_instant {
            return Err(MutationError::Invalid("--end must be after --start".into()));
        }
        set_property_value(event, "DTSTART", &compact_utc(&start_instant.to_string())?)?;
        if has_end || has_duration || new_end.is_some() {
            remove_properties(event, &["DURATION"]);
            set_or_insert_property(event, "DTEND", &compact_utc(&end_instant.to_string())?)?;
        }
        return Ok(None);
    }

    let old_start_seconds = local_epoch(&old_start)?;
    let old_end_seconds = local_epoch(&old_end)?;
    let start_seconds = local_epoch(&iso_to_compact_local(new_start)?)?;
    if !has_end && !has_duration && new_end.is_none() {
        set_property_value(event, "DTSTART", &local_from_epoch(start_seconds))?;
        return Ok(None);
    }
    let end_seconds = match new_end {
        Some(value) => local_epoch(&iso_to_compact_local(value)?)?,
        None if let Some(duration) = duration_seconds => start_seconds + duration,
        None => start_seconds + (old_end_seconds - old_start_seconds),
    };
    if end_seconds <= start_seconds {
        return Err(MutationError::Invalid("--end must be after --start".into()));
    }
    set_property_value(event, "DTSTART", &local_from_epoch(start_seconds))?;
    if has_end || has_duration || new_end.is_some() {
        remove_properties(event, &["DURATION"]);
        set_or_insert_property(event, "DTEND", &local_from_epoch(end_seconds))?;
    }
    Ok(None)
}

pub(super) fn property_line<'a, 'b>(
    event: &'a IcalCst<'b>,
    name: &str,
) -> Option<&'a ical::tree::line::IcalLine<'b>> {
    event.items.iter().find_map(|item| match item {
        IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case(name) => Some(line),
        _ => None,
    })
}

pub(super) fn zoned_instant(value: &str, tzid: &str) -> Result<Timestamp, MutationError> {
    parse_datetime(&ical_to_iso_local(value)?)?
        .in_tz(tzid)
        .map(|zoned| zoned.timestamp())
        .map_err(|error| MutationError::Invalid(format!("cannot resolve TZID {tzid:?}: {error}")))
}

pub(super) fn parse_utc_ical(value: &str) -> Result<Timestamp, MutationError> {
    ical_to_iso_utc(value)?
        .parse()
        .map_err(|error| MutationError::Invalid(format!("invalid stored UTC date-time: {error}")))
}

pub(super) fn parse_utc_input(value: &str) -> Result<Timestamp, MutationError> {
    if !value.ends_with('Z') {
        return Err(MutationError::Invalid(
            "UTC events require --start/--end values ending in Z".into(),
        ));
    }
    value.parse().map_err(|error| {
        MutationError::Invalid(format!("invalid UTC date-time {value:?}: {error}"))
    })
}

pub(super) fn ical_to_iso_local(value: &str) -> Result<String, MutationError> {
    if value.len() != 15 || value.as_bytes().get(8) != Some(&b'T') {
        return Err(MutationError::Invalid(
            "expected YYYYMMDDTHHMMSS iCalendar local date-time".into(),
        ));
    }
    Ok(format!(
        "{}-{}-{}T{}:{}:{}",
        &value[..4],
        &value[4..6],
        &value[6..8],
        &value[9..11],
        &value[11..13],
        &value[13..15]
    ))
}

pub(super) fn ical_to_iso_utc(value: &str) -> Result<String, MutationError> {
    let local = value
        .strip_suffix('Z')
        .ok_or_else(|| MutationError::Invalid("expected UTC date-time".into()))?;
    Ok(format!("{}Z", ical_to_iso_local(local)?))
}

pub(super) fn iso_to_compact_local(value: &str) -> Result<String, MutationError> {
    compact_datetime(&parse_datetime(value)?.to_string())
}

pub(super) fn local_epoch(value: &str) -> Result<i64, MutationError> {
    let date = compact_date_prefix(value)?;
    let days = days_since_epoch(date)?;
    if value.len() == 8 {
        return Ok(days * 86_400);
    }
    if value.len() != 15 || value.as_bytes()[8] != b'T' {
        return Err(MutationError::Invalid("invalid floating date-time".into()));
    }
    let hour = value[9..11].parse::<i64>().map_err(invalid_number)?;
    let minute = value[11..13].parse::<i64>().map_err(invalid_number)?;
    let second = value[13..15].parse::<i64>().map_err(invalid_number)?;
    if hour > 23 || minute > 59 || second > 60 {
        return Err(MutationError::Invalid(
            "invalid floating time of day".into(),
        ));
    }
    Ok(days * 86_400 + hour * 3600 + minute * 60 + second)
}

pub(super) fn local_from_epoch(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let second_of_day = seconds.rem_euclid(86_400);
    let (year, month, day) =
        civil_from_days(days).expect("supported event dates stay in RFC range");
    let hour = second_of_day / 3600;
    let minute = second_of_day % 3600 / 60;
    let second = second_of_day % 60;
    format!("{year:04}{month:02}{day:02}T{hour:02}{minute:02}{second:02}")
}
