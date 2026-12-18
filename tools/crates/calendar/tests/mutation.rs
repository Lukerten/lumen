use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use calendar::{
    CalendarError, EventDraft, EventPatch, RecurrenceScope, add_event, edit_event, move_event,
};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "lumen-calendar-mutation-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(root.join("work")).unwrap();
        Self(root)
    }

    fn root(&self) -> &Path {
        &self.0
    }

    fn calendar_file(&self) -> PathBuf {
        self.0.join("work/events.ics")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn draft(uid: &str) -> EventDraft {
    EventDraft {
        uid: uid.into(),
        summary: "Review".into(),
        start: "2026-03-10".into(),
        end: "2026-03-11".into(),
        all_day: true,
        description: Some("With notes".into()),
        location: Some("Room A".into()),
        recurrence: None,
        reminders: None,
        no_reminder: false,
    }
}

#[test]
fn event_creation_and_rescheduling_support_all_day_and_timed_events() {
    let fixture = Fixture::new();
    add_event(fixture.root(), "work", &draft("move@example.test")).unwrap();

    move_event(
        fixture.root(),
        "work",
        None,
        "move@example.test",
        None,
        None,
        "2026-03-20",
        None,
    )
    .unwrap();
    let all_day = fs::read_to_string(fixture.calendar_file()).unwrap();
    assert!(all_day.contains("DTSTART;VALUE=DATE:20260320"));
    assert!(all_day.contains("DTEND;VALUE=DATE:20260321"));

    move_event(
        fixture.root(),
        "work",
        None,
        "move@example.test",
        None,
        None,
        "2026-03-20T09:00",
        Some("2026-03-20T10:00"),
    )
    .unwrap();
    let timed = fs::read_to_string(fixture.calendar_file()).unwrap();
    assert!(timed.contains("BEGIN:VTIMEZONE"));
    assert!(timed.contains("DTSTART;TZID="));

    move_event(
        fixture.root(),
        "work",
        None,
        "move@example.test",
        None,
        None,
        "2026-03-22",
        Some("2026-03-24"),
    )
    .unwrap();
    let converted = fs::read_to_string(fixture.calendar_file()).unwrap();
    assert!(converted.contains("DTSTART;VALUE=DATE:20260322"));
    assert!(converted.contains("DTEND;VALUE=DATE:20260324"));
}

#[test]
fn text_edits_preserve_unrecognized_properties_and_alarms() {
    let fixture = Fixture::new();
    fs::write(
        fixture.calendar_file(),
        concat!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//Calendar//EN\r\n",
            "BEGIN:VEVENT\r\nUID:preserve@example.test\r\n",
            "DTSTAMP:20260301T000000Z\r\nDTSTART;VALUE=DATE:20260310\r\n",
            "DTEND;VALUE=DATE:20260311\r\nSUMMARY:Before\r\nX-CUSTOM:retain-me\r\n",
            "BEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:Alert\r\nTRIGGER:-PT5M\r\nEND:VALARM\r\n",
            "END:VEVENT\r\nEND:VCALENDAR\r\n"
        ),
    )
    .unwrap();

    edit_event(
        fixture.root(),
        "work",
        "preserve@example.test",
        None,
        None,
        &EventPatch {
            summary: Some("After".into()),
            ..EventPatch::default()
        },
    )
    .unwrap();
    let contents = fs::read_to_string(fixture.calendar_file()).unwrap();

    assert!(contents.contains("SUMMARY:After"));
    assert!(contents.contains("X-CUSTOM:retain-me"));
    assert!(contents.contains("BEGIN:VALARM"));
}

