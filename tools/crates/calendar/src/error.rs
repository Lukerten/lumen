use std::{io, path::PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CalendarError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("invalid date {0:?}; expected YYYY-MM-DD")]
    InvalidDate(String),
    #[error("start date must be on or before end date")]
    InvertedDateRange,
    #[error("end date is too large to form an inclusive range")]
    DateRangeOverflow,
    #[error("calendar {0:?} not found")]
    CalendarNotFound(String),
    #[error("event UID {0:?} was not found")]
    EventNotFound(String),
    #[error("event UID {0:?} is ambiguous or already exists")]
    DuplicateUid(String),
    #[error("calendar changed during mutation: {}", .0.display())]
    ConcurrentEdit(PathBuf),
    #[error("title must not be empty")]
    EmptyTitle,
    #[error("end must be after start")]
    EndBeforeStart,
    #[error("all-day end date must be later than start date")]
    AllDayEndBeforeStart,
    #[error("an end date/time requires a start date/time")]
    EndWithoutStart,
    #[error("changing between all-day and timed requires an explicit end")]
    ExplicitEndRequired,
    #[error("no-reminder cannot be combined with configured reminders")]
    ConflictingReminderOptions,
    #[error("recurring events require a scope (all, upcoming, or instance)")]
    ScopeRequired,
    #[error("recurrence options were supplied for a non-recurring event")]
    UnexpectedRecurrenceOptions,
    #[error("recurrence ID is only valid with upcoming or instance scope")]
    UnexpectedRecurrenceId,
    #[error("recurrence ID is required for upcoming and instance scopes")]
    MissingRecurrenceId,
    #[error("invalid until date: {0}")]
    InvalidUntilDate(String),
    #[error("timed recurrence requires a timezone for until date")]
    TimezoneRequiredForUntil,
    #[error("UTC events require start and end values ending in Z")]
    UtcFormatRequired,
    #[error("name and reset_name cannot both be set")]
    ConflictingNameOptions,
    #[error("color and reset_color cannot both be set")]
    ConflictingColorOptions,
    #[error("calendar name must not be empty")]
    EmptyCalendarName,
    #[error("color must be a Base16 slot from base00 to base0F")]
    InvalidColorSlot,
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Unsupported(String),
}
