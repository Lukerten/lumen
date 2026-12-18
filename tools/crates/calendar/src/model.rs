use std::collections::BTreeMap;

use serde::Serialize;

use crate::Date;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ReminderMode {
    /// No VALARM and no opt-out: the calendar's default applies.
    Fallback,
    /// The event opted out of reminders.
    Disabled,
    /// Only VALARMs with a relative trigger that the crate understands.
    Configured,
    /// Has VALARMs the crate cannot represent; they are left untouched.
    Unsupported,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReminderSettings {
    pub mode: ReminderMode,
    pub offsets_seconds: Vec<u32>,
}

#[derive(Debug, Serialize)]
pub struct EventOccurrence {
    pub uid: String,
    pub title: String,
    pub start: String,
    pub end: String,
    pub all_day: bool,
    pub floating: bool,
    pub timezone: Option<String>,
    pub recurring: bool,
    pub recurrence_id: Option<String>,
    pub recurrence_rule: Option<String>,
    pub reminders: ReminderSettings,
    pub local_start: String,
    pub local_end: String,
    /// "All day", or the length of the occurrence in the wording `format_minutes` uses.
    pub duration_label: String,
    #[serde(skip)]
    pub(crate) local_date: Date,
    #[serde(skip)]
    pub(crate) sort_start: i64,
    #[serde(skip)]
    pub(crate) local_time: Option<String>,
    #[serde(skip)]
    pub(crate) local_last_date: Date,
}

#[derive(Debug, Default)]
pub struct QueryResult {
    pub events: Vec<EventOccurrence>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct CalendarEventOccurrence {
    #[serde(flatten)]
    pub occurrence: EventOccurrence,
    pub calendar_id: String,
    pub calendar_name: String,
    pub color_slot: String,
}

#[derive(Debug, Default)]
pub struct CalendarQueryResult {
    pub events: Vec<CalendarEventOccurrence>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct AgendaEntry {
    pub title: String,
    pub time: String,
}

#[derive(Debug, Default)]
pub struct AgendaResult {
    pub days: BTreeMap<Date, Vec<AgendaEntry>>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct EventDetails {
    pub uid: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub location: Option<String>,
    pub organizer: Option<String>,
    pub url: Option<String>,
    pub status: Option<String>,
    pub recurrence_rule: Option<String>,
    pub reminders: ReminderSettings,
}

#[derive(Debug, Serialize)]
pub struct CalendarEventDetails {
    #[serde(flatten)]
    pub details: EventDetails,
    pub calendar_id: String,
    pub calendar_name: String,
}

#[derive(Debug, Default)]
pub struct CalendarDetailsResult {
    pub details: Option<CalendarEventDetails>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Default)]
pub struct DetailsResult {
    pub details: Option<EventDetails>,
    pub warnings: Vec<String>,
}
