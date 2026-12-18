use std::{fs, io, path::Path};

use ical::tree::cst::IcalCst;
use jiff::Timestamp;

use super::{
    EventDraft, MutationResult, RootLock,
    cst::mutation_event,
    ensure_timezone, ensure_uid_unused,
    format::{alarm_lines, escape_text, fold_line, recurrence_rule},
    parse_calendar, parse_document, save, validate_calendar, validate_uid,
};
use crate::{
    CalendarError,
    calendars::calendar_path,
    ical_time::{IcalTime, Length, Shape, parse_input, system_zone},
    source::collect_direct_ics_files,
};

pub fn add_event(
    root: &Path,
    calendar_id: &str,
    draft: &EventDraft,
) -> Result<MutationResult, CalendarError> {
    let _lock = RootLock::acquire(root)?;
    validate_uid(&draft.uid)?;
    if draft.summary.trim().is_empty() {
        return Err(CalendarError::EmptyTitle);
    }
    if draft.no_reminder && draft.reminders.is_some() {
        return Err(CalendarError::ConflictingReminderOptions);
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
                .map_err(|error| CalendarError::Invalid(error.to_string()))?;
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
) -> Result<(IcalCst<'static>, Option<(String, i64)>), CalendarError> {
    let (start, end, zone) = if draft.all_day {
        let start = parse_input(&draft.start, &Shape::Date)?;
        let end = parse_input(&draft.end, &Shape::Date)?;
        (start, end, None)
    } else {
        let zone = system_zone()?;
        let shape = Shape::Zoned(zone.clone());
        (
            parse_input(&draft.start, &shape)?,
            parse_input(&draft.end, &shape)?,
            Some(zone),
        )
    };
    match start.length_to(&end)? {
        Length::Days(days) if days <= 0 => return Err(CalendarError::AllDayEndBeforeStart),
        Length::Seconds(seconds) if seconds <= 0 => return Err(CalendarError::EndBeforeStart),
        _ => {}
    }

    let mut lines = vec!["BEGIN:VEVENT".to_owned()];
    lines.push(format!("UID:{}", draft.uid));
    lines.push(format!(
        "DTSTAMP:{}",
        IcalTime::Utc(Timestamp::now()).to_value()
    ));
    lines.push(time_line("DTSTART", &start));
    lines.push(time_line("DTEND", &end));
    lines.push(format!("SUMMARY:{}", escape_text(&draft.summary)));
    if let Some(description) = &draft.description {
        lines.push(format!("DESCRIPTION:{}", escape_text(description)));
    }
    if let Some(location) = &draft.location {
        lines.push(format!("LOCATION:{}", escape_text(location)));
    }
    if let Some(recurrence) = &draft.recurrence {
        let rule = recurrence_rule(recurrence, draft.all_day, zone.as_deref())?;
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
    let timezone = match zone {
        Some(zone) => Some((zone, start.instant()?.as_second())),
        None => None,
    };
    Ok((component, timezone))
}

/// One DTSTART or DTEND content line, with the parameters its shape needs.
fn time_line(name: &str, time: &IcalTime) -> String {
    match time {
        IcalTime::Date(_) => format!("{name};VALUE=DATE:{}", time.to_value()),
        IcalTime::Zoned(_, zone) => format!("{name};TZID={zone}:{}", time.to_value()),
        IcalTime::Floating(_) | IcalTime::Utc(_) => format!("{name}:{}", time.to_value()),
    }
}