#[test]
fn recurring_edits_require_a_scope_and_apply_upcoming_changes() {
    let fixture = Fixture::new();
    fs::write(
        fixture.calendar_file(),
        concat!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//Calendar//EN\r\n",
            "BEGIN:VEVENT\r\nUID:series@example.test\r\nDTSTAMP:20260301T000000Z\r\n",
            "DTSTART;VALUE=DATE:20260301\r\nDTEND;VALUE=DATE:20260302\r\n",
            "RRULE:FREQ=DAILY;COUNT=5\r\nSUMMARY:Original\r\nEND:VEVENT\r\n",
            "END:VCALENDAR\r\n"
        ),
    )
    .unwrap();

    let patch = EventPatch {
        summary: Some("Changed".into()),
        ..EventPatch::default()
    };
    let missing_scope = edit_event(
        fixture.root(),
        "work",
        "series@example.test",
        None,
        None,
        &patch,
    )
    .unwrap_err();
    assert!(matches!(missing_scope, CalendarError::ScopeRequired));
    let conflicting_scope = edit_event(
        fixture.root(),
        "work",
        "series@example.test",
        Some("20260303"),
        Some(RecurrenceScope::All),
        &patch,
    )
    .unwrap_err();
    assert!(matches!(
        conflicting_scope,
        CalendarError::UnexpectedRecurrenceId
    ));

    edit_event(
        fixture.root(),
        "work",
        "series@example.test",
        Some("20260303"),
        Some(RecurrenceScope::Upcoming),
        &patch,
    )
    .unwrap();
    let contents = fs::read_to_string(fixture.calendar_file()).unwrap();

    assert!(contents.contains("RECURRENCE-ID;VALUE=DATE;RANGE=THISANDFUTURE:20260303"));
    assert!(contents.contains("DTEND;VALUE=DATE:20260304"));
    assert!(contents.contains("SUMMARY:Changed"));
}

#[test]
fn editing_an_all_day_event_to_timed_adds_the_matching_timezone() {
    let fixture = Fixture::new();
    add_event(fixture.root(), "work", &draft("edit-timed@example.test")).unwrap();

    edit_event(
        fixture.root(),
        "work",
        "edit-timed@example.test",
        None,
        None,
        &EventPatch {
            summary: Some("Timed review".into()),
            start: Some("2026-03-20T09:00".into()),
            end: Some("2026-03-20T10:00".into()),
            ..EventPatch::default()
        },
    )
    .unwrap();
    let contents = fs::read_to_string(fixture.calendar_file()).unwrap();

    let timezone_id = contents
        .lines()
        .find_map(|line| line.strip_prefix("DTSTART;TZID="))
        .and_then(|rest| rest.split(':').next())
        .expect("edited event should start in a named timezone");
    assert!(contents.contains("BEGIN:VTIMEZONE"));
    assert!(contents.contains(&format!("TZID:{timezone_id}")));
    assert!(contents.contains("SUMMARY:Timed review"));
}

#[test]
fn edits_producing_invalid_icalendar_are_rejected_without_saving() {
    let fixture = Fixture::new();
    let original = concat!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//Calendar//EN\r\n",
        "BEGIN:VEVENT\r\nUID:until@example.test\r\nDTSTAMP:20260301T000000Z\r\n",
        "DTSTART;VALUE=DATE:20260310\r\nDTEND;VALUE=DATE:20260311\r\n",
        "RRULE:FREQ=DAILY;UNTIL=20260315\r\nSUMMARY:Before\r\n",
        "END:VEVENT\r\nEND:VCALENDAR\r\n"
    );
    fs::write(fixture.calendar_file(), original).unwrap();

    let error = edit_event(
        fixture.root(),
        "work",
        "until@example.test",
        None,
        Some(RecurrenceScope::All),
        &EventPatch {
            start: Some("2026-03-20T09:00".into()),
            end: Some("2026-03-20T10:00".into()),
            ..EventPatch::default()
        },
    )
    .unwrap_err();

    assert!(
        matches!(error, CalendarError::Invalid(message) if message.contains("not valid iCalendar"))
    );
    assert_eq!(
        fs::read_to_string(fixture.calendar_file()).unwrap(),
        original
    );
}
