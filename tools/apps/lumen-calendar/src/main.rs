use std::{
    error::Error,
    io::{self, Write},
    path::PathBuf,
};

use calendar::{
    Calendar, CalendarEventOccurrence, Date, DateRange, calendar_event_details, discover_calendars,
    events_in_calendars,
};
use clap::{Args as ClapArgs, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(version, about = "Read local calendar files")]
struct Args {
    /// Calendar root directory (defaults to ~/Calendars).
    #[arg(long, global = true)]
    root: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    Calendars {
        #[command(subcommand)]
        command: CalendarCommand,
    },
    Events {
        #[command(subcommand)]
        command: EventCommand,
    },
}

#[derive(Debug, Subcommand)]
enum CalendarCommand {
    List,
}

#[derive(Debug, Subcommand)]
enum EventCommand {
    List(EventListArgs),
    Show {
        #[arg(long, value_name = "ID")]
        calendar: String,
        #[arg(long, value_name = "UID")]
        uid: String,
    },
}

#[derive(Debug, ClapArgs)]
struct EventListArgs {
    #[arg(long, value_name = "YYYY-MM-DD")]
    from: Date,
    #[arg(long, value_name = "YYYY-MM-DD")]
    to: Option<Date>,
    #[arg(long = "calendar", value_name = "ID")]
    calendars: Vec<String>,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("lumen-calendar: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    let root = match args.root {
        Some(root) => root,
        None => {
            let home = std::env::var_os("HOME")
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
            PathBuf::from(home).join("Calendars")
        }
    };

    match args.command {
        Command::Calendars {
            command: CalendarCommand::List,
        } => {
            let result = discover_calendars(&root)?;
            print_warnings(result.warnings);
            write_json(&CalendarsOutput {
                calendars: result.calendars,
            })?;
        }
        Command::Events {
            command: EventCommand::List(list),
        } => {
            let range = DateRange::new(list.from, list.to.unwrap_or(list.from))?;
            let result = events_in_calendars(&root, range, &list.calendars)?;
            print_warnings(result.warnings);
            write_json(&EventsOutput {
                events: result.events,
            })?;
        }
        Command::Events {
            command: EventCommand::Show { calendar, uid },
        } => {
            let result = calendar_event_details(&root, &calendar, &uid)?;
            print_warnings(result.warnings);
            let details = result.details.ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("event UID {uid:?} not found in calendar {calendar:?}"),
                )
            })?;
            write_json(&details)?;
        }
    }
    Ok(())
}

#[derive(serde::Serialize)]
struct CalendarsOutput {
    calendars: Vec<Calendar>,
}

#[derive(serde::Serialize)]
struct EventsOutput {
    events: Vec<CalendarEventOccurrence>,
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
