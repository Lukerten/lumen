//! Duration wording and spans shared by the calendar app, the shell and `calendarctl`.

use jiff::{Unit, civil::DateTime};

const MINUTES_PER_HOUR: i64 = 60;
const MINUTES_PER_DAY: i64 = 24 * MINUTES_PER_HOUR;

/// Whole minutes from `start` to `end`, negative when `end` is earlier; 0 when they cannot be
/// compared.
pub fn minutes_between(start: DateTime, end: DateTime) -> i64 {
    start
        .until(end)
        .and_then(|span| span.total(Unit::Minute))
        .map_or(0, |minutes| minutes.round() as i64)
}

/// "45 min", "1 h", "1 h 30 min", "2 d 3 h"; units with a zero count are dropped.
pub fn format_minutes(minutes: i64) -> String {
    let parts = [
        (minutes / MINUTES_PER_DAY, "d"),
        (minutes % MINUTES_PER_DAY / MINUTES_PER_HOUR, "h"),
        (minutes % MINUTES_PER_HOUR, "min"),
    ];
    let label: Vec<String> = parts
        .iter()
        .filter(|(count, _)| *count != 0)
        .map(|(count, unit)| format!("{count} {unit}"))
        .collect();
    if label.is_empty() {
        "0 min".into()
    } else {
        label.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::format_minutes;

    #[test]
    fn durations_read_naturally() {
        assert_eq!(format_minutes(45), "45 min");
        assert_eq!(format_minutes(60), "1 h");
        assert_eq!(format_minutes(180), "3 h");
        assert_eq!(format_minutes(90), "1 h 30 min");
        assert_eq!(format_minutes(0), "0 min");
        assert_eq!(format_minutes(24 * 60), "1 d");
        assert_eq!(format_minutes(2 * 24 * 60 + 180), "2 d 3 h");
        assert_eq!(format_minutes(24 * 60 + 5), "1 d 5 min");
    }
}
