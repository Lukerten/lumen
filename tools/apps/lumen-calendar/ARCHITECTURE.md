# lumen-calendar architecture

Rust + Slint port of the Quickshell calendar workspace (`src/menus/calendar-workspace`).
Rust owns all state and I/O; Slint renders and reports intent. The only contract between
them is the `Workspace` global in `ui/workspace.slint`, using the structs in `ui/types.slint`.

## Data flow

```
UI component ──callback──▶ Workspace global ──▶ bridge.rs ──▶ workspace.rs (controller)
                                                                │ state.rs (pure transitions)
                                                                │ backend.rs (port)
                                                                ▼
                                              disk.rs → calendar crate / actions.rs → mutations
UI component ◀──properties── Workspace global ◀── render.rs ◀── presenter.rs, month.rs, week.rs
```

Every callback mutates the controller; the bridge snapshots the controller before and after
(`changes.rs`) and `render.rs` updates only the sections whose inputs changed. List properties
are long-lived `VecModel`s updated in place (the calendar list row by row, so rows keep focus);
`editor-init` is published only when a new editor session starts.
After a successful mutation the controller returns to the agenda and reloads, like the QML.

## Rust modules (`src/`)

| Module | Responsibility |
| --- | --- |
| `main.rs` | Arguments (`--date`, `--new`, `--bench N`, `--exit-after-frame`), composition root, timings line |
| `instance.rs` | Single instance: `acquire(Request)` → `Primary(Listener)` or `Forwarded`; Unix socket, JSON lines |
| `activation.rs` | Wayland app-id constant; raising the window on a forwarded request (Hyprland only) |
| `model.rs` | App-level `CalendarEntry`, `Occurrence`, `EventKey`, `EventDetails` |
| `period.rs` | `ViewMode`, visible period (6-week month grid / Monday-based week), paging, title |
| `state.rs` | `WorkspaceState`: selected date, view, panel mode, editor action, selected event |
| `backend.rs` | `CalendarBackend` port: calendars, events in a period, details, apply an action |
| `disk.rs` | `DiskBackend` over `~/Calendars` + `$XDG_CONFIG_HOME/lumen/calendar.yaml` |
| `bench.rs` | Read-only synthetic backend for `--bench` |
| `actions.rs` | `CalendarAction` commands → calendar crate mutations; scope rules, edit diffing |
| `workspace.rs` | Controller: holds state + loaded data, builds actions from the selection |
| `presenter.rs` | Domain → UI structs (colors, labels, day cells, agenda, details) |
| `lanes.rs` | Greedy lane assignment for overlapping intervals (QML `assignLanes`) |
| `month.rs` | Month grid layout: multi-day bars per week row, single-day chips, "+N" overflow (2 lanes per day) |
| `week.rs` | Week grid: timed blocks side by side when overlapping, all-day bars across their days |
| `bridge.rs` | Binds `Workspace` callbacks, renders the changed sections after each update |
| `changes.rs` | `Snapshot` of the controller and the `Changed` sections between two snapshots |
| `render.rs` | One `render_*` per section of the global, backed by long-lived models |
| `theme.rs` | Loads Lumen's palette and theme slots |

## Command line and single instance

`lumen-calendar [--date YYYY-MM-DD] [--new]` — fixed contract with the Lumen shell.
The first invocation binds `$XDG_RUNTIME_DIR/lumen-calendar.sock` and shows the window
(Wayland app-id / class `lumen-calendar`). Later invocations write their request as one JSON line
to that socket and exit 0. `--new` opens the new-event editor, otherwise the request shows
the window; `--date` selects that date first. The primary applies requests through
`Bridge::apply` (plain `Workspace` navigation) and raises itself via
`hyprctl dispatch 'hl.dsp.focus({window="class:^lumen-calendar$"})'` when running on Hyprland.
A socket left by a crashed instance is removed when connecting to it fails.
`--bench` and `--exit-after-frame` skip single-instance entirely.

## The `Workspace` contract

See `ui/workspace.slint` (every member is documented there) and `ui/types.slint`.

- Properties are `in`: only Rust writes them. Keep transient UI state (hover, drag
  previews, field contents) local to components.
- Dates are `"YYYY-MM-DD"`; moments are `"YYYY-MM-DDTHH:MM:SS"` or `"YYYY-MM-DD"` for
  all-day events (end exclusive).
- Scopes are `"all" | "upcoming" | "instance"`, or `""` for non-recurring events.
  Recurring events require a scope; moving a series to another calendar requires `"all"`.
- Errors surface in `error-text` (header shows it in `Theme.error`); successes in `status-text`.

Adding to the contract: add the property/callback with a one-line comment in
`workspace.slint`, set/handle it in `bridge.rs`, and put logic in the controller or
presenter, not in the bridge.

## UI files (`ui/`) and phase-2 ownership

| Path | Owner | Notes |
| --- | --- | --- |
| `app.slint`, `workspace.slint`, `types.slint`, `theme.slint`, `header.slint` | foundation | Change only via contract additions |
| `views/month.slint`, `views/week.slint`, any `src/views_*.rs` | **A** | Month grid, week grid, all-day row, event chips, drag & drop |
| `sidebar/agenda.slint`, `sidebar/details.slint`, `sidebar/visibility.slint` | **B** | Agenda cards, details with scope prompts, color picker, reorder |
| `editor/*`, `controls/segmented-field.slint`, new pickers in `controls/` | **C** | Editor for new/edit/move, segmented date/time, calendar picker |
| `controls/pressable.slint` (`Pressable` base + `Motion` timings), `controls/button.slint` (`Button`, tones), `controls/text-field.slint` | shared | Extend compatibly; coordinate breaking changes |

Each stub starts with a `PHASE 2` comment naming its QML counterpart.

## Verification

```
cd tools
nix-shell -p pkg-config fontconfig freetype clippy --run \
  'cargo build -p lumen-calendar && cargo clippy -p lumen-calendar --all-targets --no-deps -- -D warnings && cargo test -p lumen-calendar -p calendar'
```

Running the window from a dev shell additionally needs `libxkbcommon`, `wayland` and
`libGL` on `LD_LIBRARY_PATH`.
