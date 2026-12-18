use jiff::civil::Date;

use crate::{
    editor_dates::{editor_range, minutes_between},
    model::{EventDetails, Occurrence},
};

use super::EventDraft;

pub const DEFAULT_DURATION_MINUTES: i32 = 60;
const DEFAULT_START_TIME: &str = "09:00";
const DEFAULT_END_TIME: &str = "10:00";

#[derive(Clone, Debug, PartialEq)]
pub struct InitialDraft {
    pub draft: EventDraft,
    pub duration_minutes: i32,
}

pub fn blank_draft(date: Date, calendar_id: &str) -> InitialDraft {
    InitialDraft {
        draft: EventDraft {
            calendar_id: calendar_id.to_owned(),
            start_date: date.to_string(),
            start_time: DEFAULT_START_TIME.into(),
            end_date: date.to_string(),
            end_time: DEFAULT_END_TIME.into(),
            ..EventDraft::default()
        },
        duration_minutes: DEFAULT_DURATION_MINUTES,
    }
}

pub fn event_draft(event: &Occurrence, details: Option<&EventDetails>) -> InitialDraft {
    let range = editor_range(event.when);
    let all_day = event.all_day();
    let time_or = |time: String, fallback: &str| {
        if all_day { fallback.to_owned() } else { time }
    };
    let draft = EventDraft {
        calendar_id: event.calendar_id.clone(),
        title: event.title.clone(),
        all_day,
        start_date: range.start_date,
        start_time: time_or(range.start_time, DEFAULT_START_TIME),
        end_date: range.end_date,
        end_time: time_or(range.end_time, DEFAULT_END_TIME),
        description: details.and_then(|details| details.description.clone()),
        location: details.and_then(|details| details.location.clone()),
    };
    let duration_minutes = timed_duration(&draft).unwrap_or(DEFAULT_DURATION_MINUTES);
    InitialDraft {
        draft,
        duration_minutes,
    }
}

fn timed_duration(draft: &EventDraft) -> Option<i32> {
    if draft.all_day {
        return None;
    }
    let minutes = minutes_between(
        &draft.start_date,
        &draft.start_time,
        &draft.end_date,
        &draft.end_time,
    );
    (minutes > 0).then_some(minutes)
}
