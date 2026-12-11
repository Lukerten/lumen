# Lumen Calendar: implementation handoff

## Goal

Build a simple, keyboard-friendly calendar experience that feels native to Lumen and works directly with the user's **local calendar files**. Keep the visual language clean and restrained, taking cues from Google Calendar's compact month-and-agenda layout—not its network model or feature breadth.

Calendar files on disk are the source of truth. Do not introduce a remote calendar service, server dependency, account model, or a separate database as the canonical event store.

## Current state in `main`

- `tools/crates/calendar` reads `.ics` files recursively and expands events into date ranges and agenda entries.
- `tools/apps/lumen-calendar` exposes read-only `events`, `agenda`, and `details` subcommands as JSON. It currently reads from `~/Calendars`.
- `src/menus/calendar/CalendarMenu.qml` presents a month grid and selected-day agenda. `CalendarDates.qml` handles date selection; `UpcomingEvents.qml` renders agenda entries; `CalendarAgenda.qml` invokes the Rust CLI.
- The current menu resets to today when opened and the data path is read-only. There is no calendar list/filter UI, event editor, add/delete/move command, or drag-and-drop yet.
- Calendar menu colors currently inherit Lumen menu theme colors, with Base16 override slots in `src/menus/calendar/module.json`.

Keep the Rust crate responsible for calendar file discovery, parsing, validation, recurrence/timezone semantics, and mutations. QML should render state and send user actions through the CLI; it should not edit `.ics` files itself.

## Product and data constraints

1. **Local-first:** operate only on local calendar files. Network discovery and synchronization are out of scope.
2. **Interoperability:** retain valid iCalendar data, UIDs, recurrence rules, time zones, alarms, descriptions, locations, and unknown properties when editing an event. Do not silently flatten or discard unsupported data.
3. **Safe writes:** write atomically (temporary file in the same directory, then rename); keep the original filename when modifying an existing vdir item. Avoid partial writes and accidental event duplication.
4. **Stable identity:** use stable calendar identifiers and event UIDs—not visible labels or list positions—for commands and UI models.
5. **Explicit destructive actions:** deleting an event must identify the target calendar and event. Provide a clear confirmation in the UI and useful CLI errors; do not make a broad delete the default.
6. **Multiple calendars:** discover and represent calendars individually, including empty calendars. Confirm the on-disk calendar layout before assuming that every immediate child of `~/Calendars` is a calendar; the current reader only scans recursively.

## Phase 1 — complete the Rust calendar CLI

Make the local CLI a dependable interface for both humans and the future Quickshell menu. Keep machine-readable JSON output stable, put diagnostics on stderr, and return non-zero status on invalid input or failed writes.

### Calendar operations

- List calendars with stable ID/path, display label, color metadata, and current visibility state.
- Select/include/exclude calendars for event and agenda queries. Preserve a clear default (all calendars unless explicitly filtered, unless existing user config establishes otherwise).
- Read event details by calendar ID plus UID so duplicate UIDs across calendars are unambiguous.
- Support metadata updates needed by the UI: display label, visible/hidden state, and color.

### Event operations

- Add an event to a specifically selected calendar, with a useful interactive terminal mode as well as explicit CLI flags suitable for QML invocation.
- Edit an event by calendar ID and UID. Support changing title, description, location, start/end, all-day state, time zone, and target calendar where safe.
- Delete an event by calendar ID and UID, with an explicit confirmation mode for interactive use and an explicit non-interactive flag for the UI.
- Move/reschedule an event while preserving duration by default; allow the caller to provide a new end when needed. Distinguish moving an event to a different date/time from moving it to another calendar.
- Return the resulting event representation and any warnings so the UI can refresh without parsing CLI prose.

### CLI shape and implementation notes

Choose a consistent command vocabulary such as `calendars list`, `events list`, `events show`, `events add`, `events edit`, `events delete`, and `events move`; exact names can follow the existing Clap conventions. Add `--json` or consistently emit JSON for machine-facing commands, with human-readable output available for terminal use.

Before implementing writes, verify the current `ical-rs` capabilities and select a serialization/update strategy that preserves properties the tool does not understand. Define behavior for recurring series versus a single occurrence, moved recurrence exceptions, floating times, UTC/local times, DST boundaries, all-day exclusive end dates, malformed files, duplicate UIDs, and concurrent edits. Reject ambiguous destructive edits rather than guessing.

