use calendar::RecurrenceScope;
use jiff::civil::{Date, Time};

use crate::{
    actions::EventValues,
    editor_dates::{parse_date, parse_time},
    model::When,
    period::add_days,
};

use super::EventDraft;

#[derive(Clone, Debug, PartialEq)]
pub struct DraftRules {
    pub requires_title: bool,
    pub series_calendar: Option<String>,
    pub scope: Option<RecurrenceScope>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DraftError {
    MissingTitle,
    MissingCalendar,
    InvalidStartDate,
    MissingTimes,
    EndTimeNotAfterStart,
    InvalidEndDate,
    EndDateBeforeStart,
    PartialSeriesCalendarChange,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DraftField {
    Title,
    Calendar,
    StartDate,
    StartTime,
    EndTime,
    EndDate,
    Scope,
}

impl DraftError {
    pub fn field(self, draft: &EventDraft) -> DraftField {
        match self {
            Self::MissingTitle => DraftField::Title,
            Self::MissingCalendar => DraftField::Calendar,
            Self::InvalidStartDate => DraftField::StartDate,
            Self::MissingTimes if parse_time(&draft.start_time).is_none() => DraftField::StartTime,
            Self::MissingTimes | Self::EndTimeNotAfterStart => DraftField::EndTime,
            Self::InvalidEndDate | Self::EndDateBeforeStart => DraftField::EndDate,
            Self::PartialSeriesCalendarChange => DraftField::Scope,
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::MissingTitle => "Add a title",
            Self::MissingCalendar => "Choose a calendar",
            Self::InvalidStartDate => "Enter a valid date, for example 12.02.2026",
            Self::MissingTimes => "Enter start and end times, for example 09:30",
            Self::EndTimeNotAfterStart => "The end time must be after the start time",
            Self::InvalidEndDate => "Enter a valid end date",
            Self::EndDateBeforeStart => "The end date is before the start date",
            Self::PartialSeriesCalendarChange => {
                "A recurring series changes calendars only as a whole — set Applies to: All events"
            }
        }
    }
}

pub fn validate(draft: &EventDraft, rules: &DraftRules) -> Result<EventValues, DraftError> {
    let title = draft.title.trim();
    if rules.requires_title && title.is_empty() {
        return Err(DraftError::MissingTitle);
    }
    if draft.calendar_id.is_empty() {
        return Err(DraftError::MissingCalendar);
    }
    let start_date = parse_date(&draft.start_date).ok_or(DraftError::InvalidStartDate)?;
    let (start, end) = if draft.all_day {
        all_day_range(draft, start_date)?
    } else {
        timed_range(draft, start_date)?
    };
    check_series_calendar(
        rules.series_calendar.as_deref(),
        &draft.calendar_id,
        rules.scope,
    )?;
    Ok(EventValues {
        calendar_id: draft.calendar_id.clone(),
        title: title.to_owned(),
        start,
        end,
        all_day: draft.all_day,
        description: draft.description.clone(),
        location: draft.location.clone(),
    })
}

fn timed_range(draft: &EventDraft, start_date: Date) -> Result<(String, String), DraftError> {
    let (Some(start_time), Some(end_time)) =
        (parse_time(&draft.start_time), parse_time(&draft.end_time))
    else {
        return Err(DraftError::MissingTimes);
    };
    let end_date = parse_date(&draft.end_date).ok_or(DraftError::InvalidEndDate)?;
    if end_date < start_date {
        return Err(DraftError::EndDateBeforeStart);
    }
    if ends_before_it_starts(start_date, end_date, start_time, end_time) {
        return Err(DraftError::EndTimeNotAfterStart);
    }
    let moment = |date: Date, time: jiff::civil::Time| date.to_datetime(time).to_string();
    Ok((moment(start_date, start_time), moment(end_date, end_time)))
}

pub fn end_time_not_after_start(draft: &EventDraft) -> bool {
    if draft.all_day {
        return false;
    }
    match (
        parse_date(&draft.start_date),
        parse_date(&draft.end_date),
        parse_time(&draft.start_time),
        parse_time(&draft.end_time),
    ) {
        (Some(start_date), Some(end_date), Some(start_time), Some(end_time)) => {
            ends_before_it_starts(start_date, end_date, start_time, end_time)
        }
        _ => false,
    }
}

fn ends_before_it_starts(
    start_date: Date,
    end_date: Date,
    start_time: Time,
    end_time: Time,
) -> bool {
    end_date == start_date && end_time <= start_time
}

fn all_day_range(draft: &EventDraft, start_date: Date) -> Result<(String, String), DraftError> {
    let last_day = if draft.end_date.is_empty() {
        start_date
    } else {
        parse_date(&draft.end_date).ok_or(DraftError::InvalidEndDate)?
    };
    stored_all_day(start_date, last_day)
}

fn stored_all_day(first: Date, last: Date) -> Result<(String, String), DraftError> {
    if last < first {
        return Err(DraftError::EndDateBeforeStart);
    }
    let exclusive_end = add_days(last, 1).ok_or(DraftError::InvalidEndDate)?;
    Ok((first.to_string(), exclusive_end.to_string()))
}

pub fn stored_range(when: When) -> Result<(String, String), DraftError> {
    match when {
        When::AllDay { first, last } => stored_all_day(first, last),
        When::Timed { start, end } => Ok((start.to_string(), end.to_string())),
    }
}

pub fn check_series_calendar(
    series_calendar: Option<&str>,
    target_calendar_id: &str,
    scope: Option<RecurrenceScope>,
) -> Result<(), DraftError> {
    let Some(series_calendar) = series_calendar else {
        return Ok(());
    };
    if series_calendar != target_calendar_id && scope != Some(RecurrenceScope::All) {
        return Err(DraftError::PartialSeriesCalendarChange);
    }
    Ok(())
}
