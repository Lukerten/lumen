use std::{
    error::Error,
    io::{self, IsTerminal, Write},
    path::PathBuf,
};

use calendar::{
    Calendar, CalendarEventOccurrence, CalendarPreferencePatch, Date, DateRange, EventDraft,
    EventPatch, RecurrenceScope, add_event, agenda_in_range, apply_preferences,
    calendar_event_details, delete_event, discover_calendars, edit_event, event_is_recurring,
    events_in_calendars, move_event, update_preferences,
};
use clap::{Args as ClapArgs, Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(version, about = "Read and update local calendar files")]
struct Args {
    /// Calendar root directory (defaults to ~/Calendars).
    #[arg(long, global = true)]
    root: Option<PathBuf>,
    /// Calendar settings file (defaults to $XDG_CONFIG_HOME/lumen/calendar.yaml).
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Return the selected day and following 41 days for the existing calendar menu.
    Agenda {
        #[arg(long, value_name = "YYYY-MM-DD")]
        date: Date,
        /// Include only these calendar IDs (repeatable).
        #[arg(long = "include-calendar", value_name = "ID")]
        include_calendars: Vec<String>,
        /// Exclude these calendar IDs (repeatable).
        #[arg(long = "exclude-calendar", value_name = "ID")]
        exclude_calendars: Vec<String>,
        /// Print a readable agenda instead of the default stable JSON.
        #[arg(long)]
        human: bool,
    },
    /// List, inspect, and change calendars.
    Calendars {
        #[command(subcommand)]
        command: CalendarCommand,
    },
    /// List event occurrences in a date range.
    List(EventListArgs),
    /// Show an event by calendar ID and UID.
    Show {
        /// Stable ID of the calendar containing the event.
        #[arg(value_name = "CALENDAR_ID")]
        calendar: String,
        /// UID of the event to show.
        #[arg(value_name = "UID")]
        uid: String,
    },
    /// Add an event to a calendar.
    Add(EventAddArgs),
    /// Change an event's title, description, or location.
    Edit(EventEditArgs),
    /// Reschedule an event or move it to another calendar.
    Move(EventMoveArgs),
    /// Delete an event. Non-interactive use requires --yes.
    Delete(EventDeleteArgs),
}

#[derive(Debug, Subcommand)]
enum CalendarCommand {
    /// List calendars with their effective preferences.
    List,
    /// Partially update a calendar's display preferences.
    Set(CalendarSetArgs),
}

#[derive(Debug, ClapArgs)]
struct CalendarSetArgs {
    /// Stable ID of the calendar to update.
    #[arg(long, value_name = "ID")]
    calendar: String,
    /// Override the calendar's display name.
    #[arg(long, value_name = "NAME", conflicts_with = "reset_name")]
    name: Option<String>,
    /// Remove the display-name override.
    #[arg(long)]
    reset_name: bool,
    /// Make the calendar visible.
    #[arg(long, conflicts_with = "hidden")]
    visible: bool,
    /// Hide the calendar from the menu agenda.
    #[arg(long, conflicts_with = "visible")]
    hidden: bool,
    /// Set the calendar's Base16 color slot (base00 through base0F).
    #[arg(long, value_name = "BASE16_SLOT", conflicts_with = "reset_color")]
    color: Option<String>,
    /// Remove the color override and use the theme accent.
    #[arg(long)]
    reset_color: bool,
}

