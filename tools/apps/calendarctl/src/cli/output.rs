use std::io::{self, Write};

use calendar::{Calendar, CalendarEventOccurrence};

use super::*;

pub(super) fn write_human_agenda(
    days: &std::collections::BTreeMap<String, Vec<calendar::AgendaEntry>>,
) -> io::Result<()> {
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
    pub(super) days: std::collections::BTreeMap<String, Vec<calendar::AgendaEntry>>,
}

pub(super) fn write_json(value: &impl serde::Serialize) -> Result<(), Box<dyn Error>> {
    let stdout = io::stdout();
    let mut output = stdout.lock();
    serde_json::to_writer(&mut output, value)?;
    writeln!(output)?;
    Ok(())
}

pub(super) fn print_warnings(warnings: Vec<String>) {
    for warning in warnings {
        eprintln!("warning: {warning}");
    }
}
