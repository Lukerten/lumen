use super::*;
use jiff::{Timestamp, tz::TimeZone};

pub fn add_event(
    root: &Path,
    calendar_id: &str,
    draft: &EventDraft,
) -> Result<MutationResult, MutationError> {
    let _lock = RootLock::acquire(root)?;
    validate_uid(&draft.uid)?;
    if draft.summary.trim().is_empty() {
        return Err(MutationError::Invalid("--title must not be empty".into()));
    }
    if draft.no_reminder && draft.reminders.is_some() {
        return Err(MutationError::Invalid(
            "--no-reminder cannot be combined with configured reminders".into(),
        ));
    }
    ensure_uid_unused(root, &draft.uid)?;

    let directory = calendar_path(root, calendar_id)?;
    let files = collect_direct_ics_files(&directory)?;
    let path = files
        .first()
        .cloned()
        .unwrap_or_else(|| directory.join("events.ics"));
    let original = match fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    let mut calendar = match original.as_deref() {
        Some(bytes) => parse_calendar(bytes, &path)?,
        None => {
            let mut calendar = IcalCst::v2();
            calendar
                .push_raw("PRODID:-//Lumen//Lumen Calendar//EN")
                .map_err(|error| MutationError::Invalid(error.to_string()))?;
            calendar
        }
    };

    let (event, timezone) = make_event(draft)?;
    let event_result = mutation_event(&event);
    if let Some((timezone_id, anchor)) = timezone {
        ensure_timezone(&mut calendar, &timezone_id, anchor)?;
    }
    calendar.push_component(event);
    validate_calendar(&calendar, &path)?;
    save(&path, original.as_deref(), &calendar.to_bytes())?;

    Ok(MutationResult {
        calendar_id: calendar_id.to_owned(),
        uid: draft.uid.clone(),
        path,
        event: Some(event_result),
        warnings: Vec::new(),
    })
}

fn make_event(
    draft: &EventDraft,
) -> Result<(IcalCst<'static>, Option<(String, i64)>), MutationError> {
    let mut lines = vec!["BEGIN:VEVENT".to_owned()];
    let stamp = Timestamp::now().to_string();
    lines.push(format!("UID:{}", draft.uid));
    lines.push(format!("DTSTAMP:{}", compact_utc(&stamp)?));
    let timezone = if draft.all_day {
        let start = parse_date(&draft.start)?;
        let end = parse_date(&draft.end)?;
        if start >= end {
            return Err(MutationError::Invalid(
                "all-day --end must be later than --start (exclusive end date)".into(),
            ));
        }
        lines.push(format!(
            "DTSTART;VALUE=DATE:{}",
            compact_date(&draft.start)?
        ));
        lines.push(format!("DTEND;VALUE=DATE:{}", compact_date(&draft.end)?));
        None
    } else {
        let system_zone = TimeZone::try_system().map_err(|error| {
            MutationError::Invalid(format!("system timezone unavailable: {error}"))
        })?;
        let timezone_id = system_zone
            .iana_name()
            .ok_or_else(|| MutationError::Invalid("system timezone has no IANA identifier".into()))?
            .to_owned();
        let start = parse_datetime(&draft.start)?;
        let end = parse_datetime(&draft.end)?;
        let start_zoned = start
            .in_tz(&timezone_id)
            .map_err(|error| MutationError::Invalid(format!("invalid start time: {error}")))?;
        let end_zoned = end
            .in_tz(&timezone_id)
            .map_err(|error| MutationError::Invalid(format!("invalid end time: {error}")))?;
        if end_zoned.timestamp() <= start_zoned.timestamp() {
            return Err(MutationError::Invalid("--end must be after --start".into()));
        }
        let start_value = compact_datetime(&start.to_string())?;
        let end_value = compact_datetime(&end.to_string())?;
        lines.push(format!("DTSTART;TZID={timezone_id}:{start_value}"));
        lines.push(format!("DTEND;TZID={timezone_id}:{end_value}"));
        Some((timezone_id, start_zoned.timestamp().as_second()))
    };
    lines.push(format!("SUMMARY:{}", escape_text(&draft.summary)));
    if let Some(description) = &draft.description {
        lines.push(format!("DESCRIPTION:{}", escape_text(description)));
    }
    if let Some(location) = &draft.location {
        lines.push(format!("LOCATION:{}", escape_text(location)));
    }
    if let Some(recurrence) = &draft.recurrence {
        let rule = recurrence_rule(
            recurrence,
            draft.all_day,
            timezone
                .as_ref()
                .map(|(timezone_id, _)| timezone_id.as_str()),
        )?;
        lines.push(format!("RRULE:{rule}"));
    }
    for offset in draft.reminders.as_deref().unwrap_or_default() {
        lines.extend(alarm_lines(*offset)?);
    }
    if draft.no_reminder {
        lines.push("X-LUMEN-NO-REMINDER:TRUE".into());
    }
    lines.push("END:VEVENT".into());
    let text = lines.iter().map(|line| fold_line(line)).collect::<String>();
    let component = parse_document(text.as_bytes(), "event")?.into_static();
    Ok((component, timezone))
}
