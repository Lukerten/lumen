use crate::{
    actions::{CalendarAction, EventRef},
    editor_dates::MINUTES_PER_DAY,
    types::{DayCell, WeekEvent},
};

pub enum DropOutcome {
    Move(CalendarAction),
    OpenMoveEditor,
}

pub fn plan_drop(
    item: &WeekEvent,
    week_days: &[DayCell],
    day: usize,
    requested_start: i32,
) -> DropOutcome {
    if day >= week_days.len() || item.event.recurring || spans_midnight(item, week_days) {
        return DropOutcome::OpenMoveEditor;
    }
    let duration = item.end_minute - item.start_minute;
    let start = requested_start.min(MINUTES_PER_DAY - duration).max(0);
    let date = &week_days[day].date_iso;
    let end = if start + duration < MINUTES_PER_DAY {
        moment(date, start + duration)
    } else if let Some(next) = next_midnight(week_days, day) {
        next
    } else {
        return DropOutcome::OpenMoveEditor;
    };
    let event = EventRef {
        calendar_id: item.event.calendar_id.clone(),
        uid: item.event.uid.clone(),
        recurring: item.event.recurring,
        recurrence_id: (!item.event.recurrence_id.is_empty())
            .then(|| item.event.recurrence_id.clone()),
    };
    DropOutcome::Move(CalendarAction::Move {
        event,
        target_calendar_id: item.event.calendar_id.clone(),
        start: moment(date, start),
        end,
        scope: None,
    })
}

fn spans_midnight(item: &WeekEvent, week_days: &[DayCell]) -> bool {
    let day = usize::try_from(item.day).ok();
    let expected = day.and_then(|d| next_midnight(week_days, d));
    item.end_minute >= MINUTES_PER_DAY && expected.as_deref() != Some(item.event.local_end.as_str())
}

fn next_midnight(week_days: &[DayCell], day: usize) -> Option<String> {
    week_days
        .get(day + 1)
        .map(|cell| format!("{}T00:00:00", cell.date_iso))
}

fn moment(date: &str, minute: i32) -> String {
    format!("{date}T{:02}:{:02}:00", minute / 60, minute % 60)
}
