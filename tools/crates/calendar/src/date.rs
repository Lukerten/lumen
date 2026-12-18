use std::{fmt, str::FromStr};

use ical::recur::IcalRecurDateTime;
use serde::Serialize;

use crate::CalendarError;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Date {
    year: i32,
    month: u8,
    day: u8,
}

impl Serialize for Date {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl FromStr for Date {
    type Err = CalendarError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let invalid = || CalendarError::InvalidDate(value.to_owned());
        let mut parts = value.split('-');
        let (Some(year), Some(month), Some(day), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(invalid());
        };
        let (year, month, day) = (
            year.parse::<i32>().map_err(|_| invalid())?,
            month.parse::<u8>().map_err(|_| invalid())?,
            day.parse::<u8>().map_err(|_| invalid())?,
        );

        if !(1..=9999).contains(&year)
            || jiff::civil::Date::new(year as i16, month as i8, day as i8).is_err()
        {
            return Err(invalid());
        }

        Ok(Self { year, month, day })
    }
}

impl Date {
    pub(crate) fn next(self) -> Option<Self> {
        self.to_jiff()?.tomorrow().ok().map(Self::from)
    }

    pub(crate) fn as_recur_date(self) -> IcalRecurDateTime {
        IcalRecurDateTime::date(self.year, self.month, self.day)
    }

    pub(crate) fn from_civil(value: IcalRecurDateTime) -> Self {
        Self {
            year: value.year,
            month: value.month,
            day: value.day,
        }
    }

    pub(crate) fn add_days(self, count: usize) -> Option<Self> {
        let days = i64::try_from(count).ok()?;
        self.to_jiff()?
            .checked_add(jiff::Span::new().days(days))
            .ok()
            .map(Self::from)
    }

    pub(crate) fn to_jiff(self) -> Option<jiff::civil::Date> {
        jiff::civil::Date::new(self.year as i16, self.month as i8, self.day as i8).ok()
    }
}

impl From<jiff::civil::Date> for Date {
    fn from(date: jiff::civil::Date) -> Self {
        Self {
            year: i32::from(date.year()),
            month: date.month() as u8,
            day: date.day() as u8,
        }
    }
}

impl fmt::Display for Date {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:04}-{:02}-{:02}",
            self.year, self.month, self.day
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DateRange {
    pub(crate) from: Date,
    pub(crate) through: Date,
}

impl DateRange {
    pub fn new(from: Date, through: Date) -> Result<Self, CalendarError> {
        if from > through {
            return Err(CalendarError::InvertedDateRange);
        }
        if through.next().is_none() {
            return Err(CalendarError::DateRangeOverflow);
        }
        Ok(Self { from, through })
    }

    pub(crate) fn seconds(self) -> (i64, i64) {
        (
            self.from.as_recur_date().seconds(),
            self.through.next().unwrap().as_recur_date().seconds(),
        )
    }

    pub(crate) fn overlaps_local_dates(self, first: Date, last: Date) -> bool {
        first <= self.through && last >= self.from
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::Date;

    #[test]
    fn jiff_validates_dates_and_advances_across_calendar_boundaries() {
        let leap_day = Date::from_str("2024-02-29").unwrap();
        assert_eq!(leap_day.add_days(1).unwrap().to_string(), "2024-03-01");
        assert_eq!(
            Date::from_str("2023-02-29").unwrap_err().to_string(),
            "invalid date \"2023-02-29\"; expected YYYY-MM-DD"
        );
        assert!(Date::from_str("0000-01-01").is_err());
        assert!(Date::from_str("9999-12-31").unwrap().next().is_none());
    }
}
