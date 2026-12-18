use std::collections::HashMap;

use calendar::{ACCENT_SLOTS, format_minutes, minutes_between};
use jiff::civil::Date;

use crate::{
    model::{CalendarEntry, EventDetails, Occurrence, When},
    period::Period,
    theme::Palette,
    types::{CalendarRow, ColorSlot, DayCell, EventDetailsView, EventItem, Rgb},
};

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

    pub fn color(&self, calendar_id: &str) -> Rgb {
        self.palette.slot(self.slot(calendar_id))
    }
}

pub fn calendars(entries: &[CalendarEntry], colors: &CalendarColors) -> Vec<CalendarRow> {
    entries
        .iter()
        .map(|calendar| CalendarRow {
            id: calendar.id.clone(),
            name: calendar.name.clone(),
            color: colors.color(&calendar.id),
            color_slot: colors.slot(&calendar.id).to_owned(),
            visible: calendar.visible,
        })
        .collect()
}

pub fn color_slots(palette: &Palette) -> Vec<ColorSlot> {
    ACCENT_SLOTS
        .iter()
        .map(|slot| ColorSlot {
            slot: (*slot).to_owned(),
            color: palette.slot(slot),
        })
        .collect()
}

pub fn event(occurrence: &Occurrence, colors: &CalendarColors) -> EventItem {
    EventItem {
        calendar_id: occurrence.calendar_id.clone(),
        calendar_name: occurrence.calendar_name.clone(),
        uid: occurrence.uid.clone(),
        recurrence_id: occurrence.recurrence_id.clone().unwrap_or_default(),
        recurring: occurrence.recurring,
        title: occurrence.title.clone(),
        color: colors.color(&occurrence.calendar_id),
        all_day: occurrence.all_day(),
        local_start: occurrence.start_key(),
        local_end: occurrence.end_key(),
        date: occurrence.when.first_day().to_string(),
        time_label: time_label(occurrence),
        duration_label: duration_label(occurrence),
    }
}

pub fn day_cells(
    period: Period,
    in_period: impl Fn(Date) -> bool,
    today: Date,
    selected: Date,
    overflow: &[i32],
) -> Vec<DayCell> {
    period
        .days()
        .enumerate()
        .map(|(index, date)| DayCell {
            date,
            date_iso: date.to_string(),
            day_label: date.day().to_string(),
            weekday_label: date.strftime("%a").to_string(),
            in_period: in_period(date),
            is_today: date == today,
            is_selected: date == selected,
            overflow: overflow.get(index).copied().unwrap_or_default(),
        })
        .collect()
}

pub fn events_on(date: Date, events: &[EventItem], occurrences: &[Occurrence]) -> Vec<EventItem> {
    occurrences
        .iter()
        .zip(events)
        .filter(|(occurrence, _)| occurrence.occurs_on(date))
        .map(|(_, event)| event.clone())
        .collect()
}

pub fn details(details: Option<&EventDetails>) -> EventDetailsView {
    let Some(details) = details else {
        return EventDetailsView::default();
    };
    EventDetailsView {
        loaded: true,
        description: details.description.clone().unwrap_or_default(),
        location: details.location.clone().unwrap_or_default(),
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