#[derive(Debug, ClapArgs)]
struct EventListArgs {
    /// First date to include.
    #[arg(long, value_name = "YYYY-MM-DD")]
    from: Date,
    /// Last date to include; defaults to --from.
    #[arg(long, value_name = "YYYY-MM-DD")]
    to: Option<Date>,
    /// Restrict results to these calendar IDs. Repeat to select multiple calendars.
    #[arg(long = "calendar", value_name = "ID")]
    calendars: Vec<String>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ScopeArg {
    All,
    Upcoming,
    Instance,
}

impl From<ScopeArg> for RecurrenceScope {
    fn from(scope: ScopeArg) -> Self {
        match scope {
            ScopeArg::All => Self::All,
            ScopeArg::Upcoming => Self::Upcoming,
            ScopeArg::Instance => Self::Instance,
        }
    }
}

#[derive(Debug, ClapArgs)]
struct EventAddArgs {
    /// Calendar ID. Omit in an interactive terminal to choose one from a prompt.
    #[arg(value_name = "CALENDAR_ID")]
    calendar: Option<String>,
    /// Event UID. Required outside an interactive terminal.
    #[arg(long, value_name = "UID")]
    uid: Option<String>,
    /// Event title. Prompted for when omitted in an interactive terminal.
    #[arg(long, value_name = "TITLE")]
    title: Option<String>,
    /// Event start date/time.
    #[arg(long, value_name = "YYYY-MM-DD[THH:MM[:SS]]")]
    start: Option<String>,
    /// End date/time; for all-day events, use the exclusive end date.
    #[arg(long, value_name = "YYYY-MM-DD[THH:MM[:SS]]")]
    end: Option<String>,
    /// Create an all-day event using date-only DTSTART/DTEND values.
    #[arg(long)]
    all_day: bool,
    /// Optional event description.
    #[arg(long, value_name = "TEXT")]
    description: Option<String>,
    /// Optional event location.
    #[arg(long, value_name = "TEXT")]
    location: Option<String>,
}

#[derive(Debug, ClapArgs)]
struct EventEditArgs {
    /// Stable ID of the calendar containing the event.
    #[arg(value_name = "CALENDAR_ID")]
    calendar: String,
    /// UID of the event to change.
    #[arg(value_name = "UID")]
    uid: String,
    /// Replace the event title.
    #[arg(long, value_name = "TEXT")]
    title: Option<String>,
    /// Replace the event description.
    #[arg(long, value_name = "TEXT", conflicts_with = "clear_description")]
    description: Option<String>,
    /// Remove the event description.
    #[arg(long)]
    clear_description: bool,
    /// Replace the event location.
    #[arg(long, value_name = "TEXT", conflicts_with = "clear_location")]
    location: Option<String>,
    /// Remove the event location.
    #[arg(long)]
    clear_location: bool,
    /// Original recurrence slot; required for upcoming/instance scope.
    #[arg(long, value_name = "YYYYMMDD[THHMMSS[Z]]")]
    recurrence_id: Option<String>,
    /// Recurrence range to edit. Required for recurring events.
    #[arg(long, value_enum)]
    scope: Option<ScopeArg>,
}

#[derive(Debug, ClapArgs)]
struct EventMoveArgs {
    /// Stable ID of the calendar currently containing the event.
    #[arg(value_name = "CALENDAR_ID")]
    calendar: String,
    /// UID of the event to move.
    #[arg(value_name = "UID")]
    uid: String,
    /// Destination calendar ID; defaults to the current calendar.
    #[arg(long, value_name = "ID")]
    target_calendar: Option<String>,
    /// New event start date/time.
    #[arg(long, value_name = "YYYY-MM-DD[THH:MM[:SS]][Z]")]
    start: String,
    /// New end date/time; omitted to preserve the event's duration.
    #[arg(long, value_name = "YYYY-MM-DD[THH:MM[:SS]][Z]")]
    end: Option<String>,
    /// Original recurrence slot; required for upcoming/instance scope.
    #[arg(long, value_name = "YYYYMMDD[THHMMSS[Z]]")]
    recurrence_id: Option<String>,
    /// Recurrence range to move. Required for recurring events.
    #[arg(long, value_enum)]
    scope: Option<ScopeArg>,
}

#[derive(Debug, ClapArgs)]
struct EventDeleteArgs {
    /// Stable ID of the calendar containing the event.
    #[arg(value_name = "CALENDAR_ID")]
    calendar: String,
    /// UID of the event to delete.
    #[arg(value_name = "UID")]
    uid: String,
    /// Original recurrence slot; required for upcoming/instance scope.
    #[arg(long, value_name = "YYYYMMDD[THHMMSS[Z]]")]
    recurrence_id: Option<String>,
    /// Recurrence range to delete. Required for recurring events.
    #[arg(long, value_enum)]
    scope: Option<ScopeArg>,
    /// Confirm deletion in non-interactive use.
    #[arg(long)]
    yes: bool,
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
    let config_path = calendar_config_path(args.config)?;

