//! Backend over the vdir tree in ~/Calendars, using the calendar crate in-process.

use std::str::FromStr;

use calendar::{
    CalendarEventOccurrence, Date, DateRange, calendar_event_details, events_in_calendars,
    load_calendars,
};

use crate::{
    actions::{self, ActionError, CalendarAction},
    backend::{CalendarBackend, Loaded},
    model::{CalendarEntry, EventDetails, Occurrence},
    period::Period,
};

pub use calendar::CalendarPaths;

pub struct DiskBackend {
    paths: CalendarPaths,
}

impl DiskBackend {
    pub fn new(paths: CalendarPaths) -> Self {
        Self { paths }
    }
}

impl CalendarBackend for DiskBackend {
    fn calendars(&self) -> Result<Loaded<Vec<CalendarEntry>>, ActionError> {
        let discovery = load_calendars(&self.paths.root, &self.paths.config)
            .map_err(load_error("calendars"))?;
        let warnings = discovery.warnings;
        let value = discovery
            .calendars
            .into_iter()
            .map(|calendar| CalendarEntry {
                id: calendar.id,
                name: calendar.display_name,
                visible: calendar.visible,
                color_slot: calendar.color,
            })
            .collect();
        Ok(Loaded { value, warnings })
    }

    fn events(
        &self,
        period: Period,
        calendar_ids: &[String],
    ) -> Result<Loaded<Vec<Occurrence>>, ActionError> {
        if calendar_ids.is_empty() {
            return Ok(Loaded {
                value: Vec::new(),
                warnings: Vec::new(),
            });
        }
        let query = events_in_calendars(
            &self.paths.root,
            &self.paths.config,
            date_range(period)?,
            calendar_ids,
        )
        .map_err(load_error("events"))?;
        let value = query.events.into_iter().map(occurrence).collect();
        Ok(Loaded {
            value,
            warnings: query.warnings,
        })
    }

    fn details(&self, calendar_id: &str, uid: &str) -> Result<Option<EventDetails>, ActionError> {
        let result = calendar_event_details(&self.paths.root, &self.paths.config, calendar_id, uid)
            .map_err(load_error("event details"))?;
        Ok(result.details.map(|found| {
            let details = found.details;
            EventDetails {
                description: details.description,
                location: details.location,
            }
        }))
    }

    fn apply(&self, action: CalendarAction) -> Result<(), ActionError> {
        actions::apply(&self.paths, action)
    }
}

fn occurrence(event: CalendarEventOccurrence) -> Occurrence {
    let item = event.occurrence;
    Occurrence {
        calendar_id: event.calendar_id,
        calendar_name: event.calendar_name,
        uid: item.uid,
        title: item.title,
        all_day: item.all_day,
        recurring: item.recurring,
        recurrence_id: item.recurrence_id,
        local_start: item.local_start,
        local_end: item.local_end,
    }
}

fn date_range(period: Period) -> Result<DateRange, ActionError> {
    let convert = |date: jiff::civil::Date| Date::from_str(&date.to_string());
    let (from, through) = (convert(period.first), convert(period.last));
    from.and_then(|from| DateRange::new(from, through?))
        .map_err(load_error("date range"))
}

fn load_error<E: std::fmt::Display>(what: &str) -> impl Fn(E) -> ActionError + '_ {
    move |error| ActionError(format!("Could not load {what}: {error}"))
}
