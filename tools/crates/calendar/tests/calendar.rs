use std::path::PathBuf;

use calendar::{
    Date, DateRange, agenda_in_range, calendar_event_details, discover_calendars, event_details,
    events_in_calendars, events_in_range,
};

fn fixture_directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/calendars")
}

fn date(value: &str) -> Date {
    value.parse().unwrap()
}

#[test]
fn scans_recursively_and_expands_calendar_semantics() {
    let range = DateRange::new(date("2026-03-02"), date("2026-03-23")).unwrap();
    let result = events_in_range(&fixture_directory(), range).unwrap();

    assert_eq!(result.warnings.len(), 1);
    assert_eq!(result.events.len(), 5);
    assert_eq!(result.events[0].start, "2026-03-02T14:00:00Z");
    assert_eq!(result.events[1].start, "2026-03-10");
    assert_eq!(result.events[1].end, "2026-03-11");
    assert!(result.events[1].all_day);
    assert_eq!(result.events[2].start, "2026-03-15T03:30:00Z");
    assert_eq!(result.events[3].start, "2026-03-16T13:00:00Z");
    assert_eq!(
        result.events[3].timezone.as_deref(),
        Some("America/New_York")
    );
    assert_eq!(result.events[4].start, "2026-03-23T13:00:00Z");
    assert_eq!(result.events[0].title, "Weekly meeting");
}

#[test]
fn date_range_includes_both_endpoints() {
    let range = DateRange::new(date("2026-03-16"), date("2026-03-16")).unwrap();
    let result = events_in_range(&fixture_directory(), range).unwrap();

    assert_eq!(result.events.len(), 1);
    assert_eq!(result.events[0].start, "2026-03-16T13:00:00Z");
}

#[test]
fn rejects_invalid_dates_and_reversed_ranges() {
    assert!("2026-02-29".parse::<Date>().is_err());
    assert!(DateRange::new(date("2026-03-17"), date("2026-03-16")).is_err());
}

#[test]
fn agenda_groups_entries_by_local_calendar_date() {
    let result = agenda_in_range(&fixture_directory(), date("2026-03-02")).unwrap();

    assert_eq!(result.days["2026-03-02"][0].time, "09:00");
    assert_eq!(result.days["2026-03-10"][0].time, "All day");
    assert_eq!(result.days["2026-03-16"][0].title, "Weekly meeting");
    assert_eq!(result.days["2026-03-14"][0].time, "23:30");
    assert_eq!(result.warnings.len(), 1);
}

#[test]
fn local_date_range_includes_late_events_on_its_last_day() {
    let range = DateRange::new(date("2026-03-14"), date("2026-03-14")).unwrap();
    let result = events_in_range(&fixture_directory(), range).unwrap();

    assert_eq!(result.events.len(), 1);
    assert_eq!(result.events[0].start, "2026-03-15T03:30:00Z");

    let agenda = agenda_in_range(&fixture_directory(), date("2026-02-01")).unwrap();
    assert_eq!(agenda.days["2026-03-14"][0].time, "23:30");
}

#[test]
fn local_date_range_includes_early_events_on_its_first_day() {
    let directory =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/positive-offset");
    let range = DateRange::new(date("2026-03-14"), date("2026-03-14")).unwrap();
    let result = events_in_range(&directory, range).unwrap();

    assert_eq!(result.events.len(), 1);
    assert_eq!(result.events[0].start, "2026-03-13T10:30:00Z");

    let agenda = agenda_in_range(&directory, date("2026-03-14")).unwrap();
    assert_eq!(agenda.days["2026-03-14"][0].time, "00:30");
}

#[test]
fn agenda_includes_continuing_events_that_started_before_the_window() {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let result = agenda_in_range(&directory, date("2026-03-02")).unwrap();

    assert_eq!(result.days["2026-03-02"][0].time, "Continues");
    assert_eq!(result.days["2026-03-03"][0].time, "Continues");
}

#[test]
fn details_lookup_returns_master_metadata_by_uid() {
    let result = event_details(&fixture_directory(), "weekly@example.test").unwrap();
    let details = result.details.unwrap();

    assert_eq!(details.title.as_deref(), Some("Weekly meeting"));
    assert_eq!(details.uid, "weekly@example.test");
    assert_eq!(result.warnings.len(), 1);
}

#[test]
fn moved_recurrence_exception_uses_its_effective_local_start_in_agenda() {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/moved");
    let range = DateRange::new(date("2026-03-10"), date("2026-03-15")).unwrap();
    let query = events_in_range(&directory, range).unwrap();

    assert!(
        query
            .events
            .iter()
            .any(|event| event.start == "2026-03-14T19:00:00Z")
    );

    let agenda = agenda_in_range(&directory, date("2026-03-10")).unwrap();
    assert!(!agenda.days.contains_key("2026-03-11"));
    assert_eq!(agenda.days["2026-03-14"][0].time, "15:00");
}

#[test]
fn calendar_aware_queries_include_identity_and_filter_by_calendar_id() {
    let range = DateRange::new(date("2026-03-16"), date("2026-03-16")).unwrap();
    let result = events_in_calendars(&fixture_directory(), range, &["nested".into()]).unwrap();
    let event = result
        .events
        .iter()
        .find(|event| event.occurrence.uid == "weekly@example.test")
        .unwrap();

    assert_eq!(event.calendar_id, "nested");
    assert_eq!(event.calendar_name, "nested");
    assert_eq!(event.occurrence.start, "2026-03-16T13:00:00Z");

    let result =
        calendar_event_details(&fixture_directory(), "nested", "weekly@example.test").unwrap();
    let details = result.details.unwrap();

    assert_eq!(details.calendar_id, "nested");
    assert_eq!(details.calendar_name, "nested");
    assert_eq!(details.details.uid, "weekly@example.test");
}

#[test]
fn calendar_filter_rejects_unknown_ids() {
    let range = DateRange::new(date("2026-03-16"), date("2026-03-16")).unwrap();
    let error = events_in_calendars(&fixture_directory(), range, &["missing".into()]).unwrap_err();

    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn discovery_uses_displayname_or_folder_name_for_calendar_labels() {
    let fallback = discover_calendars(&fixture_directory()).unwrap();
    assert_eq!(fallback.calendars.len(), 1);
    assert_eq!(fallback.calendars[0].id, "nested");
    assert_eq!(fallback.calendars[0].display_name, "nested");

    let named_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/discovery");
    let named = discover_calendars(&named_root).unwrap();

    assert_eq!(named.calendars.len(), 1);
    assert_eq!(named.calendars[0].id, "provider/shared");
    assert_eq!(named.calendars[0].display_name, "Shared Calendar");
}
