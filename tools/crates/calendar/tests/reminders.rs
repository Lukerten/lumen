use std::{
    collections::BTreeSet,
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use calendar::{ReminderSchedule, load_calendars, reminders_until};

#[test]
fn reminder_query_uses_fallback_alarm_and_calendar_visibility() {
    let root = temp_directory();
    let calendar = root.join("work");
    fs::create_dir_all(&calendar).unwrap();
    let start = ical::recur::IcalRecurDateTime::parse("20261215T120000Z")
        .unwrap()
        .seconds();
    fs::write(
        calendar.join("events.ics"),
        concat!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\n",
            "UID:reminder-test\r\nDTSTART:20261215T120000Z\r\nDTEND:20261215T130000Z\r\n",
            "SUMMARY:Future event\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        ),
    )
    .unwrap();
    let calendars = load_calendars(&root, &root.join("missing-config.yaml"))
        .unwrap()
        .calendars;
    let due = reminders_until(&calendars, start - 7200, start).unwrap();
    assert_eq!(due.reminders.len(), 1);
    assert_eq!(due.reminders[0].scheduled_at, start - 3600);
    assert!(
        reminders_until(&calendars, start - 3500, start)
            .unwrap()
            .reminders
            .is_empty()
    );

    fs::create_dir_all(root.join("settings")).unwrap();
    fs::write(
        root.join("settings/calendars.yaml"),
        "version: 1\ncalendars:\n  work:\n    visible: false\n",
    )
    .unwrap();
    let hidden = load_calendars(&root, &root.join("settings/calendars.yaml"))
        .unwrap()
        .calendars;
    assert!(
        reminders_until(&hidden, start - 7200, start)
            .unwrap()
            .reminders
            .is_empty()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn explicit_no_reminder_suppresses_fallback() {
    let root = temp_directory();
    let calendar = root.join("work");
    fs::create_dir_all(&calendar).unwrap();
    let start = ical::recur::IcalRecurDateTime::parse("20261215T120000Z")
        .unwrap()
        .seconds();
    fs::write(
        calendar.join("events.ics"),
        concat!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n",
            "BEGIN:VEVENT\r\nUID:no-reminder\r\nDTSTART:20261215T120000Z\r\n",
            "DTEND:20261215T130000Z\r\nSUMMARY:Quiet\r\nX-LUMEN-NO-REMINDER:TRUE\r\n",
            "END:VEVENT\r\nEND:VCALENDAR\r\n"
        ),
    )
    .unwrap();
    let calendars = load_calendars(&root, &root.join("config.yaml"))
        .unwrap()
        .calendars;
    let result = reminders_until(&calendars, start - 7200, start).unwrap();
    assert!(result.reminders.is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn native_valarm_rules_resolve_day_durations_across_dst() {
    let root = temp_directory();
    let calendar = root.join("work");
    fs::create_dir_all(&calendar).unwrap();
    fs::write(
        calendar.join("events.ics"),
        concat!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n",
            "BEGIN:VTIMEZONE\r\nTZID:America/New_York\r\n",
            "BEGIN:STANDARD\r\nDTSTART:19701101T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU\r\n",
            "TZOFFSETFROM:-0400\r\nTZOFFSETTO:-0500\r\nEND:STANDARD\r\n",
            "BEGIN:DAYLIGHT\r\nDTSTART:19700308T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU\r\n",
            "TZOFFSETFROM:-0500\r\nTZOFFSETTO:-0400\r\nEND:DAYLIGHT\r\nEND:VTIMEZONE\r\n",
            "BEGIN:VEVENT\r\nUID:dst-event\r\nDTSTART;TZID=America/New_York:20240311T090000\r\n",
            "DTEND;TZID=America/New_York:20240311T100000\r\nSUMMARY:DST event\r\n",
            "BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-P1D\r\nEND:VALARM\r\n",
            "END:VEVENT\r\nEND:VCALENDAR\r\n"
        ),
    )
    .unwrap();
    let at_nine_local = ical::recur::IcalRecurDateTime::parse("20240310T130000Z")
        .unwrap()
        .seconds();
    let calendars = load_calendars(&root, &root.join("config.yaml"))
        .unwrap()
        .calendars;
    let result = reminders_until(&calendars, at_nine_local - 60, at_nine_local + 60).unwrap();
    assert_eq!(result.reminders.len(), 1);
    assert_eq!(result.reminders[0].scheduled_at, at_nine_local);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn all_day_fallback_is_scheduled_on_the_event_date() {
    let root = temp_directory();
    let calendar = root.join("work");
    fs::create_dir_all(&calendar).unwrap();
    let event_date = ical::recur::IcalRecurDateTime::parse("20261215T000000Z")
        .unwrap()
        .seconds();
    fs::write(
        calendar.join("events.ics"),
        concat!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\n",
            "UID:all-day\r\nDTSTART;VALUE=DATE:20261215\r\nDTEND;VALUE=DATE:20261216\r\n",
            "SUMMARY:All day\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        ),
    )
    .unwrap();
    let calendars = load_calendars(&root, &root.join("config.yaml"))
        .unwrap()
        .calendars;
    let result =
        reminders_until(&calendars, event_date - 24 * 3600, event_date + 24 * 3600).unwrap();
    assert_eq!(result.reminders.len(), 1);
    assert_eq!(result.reminders[0].time_context, "2026-12-15");
    let window = event_date - 24 * 3600..event_date + 24 * 3600;
    assert!(window.contains(&result.reminders[0].scheduled_at));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn reminder_schedule_owns_file_index_updates_and_expiration() {
    let root = temp_directory();
    let calendar = root.join("work");
    fs::create_dir_all(&calendar).unwrap();
    let path = calendar.join("events.ics");
    let start = ical::recur::IcalRecurDateTime::parse("20261215T120000Z")
        .unwrap()
        .seconds();
    let event = |title: &str| {
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:schedule-test\r\nDTSTART:20261215T120000Z\r\nDTEND:20261215T130000Z\r\nSUMMARY:{title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        )
    };
    fs::write(&path, event("Before")).unwrap();

    let (mut schedule, warnings) =
        ReminderSchedule::load(&root, &root.join("config.yaml"), start - 7200).unwrap();
    assert!(warnings.is_empty());
    assert_eq!(schedule.reminders().count(), 1);

    fs::write(&path, event("After")).unwrap();
    let (rescan, warnings) = schedule.apply_changes(
        BTreeSet::from([path]),
        &root,
        &root.join("config.yaml"),
        start - 7200,
    );
    assert!(!rescan);
    assert!(warnings.is_empty());
    assert_eq!(schedule.reminders().next().unwrap().title, "After");
    schedule.retain_after(start);
    assert_eq!(schedule.reminders().count(), 0);

    fs::remove_dir_all(root).unwrap();
}

fn temp_directory() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("lumen-reminders-{}-{nonce}", std::process::id()))
}
