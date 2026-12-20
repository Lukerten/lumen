use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use calendar::{
    CalendarError, EventDraft, EventPatch, RecurrenceScope, add_event, delete_event, edit_event,
    move_event,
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

#[test]
fn moving_with_edits_commits_the_patch_in_the_destination_calendar() {
    let fixture = Fixture::new();
    fs::create_dir_all(fixture.0.join("home")).unwrap();
    add_event(fixture.root(), "work", &draft("move-edit@example.test")).unwrap();
    let patch = EventPatch {
        start: Some("2026-03-20".into()),
        end: Some("2026-03-22".into()),
        summary: Some("Moved review".into()),
        description: Some(Some("Updated notes".into())),
        ..EventPatch::default()
    };

    move_event(
        fixture.root(),
        "work",
        Some("home"),
        "move-edit@example.test",
        None,
        None,
        &patch,
    )
    .unwrap();

    assert!(!fixture.calendar_file().exists());
    let destination = fs::read_to_string(fixture.0.join("home/events.ics")).unwrap();
    assert!(destination.contains("SUMMARY:Moved review"));
    assert!(destination.contains("DESCRIPTION:Updated notes"));
    assert!(destination.contains("DTSTART;VALUE=DATE:20260320"));
    assert!(destination.contains("DTEND;VALUE=DATE:20260322"));
}

#[test]
fn move_keeps_timezone_definitions_in_its_dedicated_resource() {
    let fixture = Fixture::new();
    let destination = fixture.0.join("home");
    fs::create_dir_all(&destination).unwrap();
    let source_bytes = concat!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//Calendar//EN\r\n",
        "BEGIN:VTIMEZONE\r\nTZID:Test/Zone\r\nBEGIN:STANDARD\r\n",
        "DTSTART:19700101T000000\r\nTZOFFSETFROM:+0000\r\nTZOFFSETTO:+0000\r\n",
        "END:STANDARD\r\nEND:VTIMEZONE\r\n",
        "BEGIN:VEVENT\r\nUID:timezone-move@example.test\r\nDTSTAMP:20260301T000000Z\r\n",
        "DTSTART;TZID=Test/Zone:20260310T090000\r\nDTEND;TZID=Test/Zone:20260310T100000\r\n",
        "SUMMARY:Source event\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    );
    let destination_bytes = concat!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//Calendar//EN\r\n",
        "BEGIN:VTIMEZONE\r\nTZID:Test/Zone\r\nBEGIN:STANDARD\r\n",
        "DTSTART:19700101T000000\r\nTZOFFSETFROM:+0000\r\nTZOFFSETTO:+0100\r\n",
        "END:STANDARD\r\nEND:VTIMEZONE\r\nEND:VCALENDAR\r\n"
    );
    let source_path = fixture.calendar_file();
    let destination_path = destination.join("events.ics");
    fs::write(&source_path, source_bytes).unwrap();
    fs::write(&destination_path, destination_bytes).unwrap();

    let moved = move_event(
        fixture.root(),
        "work",
        Some("home"),
        "timezone-move@example.test",
        None,
        None,
        &EventPatch {
            summary: Some("Must not be written".into()),
            ..EventPatch::default()
        },
    )
    .unwrap();
    assert!(!source_path.exists());
    assert_eq!(
        fs::read(destination_path).unwrap(),
        destination_bytes.as_bytes()
    );
    let moved_text = fs::read_to_string(moved.path).unwrap();
    assert!(moved_text.contains("TZID:Test/Zone"));
    assert!(moved_text.contains("SUMMARY:Must not be written"));
}

#[test]
fn moving_into_a_uid_collision_preserves_both_events() {
    let fixture = Fixture::new();
    let destination = fixture.0.join("home");
    fs::create_dir_all(&destination).unwrap();
    add_event(fixture.root(), "work", &draft("collision@example.test")).unwrap();
    let destination_path = destination.join("events.ics");
    fs::write(
        &destination_path,
        concat!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//Calendar//EN\r\n",
            "BEGIN:VEVENT\r\nUID:collision@example.test\r\nDTSTAMP:20260301T000000Z\r\n",
            "DTSTART;VALUE=DATE:20260310\r\nDTEND;VALUE=DATE:20260311\r\n",
            "SUMMARY:Destination event\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        ),
    )
    .unwrap();

    let moved = move_event(
        fixture.root(),
        "work",
        Some("home"),
        "collision@example.test",
        None,
        None,
        &EventPatch {
            summary: Some("Moved event".into()),
            ..EventPatch::default()
        },
    )
    .unwrap();

    assert_ne!(moved.uid, "collision@example.test");
    assert!(!fixture.calendar_file().exists());
    let destination = fs::read_to_string(destination_path).unwrap();
    let moved_resource = fs::read_to_string(moved.path).unwrap();
    assert!(destination.contains("SUMMARY:Destination event"));
    assert!(moved_resource.contains(&format!("UID:{}", moved.uid)));
    assert!(moved_resource.contains("SUMMARY:Moved event"));
}

