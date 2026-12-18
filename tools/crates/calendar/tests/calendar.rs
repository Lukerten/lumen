use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use calendar::{
    CalendarFilter, Date, DateRange, agenda_in_calendars, calendar_event_details,
    events_in_calendars, load_calendars,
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
    let calendars = load_calendars(&root, &root.join("missing-settings.yaml"))
        .unwrap()
        .calendars;
    let range = DateRange::new(date("2026-03-02"), date("2026-03-23")).unwrap();
    let result = events_in_calendars(&calendars, range, &CalendarFilter::default()).unwrap();

    assert_eq!(result.events.len(), 5);
    assert_eq!(result.events[0].occurrence.title, "Weekly meeting");
    assert_eq!(
        result.events[0].occurrence.local_start,
        "2026-03-02T09:00:00"
    );
    assert_eq!(result.events[0].occurrence.local_end, "2026-03-02T10:00:00");
    assert_eq!(
        result.events[0].occurrence.recurrence_id.as_deref(),
        Some("20260302T090000")
    );
    assert_eq!(result.events[0].occurrence.duration_label, "1 h");
    assert_eq!(result.events[1].occurrence.start, "2026-03-10");
    assert!(result.events[1].occurrence.all_day);
    assert_eq!(result.events[1].occurrence.duration_label, "All day");
    assert_eq!(result.events[0].color_slot, "base08");

    let selected = events_in_calendars(
        &calendars,
        range,
        &CalendarFilter {
            include: vec!["nested".into()],
            ..CalendarFilter::default()
        },
    )
    .unwrap();
    assert_eq!(selected.events.len(), 5);
    assert!(
        selected
            .events
            .iter()
            .all(|event| event.calendar_id == "nested")
    );

    let agenda =
        agenda_in_calendars(&calendars, date("2026-03-02"), &CalendarFilter::default()).unwrap();
    assert_eq!(agenda.days[&date("2026-03-02")][0].time, "09:00");
    assert_eq!(agenda.days[&date("2026-03-10")][0].time, "All day");
}

struct NestedCalendars(PathBuf);

impl NestedCalendars {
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
            "version: 1\ncalendars:\n  parent:\n    name: Family\n    color: base0C\n  parent/child:\n    visible: false\n",
        )
        .unwrap();
        Self(root)
    }

    fn config(&self) -> PathBuf {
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
    let calendars = load_calendars(&fixture.0, &fixture.config())
        .unwrap()
        .calendars;

    let agenda =
        agenda_in_calendars(&calendars, date("2026-03-02"), &CalendarFilter::default()).unwrap();

    let titles = agenda.days[&date("2026-03-02")]
        .iter()
        .map(|entry| entry.title.as_str())
        .collect::<Vec<_>>();
    assert_eq!(titles, ["Parent event"]);
}

#[test]
fn listing_uses_configured_names_colors_and_hides_hidden_calendars_unless_requested() {
    let fixture = NestedCalendars::new();
    let calendars = load_calendars(&fixture.0, &fixture.config())
        .unwrap()
        .calendars;
    let range = DateRange::new(date("2026-03-02"), date("2026-03-02")).unwrap();

    let visible = events_in_calendars(&calendars, range, &CalendarFilter::default()).unwrap();
    assert_eq!(visible.events.len(), 1);
    assert_eq!(visible.events[0].calendar_name, "Family");
    assert_eq!(visible.events[0].color_slot, "base0C");

    let skipped_hidden = events_in_calendars(
        &calendars,
        range,
        &CalendarFilter {
            include: vec!["parent/child".into()],
            ..CalendarFilter::default()
        },
    )
    .unwrap();
    assert!(skipped_hidden.events.is_empty());

    let included_hidden = events_in_calendars(
        &calendars,
        range,
        &CalendarFilter {
            include: vec!["parent/child".into()],
            include_hidden: true,
            ..CalendarFilter::default()
        },
    )
    .unwrap();
    assert_eq!(included_hidden.events.len(), 1);
    assert_eq!(included_hidden.events[0].occurrence.title, "Child event");
    assert_eq!(included_hidden.events[0].color_slot, "base09");

    let details = calendar_event_details(&calendars, "parent", "parent@test").unwrap();
    assert_eq!(details.details.unwrap().calendar_name, "Family");
}

#[test]
fn malformed_recurrence_override_is_reported_without_disappearing_silently() {
    let fixture = NestedCalendars::new();
    fs::write(
        fixture.0.join("parent/parent.ics"),
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:series@test\r\nDTSTAMP:20260301T000000Z\r\nDTSTART:20260302T090000Z\r\nDTEND:20260302T100000Z\r\nRRULE:FREQ=DAILY;COUNT=2\r\nSUMMARY:Series\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:series@test\r\nRECURRENCE-ID:20261399T090000Z\r\nDTSTART:20261399T090000Z\r\nSTATUS:CANCELLED\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
    )
    .unwrap();
    let calendars = load_calendars(&fixture.0, &fixture.config())
        .unwrap()
        .calendars;
    let range = DateRange::new(date("2026-03-02"), date("2026-03-02")).unwrap();

    let result = events_in_calendars(&calendars, range, &CalendarFilter::default()).unwrap();

    assert_eq!(result.events.len(), 1);
    assert!(
        result
            .warnings
            .iter()
            .any(|warning| warning.contains("invalid recurrence override"))
    );
}
