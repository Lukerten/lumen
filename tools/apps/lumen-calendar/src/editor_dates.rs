//! Date and time text conversions behind the editor's pure callbacks. Dates are
//! "YYYY-MM-DD" and times "HH:MM". The fields pass incomplete values while the user types,
//! so the text functions deliberately map unparsable input to empty text, zero or `false`
//! instead of an error; `draft::validate` is what rejects such values on save.

use jiff::civil::{Date, DateTime, Time};

use crate::period::add_days;

pub const MINUTES_PER_DAY: i32 = 24 * 60;

/// The digits a segmented date field shows; empty for an invalid date.
#[derive(Debug, Default, PartialEq)]
pub struct DateSegments {
    pub day: String,
    pub month: String,
    pub year: String,
}

/// The digits a segmented time field shows; empty for an invalid time.
#[derive(Debug, Default, PartialEq)]
pub struct TimeSegments {
    pub hour: String,
    pub minute: String,
}

/// A stored event range as editor fields: end date inclusive, times empty for all-day events.
#[derive(Debug, Default, PartialEq)]
pub struct EditorRange {
    pub start_date: String,
    pub start_time: String,
    pub end_date: String,
    pub end_time: String,
}

pub fn parse_date(text: &str) -> Option<Date> {
    text.parse().ok()
}

/// Parses exactly "HH:MM", the format the time field produces.
pub fn parse_time(text: &str) -> Option<Time> {
    let (hour, minute) = text.split_once(':')?;
    if hour.len() != 2 || minute.len() != 2 {
        return None;
    }
    Time::new(hour.parse().ok()?, minute.parse().ok()?, 0, 0).ok()
}

pub fn days_between(from: &str, to: &str) -> i32 {
    match (parse_date(from), parse_date(to)) {
        (Some(from), Some(to)) => (to - from).get_days(),
        _ => 0,
    }
}

pub fn is_valid_date(text: &str) -> bool {
    parse_date(text).is_some()
}

pub fn date_segments(text: &str) -> DateSegments {
    let Some(date) = parse_date(text) else {
        return DateSegments::default();
    };
    DateSegments {
        day: format!("{:02}", date.day()),
        month: format!("{:02}", date.month()),
        year: format!("{:04}", date.year()),
    }
}

pub fn time_segments(text: &str) -> TimeSegments {
    let Some(time) = parse_time(text) else {
        return TimeSegments::default();
    };
    TimeSegments {
        hour: format!("{:02}", time.hour()),
        minute: format!("{:02}", time.minute()),
    }
}

pub fn relative_day_label(date: &str, today: Date) -> String {
    let Some(date) = parse_date(date) else {
        return String::new();
    };
    match (date - today).get_days() {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        _ => date.strftime("%a").to_string(),
    }
}

pub fn minutes_of(time: &str) -> i32 {
    parse_time(time).map_or(0, |time| {
        i32::from(time.hour()) * 60 + i32::from(time.minute())
    })
}

