//! Headless pointer tests: every path into the editor must react to a real mouse click,
//! not only to accessibility actions.

use std::cell::RefCell;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery, init_no_event_loop};
use jiff::civil::date;
use slint::{
    ComponentHandle, Model, SharedString,
    platform::{Key, PointerEventButton, WindowEvent},
};

use crate::{
    AppWindow, EditorAction, EventUi, PanelMode, ViewMode, Workspace as WorkspaceGlobal,
    actions::{ActionError, CalendarAction},
    backend::{CalendarBackend, Loaded},
    bench::BenchBackend,
    bridge::Bridge,
    model::{CalendarEntry, EventDetails, Occurrence},
    period::Period,
    state::WorkspaceState,
    theme::Palette,
    workspace::Workspace,
};

const BENCH_EVENT_COUNT: usize = 20;
const CHIP_LABEL: &str = "Event 16";

fn launch_month_view() -> AppWindow {
    launch(ViewMode::Month)
}

fn launch(view: ViewMode) -> AppWindow {
    launch_with(view, Box::new(BenchBackend::new(BENCH_EVENT_COUNT)))
}

fn launch_with(view: ViewMode, backend: Box<dyn CalendarBackend>) -> AppWindow {
    init_no_event_loop();
    let app = AppWindow::new().unwrap();
    app.window()
        .set_size(slint::LogicalSize::new(1100.0, 750.0));
    let today = date(2026, 12, 17);
    let state = WorkspaceState::new(today, today, view);
    let workspace = Workspace::new(backend, state);
    Bridge::new(&app, workspace, Palette::default()).connect();
    app.show().unwrap();
    app
}

fn click(app: &AppWindow, label: &str) {
    ElementHandle::find_by_accessible_label(app, label)
        .next()
        .unwrap_or_else(|| panic!("no element labelled {label:?}"))
        .mock_single_click(PointerEventButton::Left);
}

fn open_chip_details(app: &AppWindow) {
    click(app, CHIP_LABEL);
    let global = app.global::<WorkspaceGlobal>();
    assert_eq!(global.get_panel_mode(), PanelMode::Detail);
    assert!(global.get_has_selected_event());
}

fn assert_editor(app: &AppWindow, action: EditorAction) {
    let global = app.global::<WorkspaceGlobal>();
    assert_eq!(global.get_panel_mode(), PanelMode::Edit);
    assert_eq!(global.get_editor_action(), action);
}

#[test]
fn clicking_edit_on_a_month_chip_opens_the_editor_and_cancel_returns() {
    let app = launch_month_view();
    open_chip_details(&app);
    click(&app, "Edit");
    assert_editor(&app, EditorAction::Edit);
    click(&app, "Cancel");
    assert_ne!(
        app.global::<WorkspaceGlobal>().get_panel_mode(),
        PanelMode::Edit
    );
}

#[test]
fn saving_an_opened_event_unchanged_reaches_the_backend() {
    let app = launch_month_view();
    open_chip_details(&app);
    click(&app, "Edit");
    assert_eq!(
        app.global::<WorkspaceGlobal>()
            .get_editor_init()
            .draft
            .title,
        CHIP_LABEL
    );
    click(&app, "Save");
    // The bench backend rejects writes, so reaching it proves the prefilled draft was valid.
    assert_eq!(
        app.global::<WorkspaceGlobal>().get_error_text(),
        "Bench mode is read-only"
    );
}

#[test]
fn clicking_move_opens_the_editor_in_move_mode() {
    let app = launch_month_view();
    open_chip_details(&app);
    click(&app, "Move");
    assert_editor(&app, EditorAction::Move);
}

fn editor_calendar_name(app: &AppWindow) -> String {
    // Runs pending `changed` handlers, as one event-loop iteration would.
    slint::platform::update_timers_and_animations();
    ElementQuery::from_root(app)
        .match_accessible_role(AccessibleRole::Combobox)
        .find_first()
        .expect("editor calendar field")
        .accessible_value()
        .unwrap_or_default()
        .into()
}

