use super::RecurrenceRule;
use crate::{CalendarError, Date, ical_time::IcalTime};

pub(super) fn escape_text(value: &str) -> String {
    value
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace(';', "\\;")
        .replace(',', "\\,")
}

pub(super) fn fold_line(line: &str) -> String {
    let mut folded = String::new();
    let mut octets = 0;
    for character in line.chars() {
        let length = character.len_utf8();
        if octets + length > 75 {
            folded.push_str("\r\n ");
            octets = 1;
        }
        folded.push(character);
        octets += length;
    }
    folded.push_str("\r\n");
    folded
}

pub(super) fn recurrence_rule(
    recurrence: &RecurrenceRule,
    all_day: bool,
    timezone_id: Option<&str>,
) -> Result<String, CalendarError> {
    if recurrence.interval == Some(0) {
        return Err(CalendarError::Invalid(
            "recurrence interval must be positive".into(),
        ));
    }
    if recurrence.count == Some(0) {
        return Err(CalendarError::Invalid(
            "recurrence count must be positive".into(),
        ));
    }
    if recurrence.count.is_some() && recurrence.until.is_some() {
        return Err(CalendarError::Invalid(
            "recurrence COUNT and UNTIL cannot be combined".into(),
        ));
    }
    if !recurrence.weekdays.is_empty() && recurrence.frequency != super::Frequency::Weekly {
        return Err(CalendarError::Invalid(
            "weekdays are only supported for weekly recurrence".into(),
        ));
    }
    let mut parts = vec![format!("FREQ={}", recurrence.frequency.as_ical())];
    if let Some(interval) = recurrence.interval.filter(|interval| *interval != 1) {
        parts.push(format!("INTERVAL={interval}"));
    }
    if !recurrence.weekdays.is_empty() {
        let days = recurrence
            .weekdays
            .iter()
            .map(|day| day.as_ical())
            .collect::<Vec<_>>();
        parts.push(format!("BYDAY={}", days.join(",")));
    }
    if let Some(count) = recurrence.count {
        parts.push(format!("COUNT={count}"));
    }
    if let Some(until) = &recurrence.until {
        let invalid = || CalendarError::InvalidUntilDate(until.clone());
        let date: Date = until.parse().map_err(|_| invalid())?;
        let day = date.to_jiff().ok_or_else(invalid)?;
        let compact = if all_day {
            IcalTime::Date(day).to_value()
        } else {
            let timezone_id = timezone_id.ok_or(CalendarError::TimezoneRequiredForUntil)?;
            let instant = day
                .at(23, 59, 59, 0)
                .in_tz(timezone_id)
                .map_err(|error| CalendarError::InvalidUntilDate(error.to_string()))?
                .timestamp();
            IcalTime::Utc(instant).to_value()
        };
        parts.push(format!("UNTIL={compact}"));
    }
    Ok(parts.join(";"))
}

pub(super) fn alarm_lines(offset: u32) -> Result<Vec<String>, CalendarError> {
    if offset == 0 {
        return Err(CalendarError::Invalid(
            "reminder offsets must be greater than zero".into(),
        ));
    }
    let trigger = format_duration(offset);
    Ok(vec![
        "BEGIN:VALARM".into(),
        "ACTION:DISPLAY".into(),
        "DESCRIPTION:Event reminder".into(),
        format!("TRIGGER:-{trigger}"),
        "END:VALARM".into(),
    ])
}

fn format_duration(seconds: u32) -> String {
    let days = seconds / 86_400;
    let remainder = seconds % 86_400;
    let hours = remainder / 3_600;
    let minutes = (remainder % 3_600) / 60;
    let seconds = remainder % 60;
    let mut duration = String::from("P");
    if days > 0 {
        duration.push_str(&format!("{days}D"));
    }
    if hours > 0 || minutes > 0 || seconds > 0 || days == 0 {
        duration.push('T');
        if hours > 0 {
            duration.push_str(&format!("{hours}H"));
        }
        if minutes > 0 {
            duration.push_str(&format!("{minutes}M"));
        }
        if seconds > 0 || (hours == 0 && minutes == 0) {
            duration.push_str(&format!("{seconds}S"));
        }
    }
    duration
}
