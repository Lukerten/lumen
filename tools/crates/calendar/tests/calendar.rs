use std::path::PathBuf;

use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use calendar::{
    Date, DateRange, agenda_in_calendars, agenda_in_range, calendar_event_details,
    events_in_calendars, events_in_range, load_calendars,
};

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

    let selected = events_in_calendars(
        &root,
        &root.join("missing-settings.yaml"),
        range,
        &["nested".into()],
    )
    .unwrap();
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

struct NestedCalendars(std::path::PathBuf);

impl NestedCalendars {
    /// `parent` holds one event, its hidden child `parent/child` holds another.
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "lumen-calendar-nested-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(root.join("parent/child")).unwrap();
        write_event(
            &root.join("parent/parent.ics"),
            "parent@test",
            "Parent event",
        );
        write_event(
            &root.join("parent/child/child.ics"),
            "child@test",
            "Child event",
        );
        fs::write(
            root.join("calendar.yaml"),
            "version: 1\ncalendars:\n  parent:\n    name: Family\n  parent/child:\n    visible: false\n",
        )
        .unwrap();
        Self(root)
    }

    fn config(&self) -> std::path::PathBuf {
        self.0.join("calendar.yaml")
    }
}

impl Drop for NestedCalendars {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_event(path: &Path, uid: &str, title: &str) {
    fs::write(
        path,
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//EN\r\nBEGIN:VEVENT\r\n\
             UID:{uid}\r\nDTSTAMP:20260301T000000Z\r\nDTSTART;VALUE=DATE:20260302\r\n\
             DTEND;VALUE=DATE:20260303\r\nSUMMARY:{title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        ),
    )
    .unwrap();
}

#[test]
fn agenda_counts_nested_calendar_events_once_and_skips_hidden_children() {
    let fixture = NestedCalendars::new();
    let discovery = load_calendars(&fixture.0, &fixture.config()).unwrap();
    let visible = discovery
        .calendars
        .iter()
        .filter(|calendar| calendar.visible);

    let agenda = agenda_in_calendars(visible, date("2026-03-02")).unwrap();

    let titles = agenda.days["2026-03-02"]
        .iter()
        .map(|entry| entry.title.as_str())
        .collect::<Vec<_>>();
    assert_eq!(titles, ["Parent event"]);
}

#[test]
fn listing_uses_configured_names_and_hides_hidden_calendars_unless_requested() {
    let fixture = NestedCalendars::new();
    let range = DateRange::new(date("2026-03-02"), date("2026-03-02")).unwrap();

    let all = events_in_calendars(&fixture.0, &fixture.config(), range, &[]).unwrap();
    assert_eq!(all.events.len(), 1);
    assert_eq!(all.events[0].calendar_name, "Family");

    let hidden = events_in_calendars(
        &fixture.0,
        &fixture.config(),
        range,
        &["parent/child".into()],
    )
    .unwrap();
    assert_eq!(hidden.events.len(), 1);
    assert_eq!(hidden.events[0].occurrence.title, "Child event");

    let details =
        calendar_event_details(&fixture.0, &fixture.config(), "parent", "parent@test").unwrap();
    assert_eq!(details.details.unwrap().calendar_name, "Family");
}
