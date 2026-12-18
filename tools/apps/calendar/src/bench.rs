//! Read-only synthetic backend for benchmarking the renderer independent of real data.

use jiff::Span;

use crate::{
    actions::{ActionError, CalendarAction},
    backend::{CalendarBackend, Loaded},
    model::{CalendarEntry, EventDetails, Occurrence, When},
    period::{Period, offset_days},
};

const SLOTS: [&str; 7] = [
    "base08", "base09", "base0A", "base0B", "base0C", "base0D", "base0E",
];
const QUARTER_HOURS_PER_DAY: usize = 22 * 4;

pub struct BenchBackend {
    event_count: usize,
}

impl BenchBackend {
    pub fn new(event_count: usize) -> Self {
        Self { event_count }
    }
}

impl CalendarBackend for BenchBackend {
    fn calendars(&self) -> Result<Loaded<Vec<CalendarEntry>>, ActionError> {
        let value = SLOTS
            .iter()
            .map(|slot| CalendarEntry {
                id: format!("bench-{slot}"),
                name: format!("Bench {slot}"),
                visible: true,
                color_slot: (*slot).to_owned(),
            })
            .collect();
        Ok(Loaded {
            value,
            warnings: Vec::new(),
        })
    }

    fn events(
        &self,
        period: Period,
        _calendar_ids: &[String],
    ) -> Result<Loaded<Vec<Occurrence>>, ActionError> {
        let days = period.days().count();
        let value = (0..self.event_count)
            .map(|index| synthetic(period, days, index))
            .collect();
        Ok(Loaded {
            value,
            warnings: Vec::new(),
        })
    }

    fn details(&self, _calendar_id: &str, _uid: &str) -> Result<Option<EventDetails>, ActionError> {
        Ok(Some(EventDetails::default()))
    }

    fn apply(&self, _action: CalendarAction) -> Result<(), ActionError> {
        Err(ActionError("Bench mode is read-only".into()))
    }
}

fn synthetic(period: Period, days: usize, index: usize) -> Occurrence {
    let midnight = offset_days(period.first, (index % days) as i64).at(0, 0, 0, 0);
    let start_minute = (index * 37) % QUARTER_HOURS_PER_DAY * 15;
    let length = 30 + (index % 4) * 15;
    let at = |minute: usize| {
        midnight
            .checked_add(Span::new().minutes(minute as i64))
            .unwrap_or(midnight)
    };
    Occurrence {
        calendar_id: format!("bench-{}", SLOTS[index % SLOTS.len()]),
        calendar_name: "Bench".into(),
        uid: format!("bench-{index}"),
        title: format!("Event {index}"),
        recurring: false,
        recurrence_id: None,
        when: When::Timed {
            start: at(start_minute),
            end: at(start_minute + length),
        },
    }
}
