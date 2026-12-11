use std::{error::Error, fmt, str::FromStr};

use ical::recur::IcalRecurDateTime;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Date {
    year: i32,
    month: u8,
    day: u8,
}

#[derive(Debug)]
pub struct DateError(String);

impl fmt::Display for DateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for DateError {}

impl FromStr for Date {
    type Err = DateError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let invalid = || DateError(format!("invalid date {value:?}; expected YYYY-MM-DD"));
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

        if year < 1 || month == 0 || month > 12 || day == 0 || day > days_in_month(year, month) {
            return Err(invalid());
        }

        Ok(Self { year, month, day })
    }
}

impl Date {
    pub(crate) fn next(self) -> Option<Self> {
        if self.day < days_in_month(self.year, self.month) {
            return Some(Self {
                day: self.day + 1,
                ..self
            });
        }
        if self.month < 12 {
            return Some(Self {
                month: self.month + 1,
                day: 1,
                ..self
            });
        }
        (self.year < 9999).then_some(Self {
            year: self.year + 1,
            month: 1,
            day: 1,
        })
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

    pub(crate) fn add_days(mut self, count: usize) -> Option<Self> {
        for _ in 0..count {
            self = self.next()?;
        }
        Some(self)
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

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// A date window with inclusive `from` and `through` endpoints.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DateRange {
    from: Date,
    through: Date,
}

impl DateRange {
    pub fn new(from: Date, through: Date) -> Result<Self, DateError> {
        if from > through {
            return Err(DateError("--from must be on or before --to".into()));
        }
        if through.next().is_none() {
            return Err(DateError(
                "--to is too large to form an inclusive range".into(),
            ));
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