pub fn time_of_minutes(minutes: i32) -> String {
    let minutes = minutes.clamp(0, MINUTES_PER_DAY - 1);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The date `days` after `text`; "" when `text` is not a date.
pub fn shift_date(text: &str, days: i32) -> String {
    parse_date(text).map_or_else(String::new, |date| add_days(date, days.into()).to_string())
}

/// Signed minutes from the start date and time to the end date and time.
pub fn minutes_between(start_date: &str, start_time: &str, end_date: &str, end_time: &str) -> i32 {
    days_between(start_date, end_date) * MINUTES_PER_DAY + minutes_of(end_time)
        - minutes_of(start_time)
}

/// Splits a stored range ("YYYY-MM-DD[THH:MM:SS]", all-day end exclusive) into editor fields.
pub fn editor_range(start: &str, end: &str, all_day: bool) -> EditorRange {
    let (Some(start), end) = (parse_moment(start), parse_moment(end)) else {
        return EditorRange::default();
    };
    let start_date = start.date();
    let end_date = match (all_day, end) {
        (true, Some(end)) => add_days(end.date(), -1).max(start_date),
        (false, Some(end)) => end.date(),
        (_, None) => start_date,
    };
    let time = |moment: Option<DateTime>| match (all_day, moment) {
        (false, Some(moment)) => moment.strftime("%H:%M").to_string(),
        _ => String::new(),
    };
    EditorRange {
        start_date: start_date.to_string(),
        start_time: time(Some(start)),
        end_date: end_date.to_string(),
        end_time: time(end),
    }
}

fn parse_moment(text: &str) -> Option<DateTime> {
    text.parse::<DateTime>()
        .ok()
        .or_else(|| parse_date(text).map(|date| date.to_datetime(Time::midnight())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_days_between_dates() {
        assert_eq!(days_between("2026-12-30", "2027-01-02"), 3);
        assert_eq!(days_between("2027-01-02", "2026-12-30"), -3);
        assert_eq!(days_between("", "2026-12-30"), 0);
    }

    #[test]
    fn validates_real_dates_only() {
        assert!(is_valid_date("2028-02-29"));
        assert!(!is_valid_date("2026-02-29"));
        assert!(!is_valid_date("2026-04-31"));
        assert!(!is_valid_date(""));
    }

    #[test]
    fn splits_dates_and_times_into_segments() {
        let date = DateSegments {
            day: "07".into(),
            month: "03".into(),
            year: "2026".into(),
        };
        assert_eq!(date_segments("2026-03-07"), date);
        assert_eq!(date_segments("garbage"), DateSegments::default());
        assert_eq!(
            time_segments("09:05"),
            TimeSegments {
                hour: "09".into(),
                minute: "05".into()
            }
        );
        assert_eq!(time_segments("24:00"), TimeSegments::default());
    }

    #[test]
    fn labels_days_relative_to_today() {
        let today = jiff::civil::date(2026, 12, 17);
        assert_eq!(relative_day_label("2026-12-17", today), "Today");
        assert_eq!(relative_day_label("2026-12-18", today), "Tomorrow");
        assert_eq!(relative_day_label("2026-12-19", today), "Sat");
        assert_eq!(relative_day_label("garbage", today), "");
    }

    #[test]
    fn converts_between_times_and_minutes() {
        assert_eq!(minutes_of("09:30"), 570);
        assert_eq!(minutes_of("9:30"), 0);
        assert_eq!(time_of_minutes(570), "09:30");
        assert_eq!(time_of_minutes(MINUTES_PER_DAY + 30), "23:59");
        assert_eq!(time_of_minutes(-5), "00:00");
    }

    #[test]
    fn shifts_dates_and_measures_spans_across_days() {
        assert_eq!(shift_date("2026-12-31", 1), "2027-01-01");
        assert_eq!(shift_date("", 1), "");
        assert_eq!(
            minutes_between("2026-12-17", "22:00", "2026-12-18", "01:30"),
            210
        );
        assert_eq!(
            minutes_between("2026-12-17", "09:00", "2026-12-17", "08:00"),
            -60
        );
    }

    #[test]
    fn all_day_ranges_show_an_inclusive_end_date() {
        let range = editor_range("2026-12-17", "2026-12-19", true);
        assert_eq!(
            (range.start_date.as_str(), range.end_date.as_str()),
            ("2026-12-17", "2026-12-18")
        );
        assert_eq!(
            (range.start_time.as_str(), range.end_time.as_str()),
            ("", "")
        );
        assert_eq!(
            editor_range("2026-12-17", "2026-12-18", true).end_date,
            "2026-12-17"
        );
    }

    #[test]
    fn timed_ranges_keep_their_end_day_and_times() {
        let range = editor_range("2026-12-17T22:00:00", "2026-12-18T01:30:00", false);
        let expected = EditorRange {
            start_date: "2026-12-17".into(),
            start_time: "22:00".into(),
            end_date: "2026-12-18".into(),
            end_time: "01:30".into(),
        };
        assert_eq!(range, expected);
    }
}
