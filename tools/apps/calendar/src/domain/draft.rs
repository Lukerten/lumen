mod lifecycle;
mod time;
mod validation;

pub use lifecycle::{DEFAULT_DURATION_MINUTES, InitialDraft, blank_draft, event_draft};
pub use time::{EndFields, TimeEdit, TimeUpdate, span_minutes, update_time};
pub use validation::{
    DraftError, DraftField, DraftRules, check_series_calendar, end_time_not_after_start,
    stored_range, validate,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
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

#[cfg(test)]
mod tests {
    use super::time::{end_after_duration, keep_end_date};
    use super::*;
    use crate::model::{EventDetails, Occurrence};
    use calendar::RecurrenceScope;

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
        let moved_start: TimeUpdate = update_time(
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
