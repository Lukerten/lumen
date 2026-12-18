//! The one place iCalendar date and date-time values are parsed, formatted and measured.
//!
//! A value's kind comes from its shape (all-day date, floating, UTC or zoned), never from
//! its length or punctuation. Arithmetic goes through jiff; floating times are measured as
//! if they were UTC, which keeps their wall-clock arithmetic exact without any zone.

use std::borrow::Cow;

use ical::value::duration::IcalDuration;
use jiff::{Span, Timestamp, Unit, civil, tz::TimeZone};

use crate::{CalendarError, Date};

/// What a property's value is, without the instant itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    Date,
    Floating,
    Utc,
    Zoned(String),
}

/// One DTSTART or DTEND value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum IcalTime {
    Date(civil::Date),
    Floating(civil::DateTime),
    Utc(Timestamp),
    Zoned(civil::DateTime, String),
}

/// The distance between two times of the same shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Length {
    Days(i64),
    Seconds(i64),
}

const DATE_FORMAT: &str = "%Y%m%d";
const LOCAL_FORMAT: &str = "%Y%m%dT%H%M%S";

/// The system zone's IANA identifier, used for floating input that becomes zoned.
pub(crate) fn system_zone() -> Result<String, CalendarError> {
    let zone = TimeZone::try_system()
        .map_err(|error| CalendarError::Invalid(format!("system timezone unavailable: {error}")))?;
    zone.iana_name()
        .map(str::to_owned)
        .ok_or_else(|| CalendarError::Invalid("system timezone has no IANA identifier".into()))
}

/// Reads a stored property value; `tzid` is the TZID parameter, if any.
pub(crate) fn from_property(value: &str, tzid: Option<&str>) -> Result<IcalTime, CalendarError> {
    if let Some(utc) = value.strip_suffix('Z') {
        let local = civil::DateTime::strptime(LOCAL_FORMAT, utc).map_err(invalid_value(value))?;
        return Ok(IcalTime::Utc(
            local
                .to_zoned_datetime(TimeZone::UTC)
                .map_err(invalid_value(value))?
                .timestamp(),
        ));
    }
    if value.contains('T') {
        let local = civil::DateTime::strptime(LOCAL_FORMAT, value).map_err(invalid_value(value))?;
        return Ok(match tzid {
            Some(zone) => IcalTime::Zoned(local, zone.to_owned()),
            None => IcalTime::Floating(local),
        });
    }
    civil::Date::strptime(DATE_FORMAT, value)
        .map(IcalTime::Date)
        .map_err(invalid_value(value))
}

/// Reads user input (`YYYY-MM-DD` or `YYYY-MM-DDTHH:MM[:SS][Z]`) in the given shape.
pub(crate) fn parse_input(value: &str, shape: &Shape) -> Result<IcalTime, CalendarError> {
    match shape {
        Shape::Date => {
            let date: Date = value.parse()?;
            Ok(IcalTime::Date(to_jiff(date)?))
        }
        Shape::Utc => {
            let local = value
                .strip_suffix('Z')
                .ok_or(CalendarError::UtcFormatRequired)?;
            let local = parse_local_input(local)?;
            Ok(IcalTime::Utc(
                local
                    .to_zoned_datetime(TimeZone::UTC)
                    .map_err(invalid_input(value))?
                    .timestamp(),
            ))
        }
        Shape::Floating => Ok(IcalTime::Floating(parse_local_input(value)?)),
        Shape::Zoned(zone) => Ok(IcalTime::Zoned(parse_local_input(value)?, zone.clone())),
    }
}

/// Reads a stored `DURATION` value in seconds; only positive lengths are meaningful.
pub(crate) fn duration_seconds(value: &str) -> Result<i64, CalendarError> {
    let seconds = IcalDuration(Cow::Borrowed(value))
        .seconds()
        .ok_or_else(|| CalendarError::Invalid(format!("invalid DURATION {value:?}")))?;
    if seconds <= 0 {
        return Err(CalendarError::Invalid(
            "stored event duration is not positive".into(),
        ));
    }
    Ok(seconds)
}

