//! Pure date math for the visible period of each view mode.

use jiff::{Span, civil::Date};

use crate::ViewMode;

pub const DAYS_PER_WEEK: i32 = 7;
const MONTH_GRID_DAYS: i64 = 42;
const WEEK_DAYS: i64 = DAYS_PER_WEEK as i64;

/// First and last day (inclusive) shown by a view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Period {
    pub first: Date,
    pub last: Date,
}

impl Period {
    pub fn days(self) -> impl Iterator<Item = Date> {
        self.first
            .series(Span::new().days(1))
            .take_while(move |date| *date <= self.last)
    }
}

pub fn monday_of(date: Date) -> Date {
    offset_days(date, -i64::from(date.weekday().to_monday_zero_offset()))
}

pub fn visible_period(selected: Date, view: ViewMode) -> Period {
    let (first, length) = match view {
        ViewMode::Month => (monday_of(selected.first_of_month()), MONTH_GRID_DAYS),
        ViewMode::Week => (monday_of(selected), WEEK_DAYS),
    };
    Period {
        first,
        last: offset_days(first, length - 1),
    }
}

/// The date selected after paging `delta` periods: weeks keep the weekday,
/// months land on the first of the target month.
pub fn shift_selection(selected: Date, view: ViewMode, delta: i32) -> Date {
    match view {
        ViewMode::Week => offset_days(selected, i64::from(delta) * WEEK_DAYS),
        ViewMode::Month => selected
            .first_of_month()
            .checked_add(Span::new().months(delta))
            .unwrap_or(selected),
    }
}

pub fn title(selected: Date) -> String {
    selected.strftime("%B %Y").to_string()
}

/// Long form of a day, e.g. "Thu 17 December 2026".
pub fn day_label(date: Date) -> String {
    date.strftime("%a %-d %B %Y").to_string()
}

/// `date` moved by `days`, or `None` when the result is outside jiff's range. Use this for
/// stored dates, where an overflow must be reported.
pub fn add_days(date: Date, days: i64) -> Option<Date> {
    date.checked_add(Span::new().days(days)).ok()
}

/// `date` moved by `days` for navigation, clamped to the nearest representable date. Only the
/// view math uses this; stored dates go through `add_days`.
pub fn offset_days(date: Date, days: i64) -> Date {
    add_days(date, days).unwrap_or(date)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn month_grid_starts_on_monday_and_spans_six_weeks() {
        let period = visible_period(date(2026, 12, 17), ViewMode::Month);
        assert_eq!(period.first, date(2026, 11, 30));
        assert_eq!(period.last, date(2027, 1, 10));
        assert_eq!(period.days().count(), 42);
    }

    #[test]
    fn week_period_is_monday_to_sunday() {
        let period = visible_period(date(2026, 12, 20), ViewMode::Week);
        assert_eq!(
            (period.first, period.last),
            (date(2026, 12, 14), date(2026, 12, 20))
        );
    }

    #[test]
    fn month_paging_lands_on_first_of_month() {
        assert_eq!(
            shift_selection(date(2026, 12, 31), ViewMode::Month, 2),
            date(2027, 2, 1)
        );
        assert_eq!(
            shift_selection(date(2026, 12, 31), ViewMode::Month, -1),
            date(2026, 11, 1)
        );
    }

    #[test]
    fn day_label_names_the_days_own_month_and_year() {
        assert_eq!(day_label(date(2026, 12, 17)), "Thu 17 December 2026");
        assert_eq!(day_label(date(2027, 1, 1)), "Fri 1 January 2027");
    }

    #[test]
    fn week_paging_keeps_weekday() {
        assert_eq!(
            shift_selection(date(2026, 12, 17), ViewMode::Week, 1),
            date(2026, 12, 24)
        );
    }
}
