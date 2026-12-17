//! Maps workspace data to the UI structs declared in ui/types.slint.

use std::{collections::HashMap, rc::Rc};

use jiff::civil::{Date, DateTime};
use slint::{Color, ModelRc, SharedString, VecModel};

use crate::{
    CalendarUi, ColorSlotUi, DayCellUi, EventDetailsUi, EventUi,
    model::{CalendarEntry, EventDetails, Occurrence},
    period::Period,
    theme::Palette,
};

/// Calendars without a configured color cycle through these.
/// They are also the colors offered in the calendar color picker.
const ACCENT_SLOTS: [&str; 8] = [
    "base08", "base09", "base0A", "base0B", "base0C", "base0D", "base0E", "base0F",
];

pub fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

/// Resolved color per calendar id.
pub struct CalendarColors<'a> {
    palette: &'a Palette,
    slots: HashMap<String, String>,
}

impl<'a> CalendarColors<'a> {
    pub fn new(palette: &'a Palette, calendars: &[CalendarEntry]) -> Self {
        let slots = calendars
            .iter()
            .enumerate()
            .map(|(index, calendar)| (calendar.id.clone(), color_slot(calendar, index)))
            .collect();
        Self { palette, slots }
    }

    pub fn slot(&self, calendar_id: &str) -> &str {
        self.slots
            .get(calendar_id)
            .map_or(ACCENT_SLOTS[0], String::as_str)
    }

    pub fn color(&self, calendar_id: &str) -> Color {
        self.palette.slot(self.slot(calendar_id))
    }
}

fn color_slot(calendar: &CalendarEntry, index: usize) -> String {
    calendar
        .color_slot
        .clone()
        .unwrap_or_else(|| ACCENT_SLOTS[index % ACCENT_SLOTS.len()].to_owned())
}

pub fn calendars(entries: &[CalendarEntry], colors: &CalendarColors) -> Vec<CalendarUi> {
    entries
        .iter()
        .map(|calendar| CalendarUi {
            id: calendar.id.as_str().into(),
            name: calendar.name.as_str().into(),
            color: colors.color(&calendar.id),
            color_slot: colors.slot(&calendar.id).into(),
            visible: calendar.visible,
        })
        .collect()
}

pub fn color_slots(palette: &Palette) -> Vec<ColorSlotUi> {
    ACCENT_SLOTS
        .iter()
        .map(|slot| ColorSlotUi {
            slot: (*slot).into(),
            color: palette.slot(slot),
        })
        .collect()
}

pub fn event(occurrence: &Occurrence, colors: &CalendarColors) -> EventUi {
    EventUi {
        calendar_id: occurrence.calendar_id.as_str().into(),
        calendar_name: occurrence.calendar_name.as_str().into(),
        uid: occurrence.uid.as_str().into(),
        recurrence_id: occurrence
            .recurrence_id
            .as_deref()
            .unwrap_or_default()
            .into(),
        recurring: occurrence.recurring,
        title: occurrence.title.as_str().into(),
        color: colors.color(&occurrence.calendar_id),
        all_day: occurrence.all_day,
        local_start: occurrence.local_start.as_str().into(),
        local_end: occurrence.local_end.as_str().into(),
        date: occurrence
            .start_date()
            .map(|date| date.to_string())
            .unwrap_or_default()
            .into(),
        time_label: time_label(occurrence).into(),
        duration_label: duration_label(occurrence).into(),
    }
}

/// One cell per day of `period`; `overflow[i]` is the hidden-event count of day `i`
/// (missing entries mean none).
pub fn day_cells(
    period: Period,
    in_period: impl Fn(Date) -> bool,
    today: Date,
    selected: Date,
    overflow: &[i32],
) -> Vec<DayCellUi> {
    period
        .days()
        .enumerate()
        .map(|(index, date)| DayCellUi {
            date: date.to_string().into(),
            day_label: date.day().to_string().into(),
            weekday_label: date.strftime("%a").to_string().into(),
            in_period: in_period(date),
            is_today: date == today,
            is_selected: date == selected,
            overflow: overflow.get(index).copied().unwrap_or_default(),
        })
        .collect()
}