#[test]
fn adding_event_does_not_append_to_an_unrelated_resource() {
    let fixture = Fixture::new();
    fs::write(
        fixture.calendar_file(),
        concat!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//Calendar//EN\r\n",
            "BEGIN:VEVENT\r\nUID:existing@example.test\r\nDTSTAMP:20260301T000000Z\r\n",
            "DTSTART;VALUE=DATE:20260310\r\nDTEND;VALUE=DATE:20260311\r\nSUMMARY:Existing\r\n",
            "END:VEVENT\r\nEND:VCALENDAR\r\n"
        ),
    )
    .unwrap();
    let created = add_event(fixture.root(), "work", &draft("new@example.test")).unwrap();
    let original = fs::read_to_string(fixture.calendar_file()).unwrap();
    let added = fs::read_to_string(created.path).unwrap();
    assert!(original.contains("UID:existing@example.test"));
    assert!(!original.contains("UID:new@example.test"));
    assert!(added.contains("UID:new@example.test"));
}

#[test]
fn deleting_the_only_event_removes_its_resource() {
    let fixture = Fixture::new();
    let created = add_event(fixture.root(), "work", &draft("delete@example.test")).unwrap();
    delete_event(fixture.root(), "work", "delete@example.test", None, None).unwrap();
    assert!(!created.path.exists());
}

#[test]
fn moving_into_calendar_with_unrelated_uid_uses_a_dedicated_resource() {
    let fixture = Fixture::new();
    let destination = fixture.0.join("home");
    fs::create_dir_all(&destination).unwrap();
    add_event(fixture.root(), "work", &draft("moving@example.test")).unwrap();
    let unrelated = destination.join("existing.ics");
    fs::write(
        &unrelated,
        concat!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//Calendar//EN\r\n",
            "BEGIN:VEVENT\r\nUID:unrelated@example.test\r\nDTSTAMP:20260301T000000Z\r\n",
            "DTSTART;VALUE=DATE:20260310\r\nDTEND;VALUE=DATE:20260311\r\nSUMMARY:Unrelated\r\n",
            "END:VEVENT\r\nEND:VCALENDAR\r\n"
        ),
    )
    .unwrap();
    let moved = move_event(
        fixture.root(),
        "work",
        Some("home"),
        "moving@example.test",
        None,
        None,
        &EventPatch::default(),
    )
    .unwrap();
    assert_ne!(moved.path, unrelated);
    assert!(
        fs::read_to_string(unrelated)
            .unwrap()
            .contains("UID:unrelated@example.test")
    );
    assert!(
        fs::read_to_string(moved.path)
            .unwrap()
            .contains("UID:moving@example.test")
    );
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
        &EventPatch {
            start: Some("2026-03-20".into()),
            ..EventPatch::default()
        },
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
        &EventPatch {
            start: Some("2026-03-20T09:00".into()),
            end: Some("2026-03-20T10:00".into()),
            ..EventPatch::default()
        },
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
        &EventPatch {
            start: Some("2026-03-22".into()),
            end: Some("2026-03-24".into()),
            ..EventPatch::default()
        },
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
fn recurrence_identity_normalizes_textual_case_and_rejects_shape_mismatch() {
    let fixture = Fixture::new();
    fs::write(
        fixture.calendar_file(),
        concat!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//Calendar//EN\r\n",
            "BEGIN:VEVENT\r\nUID:timed-series@example.test\r\nDTSTAMP:20260301T000000Z\r\n",
            "DTSTART:20260301T090000Z\r\nDTEND:20260301T100000Z\r\n",
            "RRULE:FREQ=DAILY;COUNT=5\r\nSUMMARY:Original\r\nEND:VEVENT\r\n",
            "BEGIN:VEVENT\r\nUID:timed-series@example.test\r\nDTSTAMP:20260301T000000Z\r\n",
            "RECURRENCE-ID:20260302T090000Z\r\nDTSTART:20260302T110000Z\r\n",
            "DTEND:20260302T120000Z\r\nSUMMARY:Existing exception\r\nEND:VEVENT\r\n",
            "END:VCALENDAR\r\n"
        ),
    )
    .unwrap();

    edit_event(
        fixture.root(),
        "work",
        "timed-series@example.test",
        Some("20260302t090000z"),
        Some(RecurrenceScope::Instance),
        &EventPatch {
            summary: Some("Updated exception".into()),
            ..EventPatch::default()
        },
    )
    .unwrap();
    let contents = fs::read_to_string(fixture.calendar_file()).unwrap();
    assert_eq!(contents.matches("RECURRENCE-ID:").count(), 1);
    assert!(contents.contains("SUMMARY:Updated exception"));

    let date_only = edit_event(
        fixture.root(),
        "work",
        "timed-series@example.test",
        Some("20260302"),
        Some(RecurrenceScope::Instance),
        &EventPatch {
            summary: Some("Invalid shape".into()),
            ..EventPatch::default()
        },
    )
    .unwrap_err();
    assert!(matches!(date_only, CalendarError::Invalid(_)));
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
