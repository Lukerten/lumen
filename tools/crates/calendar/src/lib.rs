mod agenda;
mod calendar_config;
mod calendars;
mod date;
mod details;
mod events;
mod model;
mod mutation;
mod paths;
mod query;
mod reminders;
mod source;
mod write;

pub use agenda::{agenda_in_calendars, agenda_in_range};
pub use calendar_config::{
    CalendarPreferencePatch, apply_preferences, load_calendars, reorder_calendars,
    update_preferences,
};
pub use calendars::{Calendar, CalendarDiscovery, calendar_path, discover_calendars};
pub use date::{Date, DateError, DateRange};
pub use events::events_in_range;
pub use model::{
    AgendaEntry, AgendaResult, CalendarDetailsResult, CalendarEventDetails,
    CalendarEventOccurrence, CalendarQueryResult, DetailsResult, EventDetails, EventOccurrence,
    QueryResult, ReminderSettings,
};
pub use mutation::{
    EventDraft, EventPatch, MutatedEvent, MutationError, MutationResult, RecurrenceRule,
    RecurrenceScope, ReminderPatch, add_event, delete_event, edit_event, event_is_recurring,
    move_event,
};
pub use paths::CalendarPaths;
pub use query::{calendar_event_details, events_in_calendars};
pub use reminders::{Reminder, ReminderId, ReminderQueryResult, file_reminders, reminders_until};
pub use source::collect_direct_ics_files;
