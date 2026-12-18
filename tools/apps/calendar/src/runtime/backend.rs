use crate::{
    actions::{ActionError, CalendarAction},
    model::{CalendarEntry, EventDetails, Occurrence},
    period::Period,
};

pub struct Loaded<T> {
    pub value: T,
    pub warnings: Vec<String>,
}

pub trait CalendarBackend {
    fn calendars(&self) -> Result<Loaded<Vec<CalendarEntry>>, ActionError>;
    fn events(
        &self,
        period: Period,
        calendar_ids: &[String],
    ) -> Result<Loaded<Vec<Occurrence>>, ActionError>;
    fn details(&self, calendar_id: &str, uid: &str) -> Result<Option<EventDetails>, ActionError>;
    fn apply(&self, action: CalendarAction) -> Result<(), ActionError>;
}