/// The date at the start of a `YYYYMMDD` or `YYYYMMDDTHHMMSS` recurrence slot or value.
pub(crate) fn date_prefix(value: &str) -> Result<civil::Date, CalendarError> {
    let prefix = value
        .get(..8)
        .ok_or_else(|| CalendarError::Invalid(format!("invalid recurrence ID {value:?}")))?;
    civil::Date::strptime(DATE_FORMAT, prefix).map_err(invalid_value(value))
}

/// Whole days from `start` to `end`, negative when `end` is earlier.
pub(crate) fn days_between(start: civil::Date, end: civil::Date) -> Result<i64, CalendarError> {
    let span = start
        .until((Unit::Day, end))
        .map_err(|error| CalendarError::Invalid(error.to_string()))?;
    Ok(i64::from(span.get_days()))
}

impl IcalTime {
    pub(crate) fn shape(&self) -> Shape {
        match self {
            Self::Date(_) => Shape::Date,
            Self::Floating(_) => Shape::Floating,
            Self::Utc(_) => Shape::Utc,
            Self::Zoned(_, zone) => Shape::Zoned(zone.clone()),
        }
    }

    /// The calendar date the value falls on in its own zone (UTC for `Utc`).
    pub(crate) fn local_date(&self) -> civil::Date {
        match self {
            Self::Date(date) => *date,
            Self::Floating(local) | Self::Zoned(local, _) => local.date(),
            Self::Utc(instant) => instant.to_zoned_datetime(TimeZone::UTC).date(),
        }
    }

    /// The TZID parameter this value needs, if any.
    pub(crate) fn tzid(&self) -> Option<&str> {
        match self {
            Self::Zoned(_, zone) => Some(zone),
            _ => None,
        }
    }

    /// The compact iCalendar form of the value, without parameters.
    pub(crate) fn to_value(&self) -> String {
        match self {
            Self::Date(date) => date.strftime(DATE_FORMAT).to_string(),
            Self::Floating(local) | Self::Zoned(local, _) => {
                local.strftime(LOCAL_FORMAT).to_string()
            }
            Self::Utc(instant) => format!(
                "{}Z",
                instant
                    .to_zoned_datetime(TimeZone::UTC)
                    .datetime()
                    .strftime(LOCAL_FORMAT)
            ),
        }
    }

    /// The instant a timed value denotes. Floating times are read as UTC.
    pub(crate) fn instant(&self) -> Result<Timestamp, CalendarError> {
        match self {
            Self::Date(_) => Err(CalendarError::Invalid(
                "all-day values have no instant".into(),
            )),
            Self::Floating(local) => Ok(local
                .to_zoned_datetime(TimeZone::UTC)
                .map_err(invalid_value(&local.to_string()))?
                .timestamp()),
            Self::Utc(instant) => Ok(*instant),
            Self::Zoned(local, zone) => {
                local
                    .in_tz(zone)
                    .map(|zoned| zoned.timestamp())
                    .map_err(|error| {
                        CalendarError::Invalid(format!("cannot resolve TZID {zone:?}: {error}"))
                    })
            }
        }
    }

    /// Distance from `self` to `end`; both must have the same shape.
    pub(crate) fn length_to(&self, end: &IcalTime) -> Result<Length, CalendarError> {
        match (self, end) {
            (Self::Date(start), Self::Date(end)) => Ok(Length::Days(days_between(*start, *end)?)),
            (start, end) if start.shape() == end.shape() => Ok(Length::Seconds(
                end.instant()?.as_second() - start.instant()?.as_second(),
            )),
            _ => Err(CalendarError::Invalid(
                "start and end must use the same kind of time".into(),
            )),
        }
    }

