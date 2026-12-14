use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../crates/calendar/tests/fixtures/discovery")
}

fn run(arguments: &[&str]) -> Output {
    run_at(&fixture_root(), arguments)
}

fn run_at(root: &std::path::Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lumen-calendar"))
        .arg("--root")
        .arg(root)
        .arg("--config")
        .arg(root.join(".calendar-settings.yaml"))
        .args(arguments)
        .output()
        .unwrap()
}

fn temporary_root() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "lumen-calendar-cli-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(root.join("work")).unwrap();
    fs::write(root.join("work/displayname"), "Work\n").unwrap();
    root
}

#[test]
fn cli_lists_calendars_and_reads_calendar_qualified_events() {
    let output = run(&["calendars", "list"]);
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["calendars"][0]["id"], "provider/shared");
    assert_eq!(value["calendars"][0]["display_name"], "Shared Calendar");

    let output = run(&["list", "--from", "2026-03-16"]);
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let events = value["events"].as_array().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["calendar_id"], "provider/shared");
    assert_eq!(events[0]["uid"], "shared@example.test");

    let output = run(&["show", "provider/shared", "shared@example.test"]);
    assert!(output.status.success());

    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["calendar_id"], "provider/shared");
    assert_eq!(value["uid"], "shared@example.test");
}

#[test]
fn agenda_command_keeps_the_existing_qml_json_contract() {
    let output = run(&["agenda", "--date", "2026-03-16"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["days"]["2026-03-16"][0]["title"], "Shared event");
    assert!(value["days"]["2026-03-16"][0]["time"].is_string());

    let excluded = run(&[
        "agenda",
        "--date",
        "2026-03-16",
        "--exclude-calendar",
        "provider/shared",
    ]);
    assert!(
        excluded.status.success(),
        "{}",
        String::from_utf8_lossy(&excluded.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&excluded.stdout).unwrap();
    assert!(value["days"]["2026-03-16"].is_null());

    let human = run(&[
        "agenda",
        "--date",
        "2026-03-16",
        "--include-calendar",
        "provider/shared",
        "--human",
    ]);
    assert!(human.status.success());
    let text = String::from_utf8(human.stdout).unwrap();
    assert!(text.contains("Shared event"));
    assert!(serde_json::from_str::<serde_json::Value>(&text).is_err());
}

#[test]
fn cli_add_edit_and_delete_are_calendar_qualified() {
    let root = temporary_root();
    let added = run_at(
        &root,
        &[
            "add",
            "work",
            "--uid",
            "cli@example.test",
            "--title",
            "CLI event",
            "--start",
            "2026-05-03",
            "--end",
            "2026-05-04",
            "--all-day",
        ],
    );
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&added.stdout).unwrap();
    assert_eq!(value["calendar_id"], "work");
    assert_eq!(value["uid"], "cli@example.test");

    let edited = run_at(
        &root,
        &["edit", "work", "cli@example.test", "--title", "Changed"],
    );
    assert!(
        edited.status.success(),
        "{}",
        String::from_utf8_lossy(&edited.stderr)
    );
    assert!(
        fs::read_to_string(root.join("work/events.ics"))
            .unwrap()
            .contains("SUMMARY:Changed")
    );

    let denied = run_at(&root, &["delete", "work", "cli@example.test"]);
    assert!(!denied.status.success());

    let deleted = run_at(&root, &["delete", "work", "cli@example.test", "--yes"]);
    assert!(
        deleted.status.success(),
        "{}",
        String::from_utf8_lossy(&deleted.stderr)
    );
    assert!(
        !fs::read_to_string(root.join("work/events.ics"))
            .unwrap()
            .contains("cli@example.test")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn calendar_settings_command_supports_partial_updates_and_resets() {
    let root = temporary_root();
    let configured = run_at(
        &root,
        &[
            "calendars",
            "set",
            "--calendar",
            "work",
            "--name",
            "Studio",
            "--hidden",
            "--color",
            "base0b",
        ],
    );
    assert!(
        configured.status.success(),
        "{}",
        String::from_utf8_lossy(&configured.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&configured.stdout).unwrap();
    assert_eq!(value["calendars"][0]["display_name"], "Studio");
    assert_eq!(value["calendars"][0]["visible"], false);
    assert_eq!(value["calendars"][0]["color"], "base0B");

    let partial = run_at(
        &root,
        &["calendars", "set", "--calendar", "work", "--visible"],
    );
    assert!(partial.status.success());
    let value: serde_json::Value = serde_json::from_slice(&partial.stdout).unwrap();
    assert_eq!(value["calendars"][0]["display_name"], "Studio");
    assert_eq!(value["calendars"][0]["visible"], true);
    assert_eq!(value["calendars"][0]["color"], "base0B");

    let reset = run_at(
        &root,
        &[
            "calendars",
            "set",
            "--calendar",
            "work",
            "--reset-name",
            "--reset-color",
        ],
    );
    assert!(reset.status.success());
    let value: serde_json::Value = serde_json::from_slice(&reset.stdout).unwrap();
    assert_eq!(value["calendars"][0]["display_name"], "Work");
    assert_eq!(value["calendars"][0]["visible"], true);
    assert!(value["calendars"][0]["color"].is_null());
    let config = root.join(".calendar-settings.yaml");
    fs::write(&config, "version: invalid\n").unwrap();

    let listed = run_at(&root, &["calendars", "list"]);
    assert!(listed.status.success());
    assert!(String::from_utf8_lossy(&listed.stderr).contains("using defaults"));
    let value: serde_json::Value = serde_json::from_slice(&listed.stdout).unwrap();
    assert_eq!(value["calendars"][0]["visible"], true);
    assert!(value["calendars"][0]["color"].is_null());

    let update = run_at(
        &root,
        &["calendars", "set", "--calendar", "work", "--hidden"],
    );
    assert!(!update.status.success());
    assert_eq!(fs::read_to_string(&config).unwrap(), "version: invalid\n");
    fs::remove_dir_all(root).unwrap();
}
