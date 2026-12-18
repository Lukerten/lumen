use std::{
    collections::BTreeMap,
    error::Error,
    io::{self, Write},
};

use calendar::{AgendaEntry, Calendar, CalendarError, CalendarEventOccurrence, Date};

pub(super) fn write_human_agenda(days: &BTreeMap<Date, Vec<AgendaEntry>>) -> io::Result<()> {
    let stdout = io::stdout();
    let mut output = stdout.lock();
    for (day, entries) in days {
        writeln!(output, "{day}")?;
        for entry in entries {
            writeln!(output, "  {}  {}", entry.time, entry.title)?;
        }
    }
    Ok(())
}

#[derive(serde::Serialize)]
pub(super) struct CalendarsOutput {
    pub(super) calendars: Vec<Calendar>,
}
#[derive(serde::Serialize)]
pub(super) struct EventsOutput {
    pub(super) events: Vec<CalendarEventOccurrence>,
}

#[derive(serde::Serialize)]
pub(super) struct AgendaOutput {
    pub(super) days: BTreeMap<Date, Vec<AgendaEntry>>,
}

pub(super) fn write_json(value: &impl serde::Serialize) -> Result<(), Box<dyn Error>> {
    let stdout = io::stdout();
    let mut output = stdout.lock();
    serde_json::to_writer(&mut output, value)?;
    writeln!(output)?;
    Ok(())
}

pub(super) fn print_warnings(warnings: &[String]) {
    for warning in warnings {
        eprintln!("warning: {warning}");
    }
}

pub(super) fn cli_error(error: CalendarError) -> Box<dyn Error> {
    let message = match &error {
        CalendarError::InvertedDateRange => "--from must be on or before --to".into(),
        CalendarError::DateRangeOverflow => "--to is too large to form an inclusive range".into(),
        CalendarError::EmptyTitle => "--title must not be empty".into(),
        CalendarError::EndBeforeStart => "--end must be after --start".into(),
        CalendarError::AllDayEndBeforeStart => {
            "all-day --end must be later than --start (exclusive end date)".into()
        }
        CalendarError::ExplicitEndRequired => {
            "changing between all-day and timed requires an explicit --end".into()
        }
        CalendarError::ConflictingReminderOptions => {
            "--no-reminder cannot be combined with configured reminders".into()
        }
        CalendarError::ScopeRequired => {
            "recurring events require --scope all|upcoming|instance".into()
        }
        CalendarError::UnexpectedRecurrenceId => {
            "--recurrence-id is only valid with upcoming or instance scope".into()
        }
        CalendarError::MissingRecurrenceId => {
            "--recurrence-id is required for upcoming and instance scopes".into()
        }
        CalendarError::InvalidUntilDate(detail) => format!("invalid --until date: {detail}"),
        CalendarError::TimezoneRequiredForUntil => {
            "timed recurrence requires a timezone for --until".into()
        }
        CalendarError::UtcFormatRequired => {
            "UTC events require --start/--end values ending in Z".into()
        }
        CalendarError::ConflictingNameOptions => "--name conflicts with --reset-name".into(),
        CalendarError::ConflictingColorOptions => "--color conflicts with --reset-color".into(),
        _ => return Box::new(error),
    };
    io::Error::new(io::ErrorKind::InvalidInput, message).into()
}
