use std::path::PathBuf;

use calendar::{Date, DateRange, agenda_in_range, event_details, events_in_range};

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
    assert_eq!(result.events.len(), 4);
    assert_eq!(result.events[0].start, "2026-03-02T14:00:00Z");
    assert_eq!(result.events[1].start, "2026-03-10");
    assert_eq!(result.events[1].end, "2026-03-11");
    assert!(result.events[1].all_day);
    assert_eq!(result.events[2].start, "2026-03-16T13:00:00Z");
    assert_eq!(
        result.events[2].timezone.as_deref(),
        Some("America/New_York")
    );
    assert_eq!(result.events[3].start, "2026-03-23T13:00:00Z");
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
    assert_eq!(result.warnings.len(), 1);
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
