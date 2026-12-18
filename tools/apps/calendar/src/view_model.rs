pub mod editor;
pub mod present;
pub mod segmented;
pub mod week_move;

use calendar::RecurrenceScope;
use jiff::civil::Date;

use crate::{
    actions::CalendarAction,
    changes::{Changed, Snapshot},
    instance::Request,
    model::EventKey,
    month, period,
    state::WorkspaceState,
    theme::Palette,
    types::{
        CalendarRow, ColorSlot, DayCell, EditorAction, EditorPopover, EventDetailsView, EventItem,
        PanelMode, SpanItem, ViewMode, WeekEvent,
    },
    week,
    workspace::Workspace,
};

use self::{
    editor::EditorViewModel,
    present::CalendarColors,
    week_move::{DropOutcome, plan_drop},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    SelectDate(Date),
    NextPeriod,
    PreviousPeriod,
    GoToday,
    SetView(ViewMode),
    OpenEvent(EventKey),
    OpenEditor(EditorAction),
    ClosePanel,
    LeaveEditor,
    ToggleDeleteConfirm,
    SetDeleteScope(RecurrenceScope),
    ConfirmDelete,
    ToggleCalendar(String),
    SetCalendarColor {
        calendar_id: String,
        slot: String,
    },
    ReorderCalendars {
        from: usize,
        to: usize,
    },
    DropWeekEvent {
        event: EventKey,
        day: usize,
        requested_start_minute: i32,
    },
    EditorSetTitle(String),
    EditorSetLocation(String),
    EditorSetDescription(String),
    EditorSetAllDay(bool),
    EditorSetStartDate(String),
    EditorSetStartTime(String),
    EditorSetEndDate(String),
    EditorSetEndTime(String),
    EditorPickCalendar(usize),
    EditorPickTimeSlot(usize),
    EditorSetScope(RecurrenceScope),
    EditorTogglePopover(EditorPopover),
    EditorClosePopover,
    EditorMovePopoverHighlight(i32),
    EditorSetPopoverHighlight(usize),
    EditorConfirmPopover,
    EditorSave,
    ApplyRequest(Request),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeaderViewData {
    pub title: String,
    pub status: String,
    pub error: String,
    pub view: ViewMode,
    pub today: Date,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonthViewData {
    pub cells: Vec<DayCell>,
    pub items: Vec<SpanItem>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WeekViewData {
    pub days: Vec<DayCell>,
    pub timed_events: Vec<WeekEvent>,
    pub all_day_bars: Vec<SpanItem>,
    pub all_day_lanes: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SidebarViewData {
    pub panel: PanelMode,
    pub selected_date_label: String,
    pub agenda: Vec<EventItem>,
    pub calendars: Vec<CalendarRow>,
    pub color_slots: Vec<ColorSlot>,
    pub selected_event: Option<EventItem>,
    pub details: EventDetailsView,
    pub confirming_delete: bool,
    pub delete_scope: Option<RecurrenceScope>,
}

pub struct CalendarViewModel {
    workspace: Workspace,
    palette: Palette,
    header: HeaderViewData,
    month: MonthViewData,
    week: WeekViewData,
    sidebar: SidebarViewData,
    editor: EditorViewModel,
}

impl CalendarViewModel {
    pub fn new(workspace: Workspace, palette: Palette) -> Self {
        let state = workspace.state();
        let header = HeaderViewData {
            title: period::title(state.selected_date),
            status: String::new(),
            error: String::new(),
            view: state.view,
            today: state.today,
        };
        let sidebar = SidebarViewData {
            color_slots: present::color_slots(&palette),
            delete_scope: Some(RecurrenceScope::All),
            ..SidebarViewData::default()
        };
        let mut vm = Self {
            workspace,
            palette,
            header,
            month: MonthViewData::default(),
            week: WeekViewData::default(),
            sidebar,
            editor: EditorViewModel::default(),
        };
        vm.refresh(Changed::ALL);
        vm
    }

    pub fn header(&self) -> &HeaderViewData {
        &self.header
    }

    pub fn month(&self) -> &MonthViewData {
        &self.month
    }

    pub fn week(&self) -> &WeekViewData {
        &self.week
    }

    pub fn sidebar(&self) -> &SidebarViewData {
        &self.sidebar
    }

    pub fn editor(&self) -> &EditorViewModel {
        &self.editor
    }

    pub fn selected_date(&self) -> Date {
        self.workspace.state().selected_date
    }

    pub fn event_count(&self) -> usize {
        self.workspace.events().len()
    }

    pub fn dispatch(&mut self, intent: Intent) -> bool {
        match intent {
            Intent::SelectDate(date) => {
                self.mutate_workspace(|w| w.navigate(|s| s.select_date(date)))
            }
            Intent::NextPeriod => self.mutate_workspace(|w| w.navigate(|s| s.page(1))),
            Intent::PreviousPeriod => self.mutate_workspace(|w| w.navigate(|s| s.page(-1))),
            Intent::GoToday => self.mutate_workspace(|w| w.navigate(WorkspaceState::go_today)),
            Intent::SetView(view) => self.mutate_workspace(|w| w.set_view(view)),
            Intent::OpenEvent(key) => self.mutate_workspace(|w| w.open_event(key)),
            Intent::OpenEditor(action) => self.mutate_workspace(|w| w.open_editor(action)),
            Intent::ClosePanel => {
                self.mutate_workspace(|w| w.navigate(WorkspaceState::close_panel))
            }
            Intent::LeaveEditor => {
                if self.editor.has_event
                    && let Some(key) = self.workspace.state().selected_event.clone()
                {
                    return self.mutate_workspace(|w| w.open_event(key));
                }
                self.mutate_workspace(|w| w.navigate(WorkspaceState::close_panel))
            }
            Intent::ToggleDeleteConfirm => {
                self.sidebar.confirming_delete = !self.sidebar.confirming_delete;
                true
            }
            Intent::SetDeleteScope(scope) => {
                if self.sidebar.delete_scope == Some(scope) {
                    return false;
                }
                self.sidebar.delete_scope = Some(scope);
                true
            }
            Intent::ConfirmDelete => {
                let recurring = self
                    .sidebar
                    .selected_event
                    .as_ref()
                    .is_some_and(|event| event.recurring);
                let scope = if recurring {
                    self.sidebar.delete_scope.or(Some(RecurrenceScope::All))
                } else {
                    None
                };
                self.sidebar.confirming_delete = false;
                self.mutate_workspace(|w| {
                    let action = w.delete_selected(scope);
                    w.perform(action);
                })
            }
            Intent::ToggleCalendar(id) => self.mutate_workspace(|w| {
                let action = w.toggle_calendar(&id);
                w.perform(action);
            }),
            Intent::SetCalendarColor { calendar_id, slot } => self.mutate_workspace(|w| {
                w.perform(Ok(CalendarAction::SetColor { calendar_id, slot }));
            }),
            Intent::ReorderCalendars { from, to } => self.mutate_workspace(|w| {
                let action = w.reorder_calendars(from as i32, to as i32);
                w.perform(action);
            }),
            Intent::DropWeekEvent {
                event,
                day,
                requested_start_minute,
            } => {
                let Some(item) = self
                    .week
                    .timed_events
                    .iter()
                    .find(|item| item.event.key() == event)
                    .cloned()
                else {
                    return false;
                };
                match plan_drop(&item, &self.week.days, day, requested_start_minute) {
                    DropOutcome::Move(action) => self.mutate_workspace(|w| w.perform(Ok(action))),
                    DropOutcome::OpenMoveEditor => self.mutate_workspace(|w| {
                        w.open_event(event);
                        w.open_editor(EditorAction::Move);
                    }),
                }
            }
            Intent::EditorSetTitle(v) => self.editor.set_title(v),
            Intent::EditorSetLocation(v) => self.editor.set_location(v),
            Intent::EditorSetDescription(v) => self.editor.set_description(v),
            Intent::EditorSetAllDay(v) => self.editor.set_all_day(v),
            Intent::EditorSetStartDate(v) => self.editor.set_start_date(v),
            Intent::EditorSetStartTime(v) => self.editor.set_start_time(v),
            Intent::EditorSetEndDate(v) => self.editor.set_end_date(v),
            Intent::EditorSetEndTime(v) => self.editor.set_end_time(v),
            Intent::EditorPickCalendar(idx) => {
                self.editor.pick_calendar(idx, &self.sidebar.calendars)
            }
            Intent::EditorPickTimeSlot(idx) => self.editor.pick_time_slot(idx),
            Intent::EditorSetScope(scope) => self.editor.set_scope(scope),
            Intent::EditorTogglePopover(which) => {
                self.editor.toggle_popover(which, &self.sidebar.calendars)
            }
            Intent::EditorClosePopover => self.editor.close_popover(),
            Intent::EditorMovePopoverHighlight(delta) => self
                .editor
                .move_popover_highlight(delta, self.sidebar.calendars.len()),
            Intent::EditorSetPopoverHighlight(idx) => self.editor.set_popover_highlight(idx),
            Intent::EditorConfirmPopover => self.editor.confirm_popover(&self.sidebar.calendars),
            Intent::EditorSave => {
                let Some(action) = self.editor.attempt_save(&self.workspace) else {
                    return true;
                };
                self.mutate_workspace(|w| w.perform(action))
            }
            Intent::ApplyRequest(request) => self.mutate_workspace(|w| apply_request(w, request)),
        }
    }

    fn mutate_workspace(&mut self, change: impl FnOnce(&mut Workspace)) -> bool {
        let before = Snapshot::of(&self.workspace);
        change(&mut self.workspace);
        let changed = Changed::between(&before, &Snapshot::of(&self.workspace));
        if changed.any() {
            self.refresh(changed);
            true
        } else {
            false
        }
    }

    fn refresh(&mut self, changed: Changed) {
        let colors = CalendarColors::new(&self.palette, self.workspace.calendars());
        let needs_events =
            changed.event_data() || changed.period || changed.week || changed.selection;
        let events: Vec<EventItem> = if needs_events {
            self.workspace
                .events()
                .iter()
                .map(|occurrence| present::event(occurrence, &colors))
                .collect()
        } else {
            Vec::new()
        };

        let state = self.workspace.state();
        let selected = state.selected_date;

        if changed.calendars {
            self.sidebar.calendars = present::calendars(self.workspace.calendars(), &colors);
        }

        if changed.event_data() || changed.period {
            self.header.view = state.view;
            self.header.today = state.today;
            if state.view == ViewMode::Month {
                let period = state.period();
                let occurrences = self.workspace.events();
                let layout =
                    month::layout(period.first, period.days().count(), &events, occurrences);
                self.month.cells = present::day_cells(
                    period,
                    |date| date.month() == selected.month(),
                    state.today,
                    selected,
                    &layout.overflow,
                );
                self.month.items = layout.items;
            } else {
                self.month.cells.clear();
                self.month.items.clear();
            }
        } else if changed.selection {
            for cell in &mut self.month.cells {
                cell.is_selected = cell.date == selected;
            }
        }

        if changed.event_data() || changed.week {
            let occurrences = self.workspace.events();
            let week_period = period::visible_period(selected, ViewMode::Week);
            let all_day_bars = week::all_day_bars(week_period.first, &events, occurrences);
            self.week.days = present::day_cells(week_period, |_| true, state.today, selected, &[]);
            self.week.timed_events = week::timed_events(week_period.first, &events, occurrences);
            self.week.all_day_lanes = week::lane_count(&all_day_bars);
            self.week.all_day_bars = all_day_bars;
        } else if changed.selection {
            for cell in &mut self.week.days {
                cell.is_selected = cell.date == selected;
            }
        }

        if changed.event_data() || changed.selection {
            self.sidebar.agenda = present::events_on(selected, &events, self.workspace.events());
        }

        if changed.selection {
            self.sidebar.selected_date_label = period::day_label(selected);
            self.header.title = period::title(selected);
        }

        if changed.event_data() || changed.panel {
            let prev_key = self.sidebar.selected_event.as_ref().map(EventItem::key);
            let next_event = self
                .workspace
                .selected_event()
                .map(|event| present::event(event, &colors));
            let next_key = next_event.as_ref().map(EventItem::key);
            if prev_key != next_key || self.sidebar.panel != state.panel {
                self.sidebar.confirming_delete = false;
                self.sidebar.delete_scope = Some(RecurrenceScope::All);
            }
            self.sidebar.panel = state.panel;
            self.sidebar.selected_event = next_event;
        }

        if changed.editor_session {
            self.editor.load(&self.workspace, &colors);
        }

        if changed.details {
            self.sidebar.details = present::details(self.workspace.details());
            if state.panel == PanelMode::Edit {
                self.editor.sync_details_if_unedited(&self.sidebar.details);
            }
        }

        if changed.status {
            self.header.status = self.workspace.status().to_owned();
            self.header.error = self.workspace.error().to_owned();
        }
    }
}

fn apply_request(workspace: &mut Workspace, request: Request) {
    let (date, editor) = match request {
        Request::Show { date } => (date, None),
        Request::NewEvent { date } => (date, Some(EditorAction::New)),
    };
    if let Some(date) = date {
        workspace.navigate(|state| state.select_date(date));
    }
    if let Some(editor) = editor {
        workspace.open_editor(editor);
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::{bench::BenchBackend, draft::DraftField};

    const TODAY: Date = date(2026, 12, 17);
    const CHRISTMAS: Date = date(2026, 12, 24);

    fn bench_vm(events: usize, view: ViewMode) -> CalendarViewModel {
        let state = WorkspaceState::new(TODAY, TODAY, view);
        let workspace = Workspace::new(Box::new(BenchBackend::new(events)), state);
        CalendarViewModel::new(workspace, Palette::default())
    }

    #[test]
    fn show_and_new_event_requests_behave_consistently() {
        let mut vm = bench_vm(5, ViewMode::Month);
        vm.dispatch(Intent::OpenEditor(EditorAction::New));
        vm.dispatch(Intent::ApplyRequest(Request::Show {
            date: Some(CHRISTMAS),
        }));
        assert_eq!(vm.selected_date(), CHRISTMAS);
        assert_eq!(vm.sidebar().panel, PanelMode::Agenda);

        vm.dispatch(Intent::OpenEditor(EditorAction::New));
        vm.dispatch(Intent::ApplyRequest(Request::Show { date: None }));
        assert_eq!(vm.sidebar().panel, PanelMode::Edit);

        vm.dispatch(Intent::ApplyRequest(Request::NewEvent {
            date: Some(TODAY),
        }));
        assert_eq!(vm.selected_date(), TODAY);
        assert_eq!(vm.sidebar().panel, PanelMode::Edit);
        assert_eq!(vm.editor().action, EditorAction::New);
    }

    #[test]
    fn new_event_validation_flags_missing_title_and_keeps_editor_open() {
        let mut vm = bench_vm(20, ViewMode::Month);
        vm.dispatch(Intent::OpenEditor(EditorAction::New));
        assert_eq!(vm.editor().relative_start_day(TODAY), "Today");
        assert_eq!(vm.editor().duration_hint().as_deref(), Some("1 h"));

        vm.dispatch(Intent::EditorSave);
        assert_eq!(vm.sidebar().panel, PanelMode::Edit);
        assert_eq!(vm.editor().validation_error, "Add a title");
        assert_eq!(vm.editor().flagged_field, Some(DraftField::Title));
    }

    #[test]
    fn start_date_and_late_start_time_carry_end_date_and_time() {
        let mut vm = bench_vm(20, ViewMode::Month);
        vm.dispatch(Intent::OpenEditor(EditorAction::New));
        vm.dispatch(Intent::EditorSetStartDate("2026-12-19".into()));
        assert_eq!(vm.editor().draft.end_date, "2026-12-19");
        assert_eq!(vm.editor().draft.end_time, "10:00");

        vm.dispatch(Intent::EditorSetStartTime("23:30".into()));
        assert_eq!(vm.editor().draft.end_date, "2026-12-20");
        assert_eq!(vm.editor().draft.end_time, "00:30");
    }

    #[test]
    fn opening_and_saving_an_event_reaches_backend_and_cancel_returns_to_details() {
        let mut vm = bench_vm(20, ViewMode::Month);
        let key = vm
            .month()
            .items
            .iter()
            .find(|item| item.event.title == "Event 16")
            .expect("Event 16 chip")
            .event
            .key();
        vm.dispatch(Intent::OpenEvent(key));
        assert_eq!(vm.sidebar().panel, PanelMode::Detail);

        vm.dispatch(Intent::OpenEditor(EditorAction::Edit));
        assert_eq!(vm.editor().draft.title, "Event 16");
        vm.dispatch(Intent::EditorSave);
        assert_eq!(vm.header().error, "Bench mode is read-only");

        vm.dispatch(Intent::LeaveEditor);
        assert_eq!(vm.sidebar().panel, PanelMode::Detail);
    }

    #[test]
    fn switching_to_move_for_a_second_event_refreshes_editor_calendar() {
        let mut vm = bench_vm(20, ViewMode::Week);
        let first = vm.week().timed_events[0].event.clone();
        let second = vm
            .week()
            .timed_events
            .iter()
            .find(|e| e.event.calendar_id != first.calendar_id)
            .expect("second calendar event")
            .event
            .clone();

        for event in [first, second] {
            vm.dispatch(Intent::OpenEvent(event.key()));
            vm.dispatch(Intent::OpenEditor(EditorAction::Move));
            assert_eq!(vm.editor().action, EditorAction::Move);
            assert_eq!(
                vm.editor().calendar_name,
                event.calendar_id.replace("bench-", "Bench ")
            );
        }
    }
}