Calendar color/visibility metadata needs a documented local format. Prefer stable, human-editable metadata associated with each local calendar; map calendar colors to Base16 palette slots in Lumen. Do not store a rendered color in a way that prevents it following theme changes. Document fallback behavior for missing or invalid metadata and preserve any existing vdir metadata.

### Phase 1 acceptance checks

- Unit/integration tests cover listing and filtering multiple calendars, missing/invalid metadata, add/edit/delete, atomic write failure, recurring events, time zones/DST, all-day events, moved exceptions, and round-tripping unknown iCalendar properties.
- A failed edit leaves the original file intact. Repeating an add does not silently create a duplicate event.
- Human and JSON modes have documented behavior, stable identifiers, useful validation errors, and meaningful exit codes.
- CLI can operate against a temporary fixture directory/root for tests; it must not require writing to the developer's real `~/Calendars` during tests.
- Existing read-only commands and Quickshell agenda output remain compatible or are migrated together with explicit tests.

## Phase 2 — Quickshell calendar menu

Extend the existing `src/menus/calendar` components and reuse Lumen's menu, theme, spacing, and typography patterns. Use a simple Google Calendar-inspired composition: compact month navigation/grid plus a legible agenda for the selected date. Treat that as a layout reference, not a requirement to reproduce Google's branding.

### Main interactions

- Show a calendar list with readable labels, per-calendar color markers, and visible/hidden toggles. Hidden calendars are excluded from the grid and agenda without changing their files.
- Color each calendar using an editable Base16 palette slot. Persist the slot selection locally and render the same color consistently in date markers, event labels, and agenda rows.
- Add an event from the selected date. Include title, date, start/end time or all-day, optional details, and an explicit calendar selector. Choose a sensible default calendar but always show which calendar will receive the event.
- Open an event to inspect and edit it; support rescheduling, calendar reassignment, and deletion. Confirm destructive deletion and show useful success/error feedback.
- Support dragging an event to another date and, where practical, another calendar. Preserve duration by default. Make drop targets and resulting changes clear; provide a keyboard-accessible alternative for every drag action.
- Refresh from the Rust CLI after writes and handle filesystem changes/errors without leaving stale UI state.

### Keyboard-first behavior

Define and document a small, discoverable keymap before implementation. At minimum:

- Navigate dates and month grid with arrow keys; provide a direct “today” action.
- Move focus between the month grid, calendar list, agenda, and event editor without requiring a mouse.
- Open an event, start adding one, save, cancel/close, and invoke edit/delete through visible or discoverable shortcuts.
- Keep focus visible, restore focus after dialogs, and make focus order predictable. Do not bind common text-editing keys while a text field is active.

### UI and implementation boundaries

- Preserve existing Lumen theme tokens and Base16 conventions; avoid introducing a second styling system.
- Keep CLI calls structured and asynchronous. Do not block QML rendering while reading or writing calendars.
- Use stable IDs in the QML model; never address events by row index.
- Treat drag-and-drop as a presentation of the same move/reschedule operation available through keyboard controls.
- Handle loading, empty, hidden-calendar, parse-warning, write-failure, and stale-data states explicitly.
- Keep the initial menu focused and compact; defer advanced views and bulk operations unless real use demonstrates a need.

### Phase 2 acceptance checks

- A user can operate the common flows—change month/date, toggle calendars, inspect/add/edit/move/delete an event—using keyboard only.
- Dragging and keyboard rescheduling produce equivalent CLI operations and preserve event metadata.
- Calendar labels/colors remain consistent after restart; changing a theme Base16 palette updates the rendered color without corrupting event data.
- UI refreshes after mutations and reports failures without pretending the write succeeded.
- Existing month-grid and agenda behavior remains correct for recurring, multi-day, all-day, and timezone-sensitive events.

## Suggested delivery order

1. Inspect actual `~/Calendars` layout and metadata; confirm the intended CLI compatibility contract.
2. Design and test the Rust calendar discovery/metadata model.
3. Implement safe calendar/event mutations and CLI JSON interfaces with fixtures.
4. Document commands and verify the CLI manually against a copy of real calendars.
5. Update the QML read path to consume calendar IDs, labels, colors, and visibility.
6. Add calendar toggles and event details/editor; wire add/edit/delete through the CLI.
7. Add keyboard navigation and equivalent keyboard rescheduling.
8. Add drag-and-drop rescheduling/reassignment; test edge cases and failure recovery.

Do not begin with drag-and-drop. Establish correct, tested mutation semantics in the Rust layer first, then make both keyboard and pointer interactions call that same interface.
