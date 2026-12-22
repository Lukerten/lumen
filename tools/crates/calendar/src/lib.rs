mod agenda;
mod calendar_config;
mod calendars;
mod date;
mod details;
mod duration;
mod error;
mod events;
mod ical_time;
mod model;
mod mutation;
mod paths;
mod query;
mod reminders;
mod series;
mod source;
mod write;

pub use agenda::agenda_in_calendars;
pub use calendar_config::{
    CalendarPreferencePatch, load_calendars, reorder_calendars, update_preferences,
};
pub use calendars::{ACCENT_SLOTS, Calendar, CalendarDiscovery, fallback_color_slot};
pub use config::config_home;
pub use date::{Date, DateRange};
pub use duration::{format_minutes, minutes_between};
pub use error::CalendarError;
pub use model::{
    AgendaEntry, AgendaResult, CalendarDetailsResult, CalendarEventDetails,
    CalendarEventOccurrence, CalendarQueryResult, DetailsResult, EventDetails, EventOccurrence,
    QueryResult, ReminderMode, ReminderSettings,
};
pub use mutation::{
    EventDraft, EventPatch, Frequency, MutatedEvent, MutationResult, RecurrenceRule,
    RecurrenceScope, ReminderPatch, Weekday, add_event, delete_event, edit_event,
    event_is_recurring, move_event,
};
pub use paths::CalendarPaths;
pub use query::{CalendarFilter, calendar_event_details, events_in_calendars};
pub use reminders::{
    Reminder, ReminderId, ReminderQueryResult, ReminderSchedule, file_reminders, reminders_until,
};
pub use source::collect_direct_ics_files;
