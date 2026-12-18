use crate::editor_dates::{
    MINUTES_PER_DAY, days_between, minutes_between, minutes_of, shift_date, time_of_minutes,
};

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

pub(super) fn end_after_duration(
    start_date: &str,
    start_time: &str,
    duration_minutes: i32,
) -> EndFields {
    let end = minutes_of(start_time) + duration_minutes;
    let days = end.div_euclid(MINUTES_PER_DAY);
    EndFields {
        date: shift_date(start_date, days),
        time: time_of_minutes(end - days * MINUTES_PER_DAY),
    }
}

pub(super) fn keep_end_date(start_date: &str, end_date: &str) -> String {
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