/// `events[i]` must be the UI form of `occurrences[i]`.
pub fn events_on(date: Date, events: &[EventUi], occurrences: &[Occurrence]) -> Vec<EventUi> {
    occurrences
        .iter()
        .zip(events)
        .filter(|(occurrence, _)| occurrence.occurs_on(date))
        .map(|(_, event)| event.clone())
        .collect()
}

pub fn details(details: Option<&EventDetails>) -> EventDetailsUi {
    let Some(details) = details else {
        return EventDetailsUi::default();
    };
    let text = |value: &Option<String>| SharedString::from(value.as_deref().unwrap_or_default());
    EventDetailsUi {
        loaded: true,
        description: text(&details.description),
        location: text(&details.location),
        organizer: text(&details.organizer),
        url: text(&details.url),
        status: text(&details.status),
        recurrence_rule: text(&details.recurrence_rule),
    }
}

fn time_label(occurrence: &Occurrence) -> String {
    if occurrence.all_day {
        return "All day".into();
    }
    let (Some(start), Some(end)) = (occurrence.start(), occurrence.end()) else {
        return String::new();
    };
    format!("{} – {}", start.strftime("%H:%M"), end.strftime("%H:%M"))
}

fn duration_label(occurrence: &Occurrence) -> String {
    if occurrence.all_day {
        return "All day".into();
    }
    let (Some(start), Some(end)) = (occurrence.start(), occurrence.end()) else {
        return String::new();
    };
    format_minutes(minutes_between(start, end))
}

fn minutes_between(start: DateTime, end: DateTime) -> i64 {
    start
        .until(end)
        .and_then(|span| span.total(jiff::Unit::Minute))
        .map_or(0, |minutes| minutes.round() as i64)
        .max(0)
}

/// The one duration wording shared by the agenda and the editor: "45 min", "1 h 30 min", "2 d 3 h".
pub fn format_minutes(minutes: i64) -> String {
    const MINUTES_PER_HOUR: i64 = 60;
    const MINUTES_PER_DAY: i64 = 24 * MINUTES_PER_HOUR;
    let parts = [
        (minutes / MINUTES_PER_DAY, "d"),
        (minutes % MINUTES_PER_DAY / MINUTES_PER_HOUR, "h"),
        (minutes % MINUTES_PER_HOUR, "min"),
    ];
    let label: Vec<String> = parts
        .iter()
        .filter(|(count, _)| *count != 0)
        .map(|(count, unit)| format!("{count} {unit}"))
        .collect();
    if label.is_empty() {
        "0 min".into()
    } else {
        label.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_read_naturally() {
        assert_eq!(format_minutes(45), "45 min");
        assert_eq!(format_minutes(60), "1 h");
        assert_eq!(format_minutes(180), "3 h");
        assert_eq!(format_minutes(90), "1 h 30 min");
        assert_eq!(format_minutes(0), "0 min");
        assert_eq!(format_minutes(24 * 60), "1 d");
        assert_eq!(format_minutes(2 * 24 * 60 + 180), "2 d 3 h");
        assert_eq!(format_minutes(24 * 60 + 5), "1 d 5 min");
    }

    #[test]
    fn unconfigured_calendars_cycle_fallback_colors() {
        let calendar = |id: &str| CalendarEntry {
            id: id.into(),
            name: id.into(),
            visible: true,
            color_slot: None,
        };
        assert_eq!(color_slot(&calendar("a"), 1), "base09");
        let configured = CalendarEntry {
            color_slot: Some("base0C".into()),
            ..calendar("b")
        };
        assert_eq!(color_slot(&configured, 1), "base0C");
    }
}
