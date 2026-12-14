use super::*;
use jiff::civil::DateTime;

use crate::Date;

pub(super) fn parse_date(value: &str) -> Result<Date, MutationError> {
    value
        .parse::<Date>()
        .map_err(|error| MutationError::Invalid(error.to_string()))
}

pub(super) fn compact_date(value: &str) -> Result<String, MutationError> {
    parse_date(value)?;
    Ok(value.replace('-', ""))
}

pub(super) fn parse_datetime(value: &str) -> Result<DateTime, MutationError> {
    let normalized = if value.len() == 16 {
        format!("{value}:00")
    } else {
        value.to_owned()
    };
    normalized.parse().map_err(|error| {
        MutationError::Invalid(format!("invalid local date-time {value:?}: {error}"))
    })
}

pub(super) fn compact_datetime(value: &str) -> Result<String, MutationError> {
    let value = value.split('.').next().unwrap_or(value);
    let (date, time) = value
        .split_once('T')
        .ok_or_else(|| MutationError::Invalid("invalid local date-time".into()))?;
    if date.len() != 10 || time.len() != 8 {
        return Err(MutationError::Invalid(
            "date-time must have second precision".into(),
        ));
    }
    Ok(format!(
        "{}T{}",
        date.replace('-', ""),
        time.replace(':', "")
    ))
}

pub(super) fn compact_utc(value: &str) -> Result<String, MutationError> {
    let value = value
        .strip_suffix('Z')
        .ok_or_else(|| MutationError::Invalid("system clock did not produce UTC".into()))?;
    compact_datetime(value).map(|value| format!("{value}Z"))
}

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

pub(super) fn invalid_number(error: std::num::ParseIntError) -> MutationError {
    MutationError::Invalid(error.to_string())
}

pub(super) fn parse_ical_duration_seconds(value: &str) -> Result<i64, MutationError> {
    let body = value
        .strip_prefix('P')
        .ok_or_else(|| MutationError::Invalid("invalid RFC 5545 DURATION".into()))?;
    if body.is_empty() || body.ends_with('T') || body.contains('-') || body.contains('+') {
        return Err(MutationError::Invalid("invalid RFC 5545 DURATION".into()));
    }
    let (date_part, time_part) = body.split_once('T').unwrap_or((body, ""));
    if date_part.contains('W') && (!date_part.ends_with('W') || !time_part.is_empty()) {
        return Err(MutationError::Invalid(
            "invalid RFC 5545 week DURATION".into(),
        ));
    }
    let mut seconds = 0_i64;
    if date_part.ends_with('W') {
        let weeks = parse_duration_number(&date_part[..date_part.len() - 1])?;
        seconds = weeks
            .checked_mul(7 * 86_400)
            .ok_or_else(|| MutationError::Invalid("DURATION is too large".into()))?;
    } else if date_part.ends_with('D') {
        let days = parse_duration_number(&date_part[..date_part.len() - 1])?;
        seconds = days
            .checked_mul(86_400)
            .ok_or_else(|| MutationError::Invalid("DURATION is too large".into()))?;
    } else if !date_part.is_empty() {
        return Err(MutationError::Invalid(
            "invalid RFC 5545 date DURATION".into(),
        ));
    }
    let mut remaining = time_part;
    for (unit, multiplier) in [('H', 3_600), ('M', 60), ('S', 1)] {
        if let Some(index) = remaining.find(unit) {
            let digits = &remaining[..index];
            if digits.is_empty() {
                return Err(MutationError::Invalid(
                    "invalid RFC 5545 time DURATION".into(),
                ));
            }
            let unit_seconds = parse_duration_number(digits)?
                .checked_mul(multiplier)
                .ok_or_else(|| MutationError::Invalid("DURATION is too large".into()))?;
            seconds = seconds
                .checked_add(unit_seconds)
                .ok_or_else(|| MutationError::Invalid("DURATION is too large".into()))?;
            remaining = &remaining[index + 1..];
        }
    }
    if !remaining.is_empty() || (date_part.is_empty() && time_part.is_empty()) || seconds <= 0 {
        return Err(MutationError::Invalid(
            "invalid or non-positive RFC 5545 DURATION".into(),
        ));
    }
    Ok(seconds)
}

