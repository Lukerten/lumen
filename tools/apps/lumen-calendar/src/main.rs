use std::{
    error::Error,
    io::{self, Write},
    path::PathBuf,
};

use calendar::{Date, DateRange, agenda_in_range, event_details, events_in_range};
use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(version, about = "Read calendar events from ~/Calendars")]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    Events {
        #[arg(long, value_name = "YYYY-MM-DD")]
        from: Date,
        #[arg(long, value_name = "YYYY-MM-DD")]
        to: Date,
    },
    Agenda {
        #[arg(long, value_name = "YYYY-MM-DD")]
        date: Date,
    },
    Details {
        #[arg(long, value_name = "UID")]
        event: String,
    },
}

fn main() {
    if let Err(error) = run() {
        eprintln!("lumen-calendar: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    let home = std::env::var_os("HOME")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
    let calendars = PathBuf::from(home).join("Calendars");
    match args.command {
        Command::Events { from, to } => {
            let range = DateRange::new(from, to)?;
            let result = events_in_range(&calendars, range)?;
            write_json(&EventsOutput {
                events: result.events,
            })?;
            print_warnings(result.warnings);
        }
        Command::Agenda { date } => {
            let result = agenda_in_range(&calendars, date)?;
            write_json(&AgendaOutput { days: result.days })?;
            print_warnings(result.warnings);
        }
        Command::Details { event } => {
            let result = event_details(&calendars, &event)?;
            print_warnings(result.warnings);
            let details = result.details.ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("event UID {event:?} not found"),
                )
            })?;
            write_json(&details)?;
        }
    }
    Ok(())
}

#[derive(serde::Serialize)]
struct AgendaOutput {
    days: std::collections::BTreeMap<String, Vec<calendar::AgendaEntry>>,
}

#[derive(serde::Serialize)]
struct EventsOutput {
    events: Vec<calendar::EventOccurrence>,
}

fn write_json(value: &impl serde::Serialize) -> Result<(), Box<dyn Error>> {
    let stdout = io::stdout();
    let mut output = stdout.lock();
    serde_json::to_writer(&mut output, value)?;
    writeln!(output)?;
    Ok(())
}

fn print_warnings(warnings: Vec<String>) {
    for warning in warnings {
        eprintln!("warning: {warning}");
    }
}