    match args.command {
        Command::Agenda {
            date,
            include_calendars,
            exclude_calendars,
            human,
        } => {
            let result = agenda_for_calendars(
                &root,
                &config_path,
                date,
                &include_calendars,
                &exclude_calendars,
            )?;
            print_warnings(result.warnings);
            if human {
                write_human_agenda(&result.days)?;
            } else {
                write_json(&AgendaOutput { days: result.days })?;
            }
        }
        Command::Calendars {
            command: CalendarCommand::List,
        } => {
            let mut result = discover_calendars(&root)?;
            result
                .warnings
                .extend(apply_preferences(&mut result.calendars, &config_path)?);
            print_warnings(result.warnings);
            write_json(&CalendarsOutput {
                calendars: result.calendars,
            })?;
        }
        Command::Calendars {
            command: CalendarCommand::Set(set),
        } => {
            let visible = match (set.visible, set.hidden) {
                (true, false) => Some(true),
                (false, true) => Some(false),
                _ => None,
            };
            if set.name.is_none()
                && !set.reset_name
                && visible.is_none()
                && set.color.is_none()
                && !set.reset_color
            {
                return Err(
                    invalid_input("calendars set requires at least one setting to change").into(),
                );
            }
            update_preferences(
                &root,
                &config_path,
                &set.calendar,
                CalendarPreferencePatch {
                    name: set.name,
                    reset_name: set.reset_name,
                    visible,
                    color: set.color,
                    reset_color: set.reset_color,
                },
            )?;
            let mut result = discover_calendars(&root)?;
            result
                .warnings
                .extend(apply_preferences(&mut result.calendars, &config_path)?);
            print_warnings(result.warnings);
            write_json(&CalendarsOutput {
                calendars: result.calendars,
            })?;
        }
        Command::List(list) => {
            let range = DateRange::new(list.from, list.to.unwrap_or(list.from))?;
            let result = events_in_calendars(&root, range, &list.calendars)?;
            print_warnings(result.warnings);
            write_json(&EventsOutput {
                events: result.events,
            })?;
        }
        Command::Show { calendar, uid } => {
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
        Command::Add(add) => {
            let interactive = is_interactive();
            let calendar = match add.calendar {
                Some(calendar) => calendar,
                None if interactive => prompt_calendar(&root)?,
                None => {
                    return Err(invalid_input(
                        "--calendar is required outside an interactive terminal",
                    )
                    .into());
                }
            };
            let uid = match add.uid {
                Some(uid) => uid,
                None if interactive => uuid::Uuid::new_v4().to_string(),
                None => {
                    return Err(
                        invalid_input("--uid is required outside an interactive terminal").into(),
                    );
                }
            };
            let title = required_value(add.title, "title", interactive)?;
            let start = required_value(add.start, "start", interactive)?;
            let end = required_value(add.end, "end", interactive)?;
            let all_day = if add.all_day {
                true
            } else if interactive {
                prompt_yes_no("All-day event? [y/N] ")?
            } else {
                false
            };
            let result = add_event(
                &root,
                &calendar,
                &EventDraft {
                    uid,
                    summary: title,
                    start,
                    end,
                    all_day,
                    description: add.description,
                    location: add.location,
                },
            )?;
            print_warnings(result.warnings.clone());
            write_json(&result)?;
        }
        Command::Edit(edit) => {
            let recurring = event_is_recurring(&root, &edit.calendar, &edit.uid)?;
            let scope = mutation_scope(recurring, edit.scope)?;
            let recurrence_id = recurrence_id_for(scope, edit.recurrence_id)?;
            let patch = EventPatch {
                summary: edit.title,
                description: if edit.clear_description {
                    Some(None)
                } else {
                    edit.description.map(Some)
                },
                location: if edit.clear_location {
                    Some(None)
                } else {
                    edit.location.map(Some)
                },
            };
            if patch.summary.is_none() && patch.description.is_none() && patch.location.is_none() {
                return Err(invalid_input("edit requires at least one changed field").into());
            }
            let result = edit_event(
                &root,
                &edit.calendar,
                &edit.uid,
                recurrence_id.as_deref(),
                scope,
                &patch,
            )?;
            print_warnings(result.warnings.clone());
            write_json(&result)?;
        }
        Command::Move(movement) => {
            let recurring = event_is_recurring(&root, &movement.calendar, &movement.uid)?;
            let scope = mutation_scope(recurring, movement.scope)?;
            let recurrence_id = recurrence_id_for(scope, movement.recurrence_id)?;
            let result = move_event(
                &root,
                &movement.calendar,
                movement.target_calendar.as_deref(),
                &movement.uid,
                recurrence_id.as_deref(),
                scope,
                &movement.start,
                movement.end.as_deref(),
            )?;
            print_warnings(result.warnings.clone());
            write_json(&result)?;
        }
        Command::Delete(delete) => {
            let interactive = is_interactive();
            if interactive {
                if !prompt_yes_no(&format!("Delete event {}? [y/N] ", delete.uid))? {
                    return Err(invalid_input("deletion cancelled").into());
                }
            } else if !delete.yes {
                return Err(invalid_input("non-interactive deletion requires --yes").into());
            }
            let recurring = event_is_recurring(&root, &delete.calendar, &delete.uid)?;
            let scope = mutation_scope(recurring, delete.scope)?;
            let recurrence_id = recurrence_id_for(scope, delete.recurrence_id)?;
            let result = delete_event(
                &root,
                &delete.calendar,
                &delete.uid,
                recurrence_id.as_deref(),
                scope,
            )?;
            print_warnings(result.warnings.clone());
            write_json(&result)?;
        }
    }
    Ok(())
}

fn agenda_for_calendars(
    root: &std::path::Path,
    config_path: &std::path::Path,
    date: Date,
    included: &[String],
    excluded: &[String],
) -> Result<calendar::AgendaResult, Box<dyn Error>> {
    let mut discovery = discover_calendars(root)?;
    let mut warnings = discovery.warnings;
    warnings.extend(apply_preferences(&mut discovery.calendars, config_path)?);
    for id in included.iter().chain(excluded) {
        if !discovery
            .calendars
            .iter()
            .any(|calendar| calendar.id == *id)
        {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("calendar {id:?} not found"),
            )
            .into());
        }
    }
    let mut result = calendar::AgendaResult {
        warnings,
        ..Default::default()
    };
    for calendar in discovery.calendars.iter().filter(|calendar| {
        (included.is_empty() || included.contains(&calendar.id))
            && !excluded.contains(&calendar.id)
            && calendar.visible
    }) {
        let agenda = agenda_in_range(calendar.path(), date)?;
        result.warnings.extend(agenda.warnings);
        for (day, entries) in agenda.days {
            result.days.entry(day).or_default().extend(entries);
        }
    }
    Ok(result)
}