    /// This value moved by `length`, keeping its shape.
    pub(crate) fn shifted(&self, length: Length) -> Result<IcalTime, CalendarError> {
        match (self, length) {
            (Self::Date(date), Length::Days(days)) => Ok(Self::Date(add_days(*date, days)?)),
            (Self::Utc(instant), Length::Seconds(seconds)) => {
                Ok(Self::Utc(add_seconds(*instant, seconds)?))
            }
            (Self::Floating(local), Length::Seconds(seconds)) => {
                let instant = add_seconds(local_instant(*local)?, seconds)?;
                Ok(Self::Floating(
                    instant.to_zoned_datetime(TimeZone::UTC).datetime(),
                ))
            }
            (Self::Zoned(_, zone), Length::Seconds(seconds)) => {
                let instant = add_seconds(self.instant()?, seconds)?;
                let zoned = instant
                    .in_tz(zone)
                    .map_err(|error| CalendarError::Invalid(error.to_string()))?;
                Ok(Self::Zoned(zoned.datetime(), zone.clone()))
            }
            _ => Err(CalendarError::Invalid(
                "length does not match the kind of time".into(),
            )),
        }
    }

    /// Moves the calendar date by `days`, keeping the time of day and any UTC marker.
    pub(crate) fn shift_days(&self, days: i64) -> Result<IcalTime, CalendarError> {
        match self {
            Self::Date(_) => self.shifted(Length::Days(days)),
            Self::Utc(_) => self.shifted(Length::Seconds(days * 86_400)),
            Self::Floating(local) => Ok(Self::Floating(add_days_local(*local, days)?)),
            Self::Zoned(local, zone) => {
                Ok(Self::Zoned(add_days_local(*local, days)?, zone.clone()))
            }
        }
    }
}

/// Converts user input into the local date-time it names.
fn parse_local_input(value: &str) -> Result<civil::DateTime, CalendarError> {
    let normalized = if value.len() == 16 {
        format!("{value}:00")
    } else {
        value.to_owned()
    };
    normalized.parse().map_err(invalid_input(value))
}

/// Converts a date-time to an instant, reading it as UTC.
fn local_instant(local: civil::DateTime) -> Result<Timestamp, CalendarError> {
    local
        .to_zoned_datetime(TimeZone::UTC)
        .map(|zoned| zoned.timestamp())
        .map_err(invalid_value(&local.to_string()))
}

fn add_days(date: civil::Date, days: i64) -> Result<civil::Date, CalendarError> {
    date.checked_add(Span::new().days(days))
        .map_err(|error| CalendarError::Invalid(error.to_string()))
}

fn add_days_local(local: civil::DateTime, days: i64) -> Result<civil::DateTime, CalendarError> {
    local
        .checked_add(Span::new().days(days))
        .map_err(|error| CalendarError::Invalid(error.to_string()))
}

fn add_seconds(instant: Timestamp, seconds: i64) -> Result<Timestamp, CalendarError> {
    instant
        .checked_add(Span::new().seconds(seconds))
        .map_err(|error| CalendarError::Invalid(error.to_string()))
}

fn to_jiff(date: Date) -> Result<civil::Date, CalendarError> {
    date.to_jiff()
        .ok_or_else(|| CalendarError::InvalidDate(date.to_string()))
}

fn invalid_value(value: &str) -> impl Fn(jiff::Error) -> CalendarError + '_ {
    move |error| CalendarError::Invalid(format!("invalid iCalendar value {value:?}: {error}"))
}