#[test]
fn moving_a_second_event_while_the_move_editor_is_open_shows_the_second_event() {
    let app = launch(ViewMode::Week);
    let global = app.global::<WorkspaceGlobal>();
    let events: Vec<EventUi> = global
        .get_week_events()
        .iter()
        .map(|item| item.event)
        .collect();
    let first = events.first().expect("week has events").clone();
    let second = events
        .iter()
        .find(|event| event.calendar_id != first.calendar_id)
        .expect("week has an event in another calendar")
        .clone();
    // Reading the calendar field after each open makes the editor instantiate in between,
    // as a rendered frame would.
    for event in [first, second.clone()] {
        global.invoke_open_event(event.clone());
        global.invoke_open_editor(EditorAction::Move);
        assert_editor(&app, EditorAction::Move);
        assert_eq!(global.get_selected_event().uid, event.uid);
        assert_eq!(
            editor_calendar_name(&app),
            event.calendar_id.replace("bench-", "Bench ")
        );
    }
}

#[test]
fn clicking_new_event_opens_an_empty_editor() {
    let app = launch_month_view();
    click(&app, "+  New event");
    assert_editor(&app, EditorAction::New);
    click(&app, "Cancel");
    assert_ne!(
        app.global::<WorkspaceGlobal>().get_panel_mode(),
        PanelMode::Edit
    );
}

#[test]
fn new_event_editor_shows_day_and_duration_hints() {
    let app = launch_month_view();
    click(&app, "+  New event");
    assert_editor(&app, EditorAction::New);
    for hint in ["Today", "1 h"] {
        assert!(
            ElementHandle::find_by_accessible_label(&app, hint)
                .next()
                .is_some(),
            "editor hint {hint:?} missing"
        );
    }
}

fn field_value(app: &AppWindow, label: &str) -> String {
    ElementHandle::find_by_accessible_label(app, label)
        .next()
        .unwrap_or_else(|| panic!("no field labelled {label:?}"))
        .accessible_value()
        .unwrap_or_default()
        .into()
}

