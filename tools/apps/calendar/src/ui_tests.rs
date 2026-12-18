use std::cell::RefCell;

use gpui::{AppContext, Entity, Focusable, TestAppContext, VisualTestContext, WindowHandle};
use jiff::civil::date;

use crate::{
    actions::{ActionError, CalendarAction},
    backend::{CalendarBackend, Loaded},
    bench::BenchBackend,
    draft::DraftField,
    model::{CalendarEntry, EventDetails, Occurrence},
    period::Period,
    state::WorkspaceState,
    theme::Palette,
    types::{EditorAction, PanelMode, ViewMode},
    view_model::{CalendarViewModel, Intent},
    views::{CalendarAppView, theme::UiTheme},
    workspace::Workspace,
};

const BENCH_EVENT_COUNT: usize = 20;
const CHIP_LABEL: &str = "Event 16";

fn launch(
    cx: &mut TestAppContext,
    view: ViewMode,
) -> (WindowHandle<CalendarAppView>, VisualTestContext) {
    launch_with(cx, view, Box::new(BenchBackend::new(BENCH_EVENT_COUNT)))
}

fn launch_with(
    cx: &mut TestAppContext,
    view: ViewMode,
    backend: Box<dyn CalendarBackend>,
) -> (WindowHandle<CalendarAppView>, VisualTestContext) {
    let today = date(2026, 12, 17);
    let state = WorkspaceState::new(today, today, view);
    let workspace = Workspace::new(backend, state);
    let vm = cx.new(|_| CalendarViewModel::new(workspace, Palette::default()));
    let theme = UiTheme::default();
    let window = cx.add_window(move |window, cx| CalendarAppView::new(vm, theme, window, cx));
    let visual_cx = VisualTestContext::from_window(window.into(), cx);
    visual_cx.run_until_parked();
    (window, visual_cx)
}

fn vm_of(
    window: WindowHandle<CalendarAppView>,
    cx: &mut VisualTestContext,
) -> Entity<CalendarViewModel> {
    window.read_with(cx, |app, _| app.vm.clone()).unwrap()
}

