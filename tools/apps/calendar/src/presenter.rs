//! Maps workspace data to the UI structs declared in ui/types.slint.

use std::{collections::HashMap, rc::Rc};

use jiff::civil::Date;
use slint::{Color, ModelRc, SharedString, VecModel};

use crate::{
    CalendarUi, ColorSlotUi, DayCellUi, EventDetailsUi, EventUi,
    model::{CalendarEntry, EventDetails, Occurrence, When},
    period::Period,
    theme::Palette,
};

use calendar::{ACCENT_SLOTS, format_minutes, minutes_between};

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
            .map(|calendar| (calendar.id.clone(), calendar.color_slot.clone()))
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
        all_day: occurrence.all_day(),
        local_start: occurrence.start_key().into(),
        local_end: occurrence.end_key().into(),
        date: occurrence.when.first_day().to_string().into(),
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
    }
}

fn time_label(occurrence: &Occurrence) -> String {
    match occurrence.when {
        When::AllDay { .. } => "All day".into(),
        When::Timed { start, end } => {
            format!("{} – {}", start.strftime("%H:%M"), end.strftime("%H:%M"))
        }
    }
}

fn duration_label(occurrence: &Occurrence) -> String {
    match occurrence.when {
        When::AllDay { .. } => "All day".into(),
        When::Timed { start, end } => format_minutes(minutes_between(start, end).max(0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_colors_uses_resolved_slot_and_falls_back_for_unknown() {
        let palette = Palette::default();
        let entries = [
            CalendarEntry {
                id: "a".into(),
                name: "A".into(),
                visible: true,
                color_slot: "base09".into(),
            },
            CalendarEntry {
                id: "b".into(),
                name: "B".into(),
                visible: true,
                color_slot: "base0C".into(),
            },
        ];
        let colors = CalendarColors::new(&palette, &entries);
        assert_eq!(colors.slot("a"), "base09");
        assert_eq!(colors.slot("b"), "base0C");
        assert_eq!(colors.slot("unknown"), ACCENT_SLOTS[0]);
    }
}
