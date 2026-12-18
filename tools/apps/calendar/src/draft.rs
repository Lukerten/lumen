use calendar::RecurrenceScope;
use jiff::civil::{Date, Time};

use crate::{
    actions::EventValues,
    editor_dates::{
        MINUTES_PER_DAY, days_between, editor_range, minutes_between, minutes_of, parse_date,
        parse_time, shift_date, time_of_minutes,
    },
    model::{EventDetails, Occurrence, When},
    period::add_days,
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EventDraft {
    pub calendar_id: String,
    pub title: String,
    pub all_day: bool,
    pub start_date: String,
    pub start_time: String,
    pub end_date: String,
    pub end_time: String,
    pub description: Option<String>,
    pub location: Option<String>,
}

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

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EndFields {
    pub date: String,
    pub time: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimeEdit {
    StartDate,
    StartTime,
    EndDate,
    EndTime,
    AllDay,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TimeUpdate {
    pub end: EndFields,
    pub duration_minutes: i32,
}

pub fn span_minutes(start_date: &str, start_time: &str, end_date: &str, end_time: &str) -> i32 {
    if [start_date, start_time, end_date, end_time]
        .iter()
        .any(|field| field.is_empty())
    {
        return 0;
    }
    minutes_between(start_date, start_time, end_date, end_time)
}

fn end_after_duration(start_date: &str, start_time: &str, duration_minutes: i32) -> EndFields {
    let end = minutes_of(start_time) + duration_minutes;
    let days = end.div_euclid(MINUTES_PER_DAY);
    EndFields {
        date: shift_date(start_date, days),
        time: time_of_minutes(end - days * MINUTES_PER_DAY),
    }
}

fn keep_end_date(start_date: &str, end_date: &str) -> String {
    if end_date.is_empty() || days_between(start_date, end_date) < 0 {
        start_date.to_owned()
    } else {
        end_date.to_owned()
    }
}

pub fn update_time(
    all_day: bool,
    start_date: &str,
    start_time: &str,
    end_date: &str,
    end_time: &str,
    duration_minutes: i32,
    edit: TimeEdit,
) -> TimeUpdate {
    let mut end = EndFields {
        date: end_date.to_owned(),
        time: end_time.to_owned(),
    };
    let mut duration_minutes = duration_minutes;
    match edit {
        TimeEdit::StartDate | TimeEdit::StartTime if start_date.is_empty() => {}
        TimeEdit::StartDate | TimeEdit::StartTime
            if !start_date.is_empty() && !all_day && !start_time.is_empty() =>
        {
            end = end_after_duration(start_date, start_time, duration_minutes);
        }
        TimeEdit::StartDate | TimeEdit::StartTime | TimeEdit::AllDay => {
            end.date = keep_end_date(start_date, end_date);
        }
        TimeEdit::EndDate | TimeEdit::EndTime => {
            let span = span_minutes(start_date, start_time, end_date, end_time);
            if span > 0 {
                duration_minutes = span;
            }
        }
    }
    TimeUpdate {
        end,
        duration_minutes,
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> DraftRules {
        DraftRules {
            requires_title: true,
            series_calendar: None,
            scope: None,
        }
    }

    fn timed() -> EventDraft {
        EventDraft {
            calendar_id: "work".into(),
            title: "  Standup ".into(),
            start_date: "2026-12-17".into(),
            start_time: "09:00".into(),
            end_date: "2026-12-17".into(),
            end_time: "09:15".into(),
            ..EventDraft::default()
        }
    }

    fn error(draft: EventDraft) -> Option<DraftError> {
        validate(&draft, &rules()).err()
    }

    #[test]
    fn timed_draft_builds_trimmed_values() {
        let values = validate(&timed(), &rules()).expect("valid");
        assert_eq!(values.title, "Standup");
        assert_eq!(
            (values.start.as_str(), values.end.as_str()),
            ("2026-12-17T09:00:00", "2026-12-17T09:15:00")
        );
    }

    #[test]
    fn all_day_end_becomes_exclusive() {
        let draft = EventDraft {
            all_day: true,
            end_date: "2026-12-18".into(),
            ..timed()
        };
        let values = validate(&draft, &rules()).expect("valid");
        assert_eq!(
            (values.start.as_str(), values.end.as_str()),
            ("2026-12-17", "2026-12-19")
        );
        let single = EventDraft {
            all_day: true,
            end_date: String::new(),
            ..timed()
        };
        assert_eq!(
            validate(&single, &rules()).expect("valid").end,
            "2026-12-18"
        );
    }

    #[test]
    fn reports_problems_in_editor_order() {
        let untitled = EventDraft {
            title: "   ".into(),
            calendar_id: String::new(),
            ..timed()
        };
        assert_eq!(error(untitled), Some(DraftError::MissingTitle));
        assert_eq!(
            error(EventDraft {
                calendar_id: String::new(),
                ..timed()
            }),
            Some(DraftError::MissingCalendar)
        );
        let no_date = EventDraft {
            start_date: String::new(),
            start_time: String::new(),
            ..timed()
        };
        assert_eq!(error(no_date), Some(DraftError::InvalidStartDate));
        assert_eq!(
            error(EventDraft {
                end_time: String::new(),
                ..timed()
            }),
            Some(DraftError::MissingTimes)
        );
        assert_eq!(
            error(EventDraft {
                end_time: "08:00".into(),
                ..timed()
            }),
            Some(DraftError::EndTimeNotAfterStart)
        );
    }

    #[test]
    fn checks_the_end_date_of_timed_events() {
        assert_eq!(
            error(EventDraft {
                end_date: String::new(),
                ..timed()
            }),
            Some(DraftError::InvalidEndDate)
        );
        let before = EventDraft {
            end_date: "2026-12-16".into(),
            end_time: "23:00".into(),
            ..timed()
        };
        assert_eq!(error(before), Some(DraftError::EndDateBeforeStart));
        let overnight = EventDraft {
            end_date: "2026-12-18".into(),
            end_time: "01:00".into(),
            ..timed()
        };
        assert_eq!(
            validate(&overnight, &rules()).expect("valid").end,
            "2026-12-18T01:00:00"
        );
    }

    #[test]
    fn all_day_end_before_start_is_rejected() {
        let draft = EventDraft {
            all_day: true,
            end_date: "2026-12-16".into(),
            ..timed()
        };
        assert_eq!(error(draft), Some(DraftError::EndDateBeforeStart));
    }

    #[test]
    fn invalid_nonempty_all_day_end_is_rejected() {
        let draft = EventDraft {
            all_day: true,
            end_date: "not-a-date".into(),
            ..timed()
        };
        assert_eq!(error(draft), Some(DraftError::InvalidEndDate));
    }

    #[test]
    fn moving_does_not_need_a_title() {
        let rules = DraftRules {
            requires_title: false,
            ..rules()
        };
        assert!(
            validate(
                &EventDraft {
                    title: String::new(),
                    ..timed()
                },
                &rules
            )
            .is_ok()
        );
    }

    #[test]
    fn series_change_calendars_only_as_a_whole() {
        let draft = EventDraft {
            calendar_id: "home".into(),
            ..timed()
        };
        let partial = DraftRules {
            series_calendar: Some("work".into()),
            scope: Some(RecurrenceScope::Instance),
            ..rules()
        };
        assert_eq!(
            validate(&draft, &partial).err(),
            Some(DraftError::PartialSeriesCalendarChange)
        );
        let whole = DraftRules {
            scope: Some(RecurrenceScope::All),
            ..partial
        };
        assert!(validate(&draft, &whole).is_ok());
    }

    #[test]
    fn every_error_has_its_editor_wording() {
        let messages: Vec<_> = [
            DraftError::MissingTitle,
            DraftError::MissingCalendar,
            DraftError::InvalidStartDate,
            DraftError::MissingTimes,
            DraftError::EndTimeNotAfterStart,
            DraftError::InvalidEndDate,
            DraftError::EndDateBeforeStart,
            DraftError::PartialSeriesCalendarChange,
        ]
        .map(DraftError::message)
        .into();
        assert_eq!(
            messages,
            [
                "Add a title",
                "Choose a calendar",
                "Enter a valid date, for example 12.02.2026",
                "Enter start and end times, for example 09:30",
                "The end time must be after the start time",
                "Enter a valid end date",
                "The end date is before the start date",
                "A recurring series changes calendars only as a whole — set Applies to: All events",
            ]
        );
    }

    #[test]
    fn date_and_time_problems_come_before_the_series_rule() {
        let draft = EventDraft {
            calendar_id: "home".into(),
            end_time: "08:00".into(),
            ..timed()
        };
        let partial = DraftRules {
            series_calendar: Some("work".into()),
            scope: Some(RecurrenceScope::Instance),
            ..rules()
        };
        assert_eq!(
            validate(&draft, &partial).err(),
            Some(DraftError::EndTimeNotAfterStart)
        );
    }

    fn occurrence(all_day: bool, start: &str, end: &str) -> Occurrence {
        Occurrence {
            calendar_id: "work".into(),
            calendar_name: "Work".into(),
            uid: "id".into(),
            title: "Trip".into(),
            recurring: false,
            recurrence_id: None,
            when: crate::disk::parse_when(all_day, start, end).expect("valid test occurrence"),
        }
    }

    #[test]
    fn blank_drafts_start_at_nine_for_an_hour() {
        let initial = blank_draft(jiff::civil::date(2026, 12, 17), "work");
        let expected = EventDraft {
            title: String::new(),
            end_time: "10:00".into(),
            ..timed()
        };
        assert_eq!(initial.draft, expected);
        assert_eq!(initial.duration_minutes, DEFAULT_DURATION_MINUTES);
    }

    #[test]
    fn all_day_events_open_with_an_inclusive_end_and_default_times() {
        let initial = event_draft(&occurrence(true, "2026-12-17", "2026-12-19"), None);
        let draft = &initial.draft;
        assert!(draft.all_day);
        assert_eq!(
            (draft.start_date.as_str(), draft.end_date.as_str()),
            ("2026-12-17", "2026-12-18")
        );
        assert_eq!(
            (draft.start_time.as_str(), draft.end_time.as_str()),
            ("09:00", "10:00")
        );
        assert_eq!(initial.duration_minutes, DEFAULT_DURATION_MINUTES);
    }

    #[test]
    fn multi_day_events_keep_their_duration_across_midnight() {
        let event = occurrence(false, "2026-12-17T22:00:00", "2026-12-18T01:30:00");
        let details = EventDetails {
            location: Some("Hall".into()),
            ..EventDetails::default()
        };
        let initial = event_draft(&event, Some(&details));
        assert_eq!(
            (
                initial.draft.end_date.as_str(),
                initial.draft.end_time.as_str()
            ),
            ("2026-12-18", "01:30")
        );
        assert_eq!(initial.draft.location.as_deref(), Some("Hall"));
        assert_eq!(initial.duration_minutes, 210);
    }

    #[test]
    fn errors_point_at_the_field_to_fix() {
        let no_start = EventDraft {
            start_time: String::new(),
            ..timed()
        };
        assert_eq!(
            DraftError::MissingTimes.field(&no_start),
            DraftField::StartTime
        );
        assert_eq!(
            DraftError::MissingTimes.field(&timed()),
            DraftField::EndTime
        );
        assert_eq!(DraftError::MissingTitle.field(&timed()), DraftField::Title);
        assert_eq!(
            DraftError::PartialSeriesCalendarChange.field(&timed()),
            DraftField::Scope
        );
    }

    #[test]
    fn end_time_is_flagged_only_on_the_start_day() {
        assert!(end_time_not_after_start(&EventDraft {
            end_time: "09:00".into(),
            ..timed()
        }));
        assert!(!end_time_not_after_start(&timed()));
        let overnight = EventDraft {
            end_date: "2026-12-18".into(),
            end_time: "08:00".into(),
            ..timed()
        };
        assert!(!end_time_not_after_start(&overnight));
        let all_day = EventDraft {
            all_day: true,
            end_time: "08:00".into(),
            ..timed()
        };
        assert!(!end_time_not_after_start(&all_day));
    }

    #[test]
    fn end_follows_the_start_by_the_kept_duration() {
        assert_eq!(
            end_after_duration("2026-12-17", "09:00", 90),
            EndFields {
                date: "2026-12-17".into(),
                time: "10:30".into(),
            }
        );
        assert_eq!(
            end_after_duration("2026-12-17", "23:30", 90),
            EndFields {
                date: "2026-12-18".into(),
                time: "01:00".into(),
            }
        );
        assert_eq!(end_after_duration("garbage", "09:00", 60).date, "");
    }

    #[test]
    fn span_is_zero_while_any_field_is_blank() {
        assert_eq!(
            span_minutes("2026-12-17", "22:00", "2026-12-18", "01:30"),
            210
        );
        assert_eq!(span_minutes("2026-12-17", "22:00", "", "01:30"), 0);
    }

    #[test]
    fn end_date_moves_onto_the_start_day_only_when_blank_or_earlier() {
        assert_eq!(keep_end_date("2026-12-17", ""), "2026-12-17");
        assert_eq!(keep_end_date("2026-12-17", "2026-12-15"), "2026-12-17");
        assert_eq!(keep_end_date("2026-12-17", "2026-12-20"), "2026-12-20");
    }

    #[test]
    fn time_edits_apply_domain_rules_and_keep_duration_in_rust() {
        let moved_start = update_time(
            false,
            "2026-12-17",
            "23:30",
            "2026-12-17",
            "10:00",
            90,
            TimeEdit::StartTime,
        );
        assert_eq!(moved_start.end.date, "2026-12-18");
        assert_eq!(moved_start.end.time, "01:00");
        assert_eq!(moved_start.duration_minutes, 90);

        let changed_end = update_time(
            false,
            "2026-12-17",
            "22:00",
            "2026-12-18",
            "01:30",
            60,
            TimeEdit::EndTime,
        );
        assert_eq!(changed_end.duration_minutes, 210);

        let all_day = update_time(
            true,
            "2026-12-17",
            "09:00",
            "2026-12-15",
            "10:00",
            60,
            TimeEdit::AllDay,
        );
        assert_eq!(all_day.end.date, "2026-12-17");
    }
}
