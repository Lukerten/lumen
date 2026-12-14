# Lumen

Lumen is a Nix-first menu and status bar built with [Quickshell](https://quickshell.org/).
It is designed for my personal Nix configuration and is developed in my free
time. Nix flakes are the intended way to consume it, though Lumen can also be
used without flakes.

This is a personal project, not a general-purpose desktop environment. Outside
of my setup, adapting it to your system may take some work.

## Design

The interface is built with Quickshell. Complex logic is implemented in Rust
binaries for performance; these binaries are required for the bar to work
properly.

## Calendar commands

Event operations are top-level `lumen-calendar` commands. Calendar IDs and UIDs
are positional for event mutations:

```sh
lumen-calendar add work --uid event-123 --title "Dentist" \
  --start 2026-05-03T09:00 --end 2026-05-03T10:00
lumen-calendar edit work event-123 --title "Dentist appointment"
lumen-calendar move work event-123 --start 2026-05-04T09:00
lumen-calendar delete work event-123 --yes
```

Use `lumen-calendar list --from YYYY-MM-DD` to list events and
`lumen-calendar show CALENDAR_ID UID` for details. Recurring edits, moves, and
deletes require `--scope all|upcoming|instance`; upcoming and instance scopes
also require `--recurrence-id`. Calendar preferences remain under
`lumen-calendar calendars list` and `lumen-calendar calendars set`.

## Changes and releases

Lumen uses [Changie](https://changie.dev/) for change tracking and release
notes; its configuration is in `.changie.yaml`.
