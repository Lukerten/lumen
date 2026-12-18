use std::path::PathBuf;

use calendar::{Date, RecurrenceScope};
use clap::{Args as ClapArgs, Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(version, about = "Read and update local calendar files")]
pub(super) struct Args {
    /// Calendar root directory (defaults to ~/Calendars).
    #[arg(long, global = true)]
    pub(super) root: Option<PathBuf>,
    /// Calendar settings file (defaults to $XDG_CONFIG_HOME/lumen/calendar.yaml).
    #[arg(long, global = true)]
    pub(super) config: Option<PathBuf>,
    #[command(subcommand)]
    pub(super) command: Command,
}

#[derive(Debug, Subcommand)]
pub(super) enum Command {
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
    /// Change an event's dates, times, title, description, or location.
    Edit(EventEditArgs),
    /// Reschedule an event or move it to another calendar.
    Move(EventMoveArgs),
    /// Delete an event. Non-interactive use requires --yes.
    Delete(EventDeleteArgs),
}

#[derive(Debug, Subcommand)]
pub(super) enum CalendarCommand {
    /// List calendars with their effective preferences.
    List,
    /// Partially update a calendar's display preferences.
    Set(CalendarSetArgs),
    /// Persist the complete calendar order (IDs in display order).
    Reorder(CalendarReorderArgs),
}

#[derive(Debug, ClapArgs)]
pub(super) struct CalendarReorderArgs {
    /// Calendar IDs in the desired order. Include every discovered ID once.
    #[arg(required = true, value_name = "ID")]
    pub(super) calendars: Vec<String>,
}

#[derive(Debug, ClapArgs)]
pub(super) struct CalendarSetArgs {
    /// Stable ID of the calendar to update.
    #[arg(long, value_name = "ID")]
    pub(super) calendar: String,
    /// Override the calendar's display name.
    #[arg(long, value_name = "NAME", conflicts_with = "reset_name")]
    pub(super) name: Option<String>,
    /// Remove the display-name override.
    #[arg(long)]
    pub(super) reset_name: bool,
    /// Make the calendar visible.
    #[arg(long, conflicts_with = "hidden")]
    pub(super) visible: bool,
    /// Hide the calendar from the menu agenda.
    #[arg(long, conflicts_with = "visible")]
    pub(super) hidden: bool,
    /// Set the calendar's Base16 color slot (base00 through base0F).
    #[arg(long, value_name = "BASE16_SLOT", conflicts_with = "reset_color")]
    pub(super) color: Option<String>,
    /// Remove the color override and use the theme accent.
    #[arg(long)]
    pub(super) reset_color: bool,
}