fn write_human_agenda(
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
struct CalendarsOutput {
    calendars: Vec<Calendar>,
}

fn calendar_config_path(override_path: Option<PathBuf>) -> io::Result<PathBuf> {
    if let Some(path) = override_path {
        return Ok(path);
    }
    let config_home = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        _ => {
            let home = std::env::var_os("HOME")
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
            PathBuf::from(home).join(".config")
        }
    };
    Ok(config_home.join("lumen/calendar.yaml"))
}

#[derive(serde::Serialize)]
struct EventsOutput {
    events: Vec<CalendarEventOccurrence>,
}

#[derive(serde::Serialize)]
struct AgendaOutput {
    days: std::collections::BTreeMap<String, Vec<calendar::AgendaEntry>>,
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

fn is_interactive() -> bool {
    io::stdin().is_terminal() && io::stderr().is_terminal()
}

fn invalid_input(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.to_owned())
}

fn required_value(value: Option<String>, label: &str, interactive: bool) -> io::Result<String> {
    match value {
        Some(value) if !value.trim().is_empty() => Ok(value),
        Some(_) => Err(invalid_input(&format!("{label} must not be empty"))),
        None if interactive => prompt_value(&format!("{label}: ")),
        None => Err(invalid_input(&format!(
            "--{label} is required outside an interactive terminal"
        ))),
    }
}

