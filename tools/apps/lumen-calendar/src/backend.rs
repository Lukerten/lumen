//! Port between the workspace and wherever calendar data lives.

use crate::{
    actions::{ActionError, CalendarAction},
    model::{CalendarEntry, EventDetails, Occurrence},
    period::Period,
};

/// A loaded value plus non-fatal warnings worth logging.
pub struct Loaded<T> {
    pub value: T,
    pub warnings: Vec<String>,
}

pub trait CalendarBackend {
    /// All calendars in display order, with preferences applied.
    fn calendars(&self) -> Result<Loaded<Vec<CalendarEntry>>, ActionError>;
    /// Occurrences of the given calendars that overlap `period`.
    fn events(
        &self,
        period: Period,
        calendar_ids: &[String],
    ) -> Result<Loaded<Vec<Occurrence>>, ActionError>;
    /// Extended fields of one event; `None` if it no longer exists.
    fn details(&self, calendar_id: &str, uid: &str) -> Result<Option<EventDetails>, ActionError>;
    fn apply(&self, action: CalendarAction) -> Result<(), ActionError>;
}