fn dispatch(window: WindowHandle<CalendarAppView>, cx: &mut VisualTestContext, intent: Intent) {
    let _ = window.update(cx, |app, _window, cx| {
        app.dispatch(intent, cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn opening_month_chip_and_canceling_edit_returns_to_details(cx: &mut TestAppContext) {
    let (window, mut cx) = launch(cx, ViewMode::Month);
    let vm = vm_of(window, &mut cx);

    let key = cx.read(|app| {
        vm.read(app)
            .month()
            .items
            .iter()
            .find(|item| item.event.title == CHIP_LABEL)
            .expect("Event 16 chip")
            .event
            .key()
    });

    dispatch(window, &mut cx, Intent::OpenEvent(key));
    assert_eq!(
        cx.read(|app| vm.read(app).sidebar().panel),
        PanelMode::Detail
    );

    dispatch(window, &mut cx, Intent::OpenEditor(EditorAction::Edit));
    cx.read(|app| {
        let state = vm.read(app);
        assert_eq!(state.sidebar().panel, PanelMode::Edit);
        assert_eq!(state.editor().action, EditorAction::Edit);
        assert_eq!(state.editor().draft.title, CHIP_LABEL);
    });

    let _ = window.update(&mut cx, |app, window, cx| {
        let focus = app.editor_view.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    assert_eq!(
        cx.read(|app| vm.read(app).sidebar().panel),
        PanelMode::Detail
    );
}

#[gpui::test]
fn saving_opened_event_via_ctrl_enter_reaches_backend(cx: &mut TestAppContext) {
    let (window, mut cx) = launch(cx, ViewMode::Month);
    let vm = vm_of(window, &mut cx);

    let key = cx.read(|app| {
        vm.read(app)
            .month()
            .items
            .iter()
            .find(|item| item.event.title == CHIP_LABEL)
            .expect("Event 16 chip")
            .event
            .key()
    });

    dispatch(window, &mut cx, Intent::OpenEvent(key));
    dispatch(window, &mut cx, Intent::OpenEditor(EditorAction::Edit));

    let _ = window.update(&mut cx, |app, window, cx| {
        let focus = app.editor_view.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();

    assert_eq!(
        cx.read(|app| vm.read(app).header().error.clone()),
        "Bench mode is read-only"
    );
}

#[gpui::test]
fn moving_second_event_while_move_editor_is_open_refreshes_calendar_and_title(
    cx: &mut TestAppContext,
) {
    let (window, mut cx) = launch(cx, ViewMode::Week);
    let vm = vm_of(window, &mut cx);

    let (first, second) = cx.read(|app| {
        let events = &vm.read(app).week().timed_events;
        let first = events.first().expect("week has events").event.clone();
        let second = events
            .iter()
            .find(|item| item.event.calendar_id != first.calendar_id)
            .expect("week has second calendar event")
            .event
            .clone();
        (first, second)
    });

    for event in [first, second] {
        dispatch(window, &mut cx, Intent::OpenEvent(event.key()));
        dispatch(window, &mut cx, Intent::OpenEditor(EditorAction::Move));
        cx.read(|app| {
            let state = vm.read(app);
            assert_eq!(state.sidebar().panel, PanelMode::Edit);
            assert_eq!(state.editor().action, EditorAction::Move);
            assert_eq!(
                state
                    .sidebar()
                    .selected_event
                    .as_ref()
                    .map(|e| e.uid.as_str()),
                Some(event.uid.as_str())
            );
            assert_eq!(
                state.editor().calendar_name,
                event.calendar_id.replace("bench-", "Bench ")
            );
        });
    }
}

#[gpui::test]
fn typing_in_segmented_start_date_and_time_updates_end_date_and_time(cx: &mut TestAppContext) {
    let (window, mut cx) = launch(cx, ViewMode::Month);
    let vm = vm_of(window, &mut cx);

    dispatch(window, &mut cx, Intent::OpenEditor(EditorAction::New));

    let _ = window.update(&mut cx, |app, window, cx| {
        app.editor_view.update(cx, |ed, cx| {
            ed.start_date
                .update(cx, |f, cx| f.focus_segment(0, window, cx));
        });
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("1 9");
    cx.run_until_parked();

    cx.read(|app| {
        let ed = vm.read(app).editor();
        assert_eq!(ed.draft.start_date, "2026-12-19");
        assert_eq!(ed.draft.end_date, "2026-12-19");
        assert_eq!(ed.draft.end_time, "10:00");
    });

    let _ = window.update(&mut cx, |app, window, cx| {
        app.editor_view.update(cx, |ed, cx| {
            ed.start_time
                .update(cx, |f, cx| f.focus_segment(0, window, cx));
        });
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("2 3 3 0");
    cx.run_until_parked();

    let (end_date_field, end_time_field) = window
        .read_with(&cx, |app, cx| {
            let ed = app.editor_view.read(cx);
            (ed.end_date.read(cx).value(), ed.end_time.read(cx).value())
        })
        .unwrap();
    assert_eq!(end_date_field, "2026-12-20");
    assert_eq!(end_time_field, "00:30");
}

#[gpui::test]
fn saving_new_event_without_title_shows_validation_and_focuses_title(cx: &mut TestAppContext) {
    let (window, mut cx) = launch(cx, ViewMode::Month);
    let vm = vm_of(window, &mut cx);

    dispatch(window, &mut cx, Intent::OpenEditor(EditorAction::New));
    dispatch(window, &mut cx, Intent::EditorSave);

    cx.read(|app| {
        let state = vm.read(app);
        assert_eq!(state.sidebar().panel, PanelMode::Edit);
        assert_eq!(state.editor().validation_error, "Add a title");
        assert_eq!(state.editor().flagged_field, Some(DraftField::Title));
    });

    let title_focused = window
        .update(&mut cx, |app, window, cx| {
            app.editor_view
                .read(cx)
                .title_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        })
        .unwrap();
    assert!(
        title_focused,
        "title field should be focused on validation error"
    );
}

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

#[gpui::test]
fn keyboard_reorder_keeps_focus_on_moved_calendar(cx: &mut TestAppContext) {
    let (window, mut cx) = launch_with(cx, ViewMode::Month, Box::new(ReorderableBackend::new()));
    let vm = vm_of(window, &mut cx);

    let first_id = cx.read(|app| vm.read(app).sidebar().calendars[0].id.clone());

    let _ = window.update(&mut cx, |app, window, cx| {
        app.focus_calendar_grip(&first_id, window, cx);
    });
    cx.run_until_parked();

    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    assert_eq!(
        cx.read(|app| vm.read(app).sidebar().calendars[1].id.clone()),
        first_id
    );

    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    assert_eq!(
        cx.read(|app| vm.read(app).sidebar().calendars[2].id.clone()),
        first_id
    );

    let still_focused = window
        .update(&mut cx, |app, window, _| {
            app.calendar_grip_focus(&first_id)
                .is_some_and(|h| h.is_focused(window))
        })
        .unwrap();
    assert!(still_focused, "moved calendar grip should retain focus");
}