fn invalid_input(value: &str) -> impl Fn(jiff::Error) -> CalendarError + '_ {
    move |error| CalendarError::Invalid(format!("invalid date-time {value:?}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zoned(local: &str, zone: &str) -> IcalTime {
        from_property(local, Some(zone)).expect("valid zoned value")
    }

    #[test]
    fn property_shape_comes_from_the_value_not_its_length() {
        assert_eq!(
            from_property("20260301", None).unwrap().shape(),
            Shape::Date
        );
        assert_eq!(
            from_property("20260301T090000", None).unwrap().shape(),
            Shape::Floating
        );
        assert_eq!(
            from_property("20260301T090000Z", None).unwrap().shape(),
            Shape::Utc
        );
        assert_eq!(
            from_property("20260301T090000", Some("Europe/London"))
                .unwrap()
                .shape(),
            Shape::Zoned("Europe/London".into())
        );
    }

    #[test]
    fn values_round_trip_through_their_property_form() {
        for value in ["20260301", "20260301T090000", "20260301T090000Z"] {
            let parsed = from_property(value, None).unwrap();
            assert_eq!(parsed.to_value(), value);
        }
    }

    #[test]
    fn duration_reads_rfc5545_forms() {
        assert_eq!(duration_seconds("PT1H").unwrap(), 3_600);
        assert_eq!(duration_seconds("P1D").unwrap(), 86_400);
        assert_eq!(duration_seconds("P1W").unwrap(), 7 * 86_400);
        assert!(duration_seconds("-PT1H").is_err());
        assert!(duration_seconds("PT0S").is_err());
    }

    #[test]
    fn all_day_end_is_exclusive() {
        let start = parse_input("2026-03-01", &Shape::Date).unwrap();
        let end = parse_input("2026-03-02", &Shape::Date).unwrap();
        assert_eq!(start.length_to(&end).unwrap(), Length::Days(1));
        assert_eq!(start.length_to(&start).unwrap(), Length::Days(0));
        assert_eq!(
            start.shifted(Length::Days(1)).unwrap().to_value(),
            "20260302"
        );
    }

    #[test]
    fn all_day_days_cross_month_and_leap_day() {
        let start = from_property("20280228", None).unwrap();
        let end = from_property("20280301", None).unwrap();
        assert_eq!(start.length_to(&end).unwrap(), Length::Days(2));
        assert_eq!(start.shift_days(2).unwrap().to_value(), "20280301");
    }

    #[test]
    fn zoned_time_keeps_wall_clock_across_spring_forward() {
        // 2026-03-08 is the New York spring-forward day.
        let start = zoned("20260307T120000", "America/New_York");
        assert_eq!(start.shift_days(1).unwrap().to_value(), "20260308T120000");
    }

    #[test]
    fn zoned_length_is_elapsed_time_across_fall_back() {
        // 2026-11-01 is the New York fall-back day: 01:00-02:00 happens twice.
        let start = zoned("20261101T000000", "America/New_York");
        let end = zoned("20261101T030000", "America/New_York");
        // Midnight to 03:00 is four elapsed hours, not three wall-clock hours.
        assert_eq!(start.length_to(&end).unwrap(), Length::Seconds(4 * 3_600));
        assert_eq!(
            start
                .shifted(Length::Seconds(4 * 3_600))
                .unwrap()
                .to_value(),
            "20261101T030000"
        );
    }

    #[test]
    fn zoned_length_survives_spring_forward() {
        // Two hours of elapsed time from 01:30 across the 02:00 gap end at 04:30 local.
        let start = zoned("20260308T013000", "America/New_York");
        let shifted = start.shifted(Length::Seconds(2 * 3_600)).unwrap();
        assert_eq!(shifted.to_value(), "20260308T043000");
    }

    #[test]
    fn floating_time_is_measured_without_a_zone() {
        let start = from_property("20260308T013000", None).unwrap();
        let end = start.shifted(Length::Seconds(3_600)).unwrap();
        assert_eq!(end.to_value(), "20260308T023000");
        assert_eq!(start.length_to(&end).unwrap(), Length::Seconds(3_600));
    }

    #[test]
    fn mixed_kinds_do_not_compare() {
        let date = from_property("20260301", None).unwrap();
        let timed = from_property("20260301T090000", None).unwrap();
        assert!(date.length_to(&timed).is_err());
        assert!(timed.shifted(Length::Days(1)).is_err());
    }
}