/// Clicks the first segment of a date or time field, just inside its left edge.
fn click_first_segment(app: &AppWindow, label: &str) {
    const INSIDE_LEFT_EDGE: f32 = 16.0;
    let field = ElementHandle::find_by_accessible_label(app, label)
        .next()
        .expect("segmented field");
    let (origin, size) = (field.absolute_position(), field.size());
    let position =
        slint::LogicalPosition::new(origin.x + INSIDE_LEFT_EDGE, origin.y + size.height / 2.0);
    let button = PointerEventButton::Left;
    app.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    app.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn type_text(app: &AppWindow, text: &str) {
    for character in text.chars() {
        let key = SharedString::from(character.to_string());
        app.window()
            .dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
        app.window()
            .dispatch_event(WindowEvent::KeyReleased { text: key });
    }
}

#[test]
fn timed_events_show_an_end_date_beside_the_end_time() {
    let app = launch_month_view();
    click(&app, "+  New event");
    assert_eq!(field_value(&app, "End date"), "2026-12-17");
    assert_eq!(field_value(&app, "End time"), "10:00");
}

#[test]
fn changing_the_start_date_moves_the_end_date_with_it() {
    let app = launch_month_view();
    click(&app, "+  New event");
    click_first_segment(&app, "Start date");
    type_text(&app, "19");
    assert_eq!(field_value(&app, "Start date"), "2026-12-19");
    assert_eq!(field_value(&app, "End date"), "2026-12-19");
    assert_eq!(field_value(&app, "End time"), "10:00");
}

#[test]
fn a_late_start_time_carries_the_end_into_the_next_day() {
    let app = launch_month_view();
    click(&app, "+  New event");
    click_first_segment(&app, "Start time");
    type_text(&app, "2330");
    assert_eq!(field_value(&app, "End date"), "2026-12-18");
    assert_eq!(field_value(&app, "End time"), "00:30");
}

#[test]
fn saving_a_new_event_without_title_shows_the_message_and_stays_in_the_editor() {
    let app = launch_month_view();
    click(&app, "+  New event");
    click(&app, "Create event");
    assert_editor(&app, EditorAction::New);
    assert!(
        ElementHandle::find_by_accessible_label(&app, "⚠ Add a title")
            .next()
            .is_some(),
        "footer validation message missing"
    );
}

/// Bench data whose calendar order can be changed, like the disk backend's config.
struct ReorderableBackend {
    bench: BenchBackend,
    calendars: RefCell<Vec<CalendarEntry>>,
}

impl ReorderableBackend {
    fn new() -> Self {
        let bench = BenchBackend::new(BENCH_EVENT_COUNT);
        let calendars = RefCell::new(bench.calendars().unwrap().value);
        Self { bench, calendars }
    }
}

impl CalendarBackend for ReorderableBackend {
    fn calendars(&self) -> Result<Loaded<Vec<CalendarEntry>>, ActionError> {
        Ok(Loaded {
            value: self.calendars.borrow().clone(),
            warnings: Vec::new(),
        })
    }

    fn events(
        &self,
        period: Period,
        ids: &[String],
    ) -> Result<Loaded<Vec<Occurrence>>, ActionError> {
        self.bench.events(period, ids)
    }

    fn details(&self, calendar_id: &str, uid: &str) -> Result<Option<EventDetails>, ActionError> {
        self.bench.details(calendar_id, uid)
    }

    fn apply(&self, action: CalendarAction) -> Result<(), ActionError> {
        let CalendarAction::Reorder(ids) = action else {
            return self.bench.apply(action);
        };
        let mut calendars = self.calendars.borrow_mut();
        calendars.sort_by_key(|calendar| ids.iter().position(|id| *id == calendar.id));
        Ok(())
    }
}

fn calendar_ids(app: &AppWindow) -> Vec<SharedString> {
    app.global::<WorkspaceGlobal>()
        .get_calendars()
        .iter()
        .map(|calendar| calendar.id)
        .collect()
}

fn press_down(app: &AppWindow) {
    let key = SharedString::from(Key::DownArrow);
    app.window()
        .dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
    app.window()
        .dispatch_event(WindowEvent::KeyReleased { text: key });
    // Runs the `changed` handler that hands the focus to the moved row.
    slint::platform::update_timers_and_animations();
}

#[test]
fn keyboard_reorder_keeps_the_focus_on_the_moved_calendar() {
    let app = launch_with(ViewMode::Month, Box::new(ReorderableBackend::new()));
    let calendars = app.global::<WorkspaceGlobal>().get_calendars();
    let first = calendar_ids(&app)[0].clone();
    let grip = format!("Reorder {}", first.replace("bench-", "Bench "));
    ElementHandle::find_by_accessible_label(&app, &grip)
        .next()
        .unwrap_or_else(|| panic!("no element labelled {grip:?}"))
        .invoke_accessible_default_action();
    press_down(&app);
    assert_eq!(calendar_ids(&app)[1], first);
    // Only a focus that followed the calendar moves it on; otherwise the swap would undo itself.
    press_down(&app);
    assert_eq!(calendar_ids(&app)[2], first);
    assert!(
        app.global::<WorkspaceGlobal>().get_calendars() == calendars,
        "calendars model was replaced"
    );
}

#[test]
fn editor_date_fields_align_with_the_all_day_checkbox() {
    let app = launch_month_view();
    click(&app, "+  New event");
    let left_edge = |label: &str| {
        ElementHandle::find_by_accessible_label(&app, label)
            .next()
            .unwrap_or_else(|| panic!("no element labelled {label:?}"))
            .absolute_position()
            .x
    };
    let checkbox = left_edge("All day");
    assert!((left_edge("Start date") - checkbox).abs() < 0.5);
    assert!((left_edge("End date") - checkbox).abs() < 0.5);
}
