use std::path::PathBuf;

use calendar::{Date, RecurrenceScope};
use clap::{Args as ClapArgs, Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(version, about = "Read and update local calendar files")]
pub(super) struct Args {
    #[arg(long, global = true)]
    pub(super) root: Option<PathBuf>,
    #[arg(long, global = true)]
    pub(super) config: Option<PathBuf>,
    #[command(subcommand)]
    pub(super) command: Command,
}

#[derive(Debug, Subcommand)]
pub(super) enum Command {
    Agenda {
        #[arg(long, value_name = "YYYY-MM-DD")]
        date: Date,
        #[arg(long = "include-calendar", value_name = "ID")]
        include_calendars: Vec<String>,
        #[arg(long = "exclude-calendar", value_name = "ID")]
        exclude_calendars: Vec<String>,
        #[arg(long)]
        human: bool,
    },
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
pub(super) enum EventCommand {
    List(EventListArgs),
    Show {
        #[arg(value_name = "CALENDAR_ID")]
        calendar: String,
        #[arg(value_name = "UID")]
        uid: String,
    },
    Add(EventAddArgs),
    Edit(EventEditArgs),
    Move(EventMoveArgs),
    Delete(EventDeleteArgs),
}

#[derive(Debug, Subcommand)]
pub(super) enum CalendarCommand {
    List,
    Set(CalendarSetArgs),
    Reorder(CalendarReorderArgs),
}

#[derive(Debug, ClapArgs)]
pub(super) struct CalendarReorderArgs {
    #[arg(required = true, value_name = "ID")]
    pub(super) calendars: Vec<String>,
}

#[derive(Debug, ClapArgs)]
pub(super) struct CalendarSetArgs {
    #[arg(long, value_name = "ID")]
    pub(super) calendar: String,
    #[arg(long, value_name = "NAME", conflicts_with = "reset_name")]
    pub(super) name: Option<String>,
    #[arg(long)]
    pub(super) reset_name: bool,
    #[arg(long, conflicts_with = "hidden")]
    pub(super) visible: bool,
    #[arg(long, conflicts_with = "visible")]
    pub(super) hidden: bool,
    #[arg(long, value_name = "BASE16_SLOT", conflicts_with = "reset_color")]
    pub(super) color: Option<String>,
    #[arg(long)]
    pub(super) reset_color: bool,
}

#[derive(Debug, ClapArgs)]
pub(super) struct EventListArgs {
    #[arg(long, value_name = "YYYY-MM-DD")]
    pub(super) from: Date,
    #[arg(long, value_name = "YYYY-MM-DD")]
    pub(super) to: Option<Date>,
    #[arg(long = "calendar", value_name = "ID")]
    pub(super) calendars: Vec<String>,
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
    #[arg(value_name = "CALENDAR_ID")]
    pub(super) calendar: Option<String>,
    #[arg(long, value_name = "UID")]
    pub(super) uid: Option<String>,
    #[arg(long, value_name = "TITLE")]
    pub(super) title: Option<String>,
    #[arg(long, value_name = "YYYY-MM-DD[THH:MM[:SS]]")]
    pub(super) start: Option<String>,
    #[arg(long, value_name = "YYYY-MM-DD[THH:MM[:SS]]")]
    pub(super) end: Option<String>,
    #[arg(long)]
    pub(super) all_day: bool,
    #[arg(long, value_name = "TEXT")]
    pub(super) description: Option<String>,
    #[arg(long, value_name = "TEXT")]
    pub(super) location: Option<String>,
    #[arg(long, value_enum)]
    pub(super) frequency: Option<FrequencyArg>,
    #[arg(long, requires = "frequency", value_name = "N")]
    pub(super) interval: Option<u32>,
    #[arg(
        long = "weekday",
        requires = "frequency",
        value_enum,
        value_name = "DAY"
    )]
    pub(super) weekdays: Vec<WeekdayArg>,
    #[arg(
        long,
        requires = "frequency",
        conflicts_with = "count",
        value_name = "YYYY-MM-DD"
    )]
    pub(super) until: Option<String>,
    #[arg(
        long,
        requires = "frequency",
        conflicts_with = "until",
        value_name = "N"
    )]
    pub(super) count: Option<u32>,
    #[arg(long = "reminder-before", value_name = "OFFSET")]
    pub(super) reminders: Vec<String>,
    #[arg(long, conflicts_with = "reminders")]
    pub(super) no_reminder: bool,
}

#[derive(Debug, ClapArgs)]
pub(super) struct EventEditArgs {
    #[arg(value_name = "CALENDAR_ID")]
    pub(super) calendar: String,
    #[arg(value_name = "UID")]
    pub(super) uid: String,
    #[arg(long, value_name = "YYYY-MM-DD")]
    pub(super) start_date: Option<String>,
    #[arg(long, value_name = "YYYY-MM-DD")]
    pub(super) end_date: Option<String>,
    #[arg(long, value_name = "HH:MM[:SS]")]
    pub(super) start_time: Option<String>,
    #[arg(long, value_name = "HH:MM[:SS]")]
    pub(super) end_time: Option<String>,
    #[arg(long, value_name = "TEXT")]
    pub(super) title: Option<String>,
    #[arg(long, value_name = "TEXT", conflicts_with = "clear_description")]
    pub(super) description: Option<String>,
    #[arg(long)]
    pub(super) clear_description: bool,
    #[arg(long, value_name = "TEXT", conflicts_with = "clear_location")]
    pub(super) location: Option<String>,
    #[arg(long)]
    pub(super) clear_location: bool,
    #[arg(long, value_name = "YYYYMMDD[THHMMSS[Z]]")]
    pub(super) recurrence_id: Option<String>,
    #[arg(long, value_enum)]
    pub(super) scope: Option<ScopeArg>,
    #[arg(long = "reminder-before", value_name = "OFFSET")]
    pub(super) reminders: Vec<String>,
    #[arg(long, conflicts_with = "reminders")]
    pub(super) no_reminder: bool,
}

#[derive(Debug, ClapArgs)]
pub(super) struct EventMoveArgs {
    #[arg(value_name = "CALENDAR_ID")]
    pub(super) calendar: String,
    #[arg(value_name = "UID")]
    pub(super) uid: String,
    #[arg(long, value_name = "ID")]
    pub(super) target_calendar: Option<String>,
    #[arg(long, value_name = "YYYY-MM-DD[THH:MM[:SS]][Z]")]
    pub(super) start: String,
    #[arg(long, value_name = "YYYY-MM-DD[THH:MM[:SS]][Z]")]
    pub(super) end: Option<String>,
    #[arg(long, value_name = "YYYYMMDD[THHMMSS[Z]]")]
    pub(super) recurrence_id: Option<String>,
    #[arg(long, value_enum)]
    pub(super) scope: Option<ScopeArg>,
}

#[derive(Debug, ClapArgs)]
pub(super) struct EventDeleteArgs {
    #[arg(value_name = "CALENDAR_ID")]
    pub(super) calendar: String,
    #[arg(value_name = "UID")]
    pub(super) uid: String,
    #[arg(long, value_name = "YYYYMMDD[THHMMSS[Z]]")]
    pub(super) recurrence_id: Option<String>,
    #[arg(long, value_enum)]
    pub(super) scope: Option<ScopeArg>,
    #[arg(long)]
    pub(super) yes: bool,
}