#[derive(Debug, ClapArgs)]
pub(super) struct EventListArgs {
    /// First date to include.
    #[arg(long, value_name = "YYYY-MM-DD")]
    pub(super) from: Date,
    /// Last date to include; defaults to --from.
    #[arg(long, value_name = "YYYY-MM-DD")]
    pub(super) to: Option<Date>,
    /// Restrict results to these calendar IDs. Repeat to select multiple calendars.
    #[arg(long = "calendar", value_name = "ID")]
    pub(super) calendars: Vec<String>,
    /// Include hidden calendars in the results.
    #[arg(long)]
    pub(super) include_hidden: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(super) enum ScopeArg {
    All,
    Upcoming,
    Instance,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(super) enum FrequencyArg {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl From<FrequencyArg> for calendar::Frequency {
    fn from(value: FrequencyArg) -> Self {
        match value {
            FrequencyArg::Daily => Self::Daily,
            FrequencyArg::Weekly => Self::Weekly,
            FrequencyArg::Monthly => Self::Monthly,
            FrequencyArg::Yearly => Self::Yearly,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(super) enum WeekdayArg {
    Mo,
    Tu,
    We,
    Th,
    Fr,
    Sa,
    Su,
}

impl From<WeekdayArg> for calendar::Weekday {
    fn from(value: WeekdayArg) -> Self {
        match value {
            WeekdayArg::Mo => Self::Monday,
            WeekdayArg::Tu => Self::Tuesday,
            WeekdayArg::We => Self::Wednesday,
            WeekdayArg::Th => Self::Thursday,
            WeekdayArg::Fr => Self::Friday,
            WeekdayArg::Sa => Self::Saturday,
            WeekdayArg::Su => Self::Sunday,
        }
    }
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
pub(super) struct EventAddArgs {
    /// Calendar ID. Omit in an interactive terminal to choose one from a prompt.
    #[arg(value_name = "CALENDAR_ID")]
    pub(super) calendar: Option<String>,
    /// Event UID. Required outside an interactive terminal.
    #[arg(long, value_name = "UID")]
    pub(super) uid: Option<String>,
    /// Event title. Prompted for when omitted in an interactive terminal.
    #[arg(long, value_name = "TITLE")]
    pub(super) title: Option<String>,
    /// Event start date/time.
    #[arg(long, value_name = "YYYY-MM-DD[THH:MM[:SS]]")]
    pub(super) start: Option<String>,
    /// End date/time; for all-day events, use the exclusive end date.
    #[arg(long, value_name = "YYYY-MM-DD[THH:MM[:SS]]")]
    pub(super) end: Option<String>,
    /// Create an all-day event using date-only DTSTART/DTEND values.
    #[arg(long)]
    pub(super) all_day: bool,
    /// Optional event description.
    #[arg(long, value_name = "TEXT")]
    pub(super) description: Option<String>,
    /// Optional event location.
    #[arg(long, value_name = "TEXT")]
    pub(super) location: Option<String>,
    /// Create a recurring series (combine with --interval, --weekday, --until, or --count).
    #[arg(long, value_enum)]
    pub(super) frequency: Option<FrequencyArg>,
    /// Repeat every N frequency units (positive, default 1).
    #[arg(long, requires = "frequency", value_name = "N")]
    pub(super) interval: Option<u32>,
    /// Weekly recurrence weekday (repeatable; e.g. --weekday mo --weekday we).
    #[arg(
        long = "weekday",
        requires = "frequency",
        value_enum,
        value_name = "DAY"
    )]
    pub(super) weekdays: Vec<WeekdayArg>,
    /// End recurrence on this date (mutually exclusive with --count).
    #[arg(
        long,
        requires = "frequency",
        conflicts_with = "count",
        value_name = "YYYY-MM-DD"
    )]
    pub(super) until: Option<String>,
    /// Stop after this many occurrences (mutually exclusive with --until).
    #[arg(
        long,
        requires = "frequency",
        conflicts_with = "until",
        value_name = "N"
    )]
    pub(super) count: Option<u32>,
    /// Add a reminder before start (repeatable; e.g. 15m, 2h, 1d).
    #[arg(long = "reminder-before", value_name = "OFFSET")]
    pub(super) reminders: Vec<String>,
    /// Disable the monitor's default fallback reminder.
    #[arg(long, conflicts_with = "reminders")]
    pub(super) no_reminder: bool,
}

#[derive(Debug, ClapArgs)]
pub(super) struct EventEditArgs {
    /// Stable ID of the calendar containing the event.
    #[arg(value_name = "CALENDAR_ID")]
    pub(super) calendar: String,
    /// UID of the event to change.
    #[arg(value_name = "UID")]
    pub(super) uid: String,
    /// New event start date (YYYY-MM-DD).
    #[arg(long, value_name = "YYYY-MM-DD")]
    pub(super) start_date: Option<String>,
    /// New event end date (YYYY-MM-DD).
    #[arg(long, value_name = "YYYY-MM-DD")]
    pub(super) end_date: Option<String>,
    /// New event start time (HH:MM[:SS]).
    #[arg(long, value_name = "HH:MM[:SS]")]
    pub(super) start_time: Option<String>,
    /// New event end time (HH:MM[:SS]).
    #[arg(long, value_name = "HH:MM[:SS]")]
    pub(super) end_time: Option<String>,
    /// Replace the event title.
    #[arg(long, value_name = "TEXT")]
    pub(super) title: Option<String>,
    /// Replace the event description.
    #[arg(long, value_name = "TEXT", conflicts_with = "clear_description")]
    pub(super) description: Option<String>,
    /// Remove the event description.
    #[arg(long)]
    pub(super) clear_description: bool,
    /// Replace the event location.
    #[arg(long, value_name = "TEXT", conflicts_with = "clear_location")]
    pub(super) location: Option<String>,
    /// Remove the event location.
    #[arg(long)]
    pub(super) clear_location: bool,
    /// Original recurrence slot; required for upcoming/instance scope.
    #[arg(long, value_name = "YYYYMMDD[THHMMSS[Z]]")]
    pub(super) recurrence_id: Option<String>,
    /// Recurrence range to edit. Required for recurring events.
    #[arg(long, value_enum)]
    pub(super) scope: Option<ScopeArg>,
    /// Replace configured reminders (repeatable; e.g. 15m, 2h, 1d).
    #[arg(long = "reminder-before", value_name = "OFFSET")]
    pub(super) reminders: Vec<String>,
    /// Remove configured reminders and disable the fallback.
    #[arg(long, conflicts_with = "reminders")]
    pub(super) no_reminder: bool,
}

#[derive(Debug, ClapArgs)]
pub(super) struct EventMoveArgs {
    /// Stable ID of the calendar currently containing the event.
    #[arg(value_name = "CALENDAR_ID")]
    pub(super) calendar: String,
    /// UID of the event to move.
    #[arg(value_name = "UID")]
    pub(super) uid: String,
    /// Destination calendar ID; defaults to the current calendar.
    #[arg(long, value_name = "ID")]
    pub(super) target_calendar: Option<String>,
    /// New event start date/time.
    #[arg(long, value_name = "YYYY-MM-DD[THH:MM[:SS]][Z]")]
    pub(super) start: String,
    /// New end date/time; omitted to preserve the event's duration.
    #[arg(long, value_name = "YYYY-MM-DD[THH:MM[:SS]][Z]")]
    pub(super) end: Option<String>,
    /// Original recurrence slot; required for upcoming/instance scope.
    #[arg(long, value_name = "YYYYMMDD[THHMMSS[Z]]")]
    pub(super) recurrence_id: Option<String>,
    /// Recurrence range to move. Required for recurring events.
    #[arg(long, value_enum)]
    pub(super) scope: Option<ScopeArg>,
}

#[derive(Debug, ClapArgs)]
pub(super) struct EventDeleteArgs {
    /// Stable ID of the calendar containing the event.
    #[arg(value_name = "CALENDAR_ID")]
    pub(super) calendar: String,
    /// UID of the event to delete.
    #[arg(value_name = "UID")]
    pub(super) uid: String,
    /// Original recurrence slot; required for upcoming/instance scope.
    #[arg(long, value_name = "YYYYMMDD[THHMMSS[Z]]")]
    pub(super) recurrence_id: Option<String>,
    /// Recurrence range to delete. Required for recurring events.
    #[arg(long, value_enum)]
    pub(super) scope: Option<ScopeArg>,
    /// Confirm deletion in non-interactive use.
    #[arg(long)]
    pub(super) yes: bool,
}
