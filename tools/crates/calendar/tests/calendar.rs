use std::path::PathBuf;

use calendar::{Date, DateRange, agenda_in_range, events_in_calendars, events_in_range};

fn fixture_directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/calendars")
}

fn date(value: &str) -> Date {
    value.parse().unwrap()
}

#[test]
fn reads_calendar_events_and_builds_the_agenda() {
    let root = fixture_directory();
    let range = DateRange::new(date("2026-03-02"), date("2026-03-23")).unwrap();
    let result = events_in_range(&root, range).unwrap();

    assert_eq!(result.events.len(), 5);
    assert_eq!(result.events[0].title, "Weekly meeting");
    assert_eq!(result.events[0].local_start, "2026-03-02T09:00:00");
    assert_eq!(result.events[0].local_end, "2026-03-02T10:00:00");
    assert_eq!(
        result.events[0].recurrence_id.as_deref(),
        Some("20260302T090000")
    );
    assert_eq!(result.events[1].start, "2026-03-10");
    assert!(result.events[1].all_day);

    let selected = events_in_calendars(&root, range, &["nested".into()]).unwrap();
    assert_eq!(selected.events.len(), 5);
    assert!(
        selected
            .events
            .iter()
            .all(|event| event.calendar_id == "nested")
    );

    let agenda = agenda_in_range(&root, date("2026-03-02")).unwrap();
    assert_eq!(agenda.days["2026-03-02"][0].time, "09:00");
    assert_eq!(agenda.days["2026-03-10"][0].time, "All day");
}
