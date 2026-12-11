use std::{
    path::PathBuf,
    process::{Command, Output},
};

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../crates/calendar/tests/fixtures/discovery")
}

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lumen-calendar"))
        .arg("--root")
        .arg(fixture_root())
        .args(arguments)
        .output()
        .unwrap()
}

#[test]
fn cli_lists_calendars_and_reads_calendar_qualified_events() {
    let output = run(&["calendars", "list"]);
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["calendars"][0]["id"], "provider/shared");
    assert_eq!(value["calendars"][0]["display_name"], "Shared Calendar");

    let output = run(&["events", "list", "--from", "2026-03-16"]);
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let events = value["events"].as_array().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["calendar_id"], "provider/shared");
    assert_eq!(events[0]["uid"], "shared@example.test");

    let output = run(&[
        "events",
        "show",
        "--calendar",
        "provider/shared",
        "--uid",
        "shared@example.test",
    ]);
    assert!(output.status.success());

    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["calendar_id"], "provider/shared");
    assert_eq!(value["uid"], "shared@example.test");
}