fn parse_duration_number(value: &str) -> Result<i64, MutationError> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(MutationError::Invalid(
            "invalid RFC 5545 DURATION number".into(),
        ));
    }
    value.parse().map_err(invalid_number)
}

pub(super) fn recurrence_rule(
    recurrence: &RecurrenceRule,
    all_day: bool,
    timezone_id: Option<&str>,
) -> Result<String, MutationError> {
    if !matches!(
        recurrence.frequency.as_str(),
        "DAILY" | "WEEKLY" | "MONTHLY" | "YEARLY"
    ) {
        return Err(MutationError::Invalid(
            "frequency must be daily, weekly, monthly, or yearly".into(),
        ));
    }
    if recurrence.interval == Some(0) {
        return Err(MutationError::Invalid(
            "recurrence interval must be positive".into(),
        ));
    }
    if recurrence.count == Some(0) {
        return Err(MutationError::Invalid(
            "recurrence count must be positive".into(),
        ));
    }
    if recurrence.count.is_some() && recurrence.until.is_some() {
        return Err(MutationError::Invalid(
            "recurrence COUNT and UNTIL cannot be combined".into(),
        ));
    }
    if !recurrence.weekdays.is_empty() && recurrence.frequency != "WEEKLY" {
        return Err(MutationError::Invalid(
            "weekdays are only supported for weekly recurrence".into(),
        ));
    }
    if recurrence
        .weekdays
        .iter()
        .any(|day| !matches!(day.as_str(), "MO" | "TU" | "WE" | "TH" | "FR" | "SA" | "SU"))
    {
        return Err(MutationError::Invalid(
            "weekdays must be MO,TU,WE,TH,FR,SA,SU".into(),
        ));
    }
    let mut parts = vec![format!("FREQ={}", recurrence.frequency)];
    if let Some(interval) = recurrence.interval.filter(|interval| *interval != 1) {
        parts.push(format!("INTERVAL={interval}"));
    }
    if !recurrence.weekdays.is_empty() {
        parts.push(format!("BYDAY={}", recurrence.weekdays.join(",")));
    }
    if let Some(count) = recurrence.count {
        parts.push(format!("COUNT={count}"));
    }
    if let Some(until) = &recurrence.until {
        let compact_date = until.replace('-', "");
        if !valid_until_date(&compact_date) {
            return Err(MutationError::Invalid(
                "--until must be a valid YYYY-MM-DD date".into(),
            ));
        }
        let compact = if all_day {
            compact_date
        } else {
            let timezone_id = timezone_id.ok_or_else(|| {
                MutationError::Invalid("timed recurrence requires a timezone for --until".into())
            })?;
            let local_end = format!("{until}T23:59:59")
                .parse::<DateTime>()
                .map_err(|error| {
                    MutationError::Invalid(format!("invalid --until date: {error}"))
                })?;
            let timestamp = local_end
                .in_tz(timezone_id)
                .map_err(|error| MutationError::Invalid(format!("invalid --until date: {error}")))?
                .timestamp();
            compact_utc(&timestamp.to_string())?
        };
        parts.push(format!("UNTIL={compact}"));
    }
    Ok(parts.join(";"))
}

pub(super) fn alarm_lines(offset: u32) -> Result<Vec<String>, MutationError> {
    if offset == 0 {
        return Err(MutationError::Invalid(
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

fn valid_until_date(value: &str) -> bool {
    if value.len() != 8 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    format!("{}-{}-{}", &value[..4], &value[4..6], &value[6..8])
        .parse::<Date>()
        .is_ok()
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