fn prompt_value(label: &str) -> io::Result<String> {
    eprint!("{label}");
    io::stderr().flush()?;
    let mut value = String::new();
    io::stdin().read_line(&mut value)?;
    let value = value.trim().to_owned();
    if value.is_empty() {
        return Err(invalid_input("a value is required"));
    }
    Ok(value)
}

fn prompt_yes_no(question: &str) -> io::Result<bool> {
    eprint!("{question}");
    io::stderr().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

fn prompt_calendar(root: &std::path::Path) -> Result<String, Box<dyn Error>> {
    let result = discover_calendars(root)?;
    print_warnings(result.warnings);
    if result.calendars.is_empty() {
        return Err(invalid_input("no calendar directories were discovered").into());
    }
    eprintln!("Select a calendar by ID:");
    for calendar in result.calendars {
        eprintln!("  {} — {}", calendar.id, calendar.display_name);
    }
    Ok(prompt_value("Calendar ID: ")?)
}

fn mutation_scope(
    recurring: bool,
    supplied: Option<ScopeArg>,
) -> Result<Option<RecurrenceScope>, Box<dyn Error>> {
    if !recurring {
        if supplied.is_some() {
            return Err(invalid_input("--scope only applies to recurring events").into());
        }
        return Ok(None);
    }
    let scope = match supplied {
        Some(scope) => scope,
        None if is_interactive() => loop {
            let value = prompt_value("Scope (all, upcoming, instance): ")?;
            match value.to_ascii_lowercase().as_str() {
                "all" => break ScopeArg::All,
                "upcoming" => break ScopeArg::Upcoming,
                "instance" => break ScopeArg::Instance,
                _ => eprintln!("Choose all, upcoming, or instance."),
            }
        },
        None => {
            return Err(invalid_input(
                "recurring event mutations require --scope all|upcoming|instance",
            )
            .into());
        }
    };
    Ok(Some(scope.into()))
}

fn recurrence_id_for(
    scope: Option<RecurrenceScope>,
    supplied: Option<String>,
) -> Result<Option<String>, Box<dyn Error>> {
    if matches!(
        scope,
        Some(RecurrenceScope::Upcoming | RecurrenceScope::Instance)
    ) {
        match supplied {
            Some(value) if !value.trim().is_empty() => Ok(Some(value)),
            Some(_) => Err(invalid_input("--recurrence-id must not be empty").into()),
            None if is_interactive() => Ok(Some(prompt_value(
                "Original recurrence slot (YYYYMMDD or YYYYMMDDTHHMMSS): ",
            )?)),
            None => {
                Err(invalid_input("upcoming and instance scopes require --recurrence-id").into())
            }
        }
    } else if supplied.is_some() {
        Err(invalid_input("--recurrence-id is only valid with upcoming or instance scope").into())
    } else {
        Ok(None)
    }
}
