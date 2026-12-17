//! Renders controller state into the `Workspace` global, one section per input.
//!
//! Every list property is backed by one long-lived `VecModel`, attached once and updated
//! in place, so repeaters keep their delegates (and focus) across updates.

use std::rc::Rc;

use slint::{Model, ModelRc, VecModel};

use crate::{
    CalendarUi, DayCellUi, EditorAction, EditorInitUi, EventDraftUi, EventUi, SpanItemUi, ViewMode,
    WeekEventUi, Workspace as WorkspaceGlobal,
    changes::Changed,
    draft::EventDraft,
    month, period,
    presenter::{self, CalendarColors},
    theme::Palette,
    week,
    workspace::Workspace,
};

#[derive(Default)]
pub struct Renderer {
    calendars: Rc<VecModel<CalendarUi>>,
    month_cells: Rc<VecModel<DayCellUi>>,
    month_items: Rc<VecModel<SpanItemUi>>,
    week_days: Rc<VecModel<DayCellUi>>,
    week_events: Rc<VecModel<WeekEventUi>>,
    week_all_day: Rc<VecModel<SpanItemUi>>,
    agenda: Rc<VecModel<EventUi>>,
}

/// Inputs shared by the sections rendered in one pass.
struct Frame<'a> {
    workspace: &'a Workspace,
    colors: CalendarColors<'a>,
    /// UI form of `workspace.events()`, index for index; empty when no section needs it.
    events: Vec<EventUi>,
}

impl Renderer {
    pub fn attach(&self, global: &WorkspaceGlobal) {
        global.set_calendars(ModelRc::from(self.calendars.clone()));
        global.set_month_cells(ModelRc::from(self.month_cells.clone()));
        global.set_month_items(ModelRc::from(self.month_items.clone()));
        global.set_week_days(ModelRc::from(self.week_days.clone()));
        global.set_week_events(ModelRc::from(self.week_events.clone()));
        global.set_week_all_day(ModelRc::from(self.week_all_day.clone()));
        global.set_agenda_events(ModelRc::from(self.agenda.clone()));
    }

    pub fn render(
        &self,
        global: &WorkspaceGlobal,
        workspace: &Workspace,
        palette: &Palette,
        changed: Changed,
    ) {
        let frame = Frame::new(workspace, palette, changed);
        let selected = workspace.state().selected_date.to_string();
        if changed.calendars {
            self.render_calendars(&frame);
        }
        if changed.event_data() || changed.period {
            self.render_month(global, &frame);
        } else if changed.selection {
            mark_selected(&self.month_cells, &selected);
        }
        if changed.event_data() || changed.week {
            self.render_week(global, &frame);
        } else if changed.selection {
            mark_selected(&self.week_days, &selected);
        }
        if changed.event_data() || changed.selection {
            self.render_agenda(&frame);
        }
        if changed.selection {
            render_selected_date(global, workspace);
        }
        if changed.event_data() || changed.panel {
            render_panel(global, &frame);
        }
        if changed.editor_session {
            global.set_editor_init(editor_init(&frame));
        }
        if changed.details {
            global.set_event_details(presenter::details(workspace.details()));
        }
        if changed.status {
            global.set_status_text(workspace.status().into());
            global.set_error_text(workspace.error().into());
        }
    }

    fn render_calendars(&self, frame: &Frame) {
        let rows = presenter::calendars(frame.workspace.calendars(), &frame.colors);
        update_rows_in_place(&self.calendars, rows);
    }

    fn render_month(&self, global: &WorkspaceGlobal, frame: &Frame) {
        let state = frame.workspace.state();
        global.set_view_mode(state.view);
        global.set_today(state.today.to_string().into());
        if state.view != ViewMode::Month {
            self.month_cells.set_vec(Vec::new());
            self.month_items.set_vec(Vec::new());
            return;
        }
        let period = state.period();
        let occurrences = frame.workspace.events();
        let layout = month::layout(
            period.first,
            period.days().count(),
            &frame.events,
            occurrences,
        );
        let selected = state.selected_date;
        let in_month = |date: jiff::civil::Date| date.month() == selected.month();
        self.month_cells.set_vec(presenter::day_cells(
            period,
            in_month,
            state.today,
            selected,
            &layout.overflow,
        ));
        self.month_items.set_vec(layout.items);
    }

    fn render_week(&self, global: &WorkspaceGlobal, frame: &Frame) {
        let state = frame.workspace.state();
        let occurrences = frame.workspace.events();
        let week = period::visible_period(state.selected_date, ViewMode::Week);
        let all_day_bars = week::all_day_bars(week.first, &frame.events, occurrences);
        self.week_days.set_vec(presenter::day_cells(
            week,
            |_| true,
            state.today,
            state.selected_date,
            &[],
        ));
        self.week_events
            .set_vec(week::timed_events(week.first, &frame.events, occurrences));
        global.set_week_all_day_lanes(week::lane_count(&all_day_bars));
        self.week_all_day.set_vec(all_day_bars);
    }

    fn render_agenda(&self, frame: &Frame) {
        let selected = frame.workspace.state().selected_date;
        self.agenda.set_vec(presenter::events_on(
            selected,
            &frame.events,
            frame.workspace.events(),
        ));
    }
}

impl<'a> Frame<'a> {
    fn new(workspace: &'a Workspace, palette: &'a Palette, changed: Changed) -> Self {
        let colors = CalendarColors::new(palette, workspace.calendars());
        let needs_events =
            changed.event_data() || changed.period || changed.week || changed.selection;
        let events = if needs_events {
            workspace
                .events()
                .iter()
                .map(|occurrence| presenter::event(occurrence, &colors))
                .collect()
        } else {
            Vec::new()
        };
        Self {
            workspace,
            colors,
            events,
        }
    }
}

fn render_selected_date(global: &WorkspaceGlobal, workspace: &Workspace) {
    let selected = workspace.state().selected_date;
    global.set_selected_date(selected.to_string().into());
    global.set_selected_date_label(period::day_label(selected).into());
    global.set_title_text(period::title(selected).into());
}

fn render_panel(global: &WorkspaceGlobal, frame: &Frame) {
    let state = frame.workspace.state();
    global.set_panel_mode(state.panel);
    global.set_editor_action(state.editor);
    let selected_event = frame
        .workspace
        .selected_event()
        .map(|event| presenter::event(event, &frame.colors));
    global.set_has_selected_event(selected_event.is_some());
    global.set_selected_event(selected_event.unwrap_or_default());
}

/// Rewrites only the rows that differ, so unchanged rows keep their delegates.
fn update_rows_in_place<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    let kept = model.row_count().min(rows.len());
    for (index, row) in rows.iter().enumerate().take(kept) {
        if model.row_data(index).as_ref() != Some(row) {
            model.set_row_data(index, row.clone());
        }
    }
    while model.row_count() > rows.len() {
        model.remove(model.row_count() - 1);
    }
    rows.into_iter().skip(kept).for_each(|row| model.push(row));
}

fn mark_selected(cells: &VecModel<DayCellUi>, selected: &str) {
    for row in 0..cells.row_count() {
        let Some(cell) = cells.row_data(row) else {
            continue;
        };
        let is_selected = cell.date == selected;
        if cell.is_selected != is_selected {
            cells.set_row_data(
                row,
                DayCellUi {
                    is_selected,
                    ..cell
                },
            );
        }
    }
}

fn editor_init(frame: &Frame) -> EditorInitUi {
    let workspace = frame.workspace;
    let initial = workspace.initial_draft();
    let calendar_id = initial.draft.calendar_id.as_str();
    let listed = workspace
        .calendars()
        .iter()
        .position(|calendar| calendar.id == calendar_id);
    let calendar_name = listed
        .map(|index| workspace.calendars()[index].name.as_str())
        .or_else(|| {
            workspace
                .selected_event()
                .filter(|event| event.calendar_id == calendar_id)
                .map(|event| event.calendar_name.as_str())
        })
        .unwrap_or(calendar_id);
    let recurring = workspace.state().editor != EditorAction::New
        && workspace
            .selected_event()
            .is_some_and(|event| event.recurring);
    EditorInitUi {
        session: workspace.state().editor_session,
        calendar_name: calendar_name.into(),
        calendar_color: frame.colors.color(calendar_id),
        calendar_index: listed
            .and_then(|index| i32::try_from(index).ok())
            .unwrap_or(-1),
        draft: draft_ui(&initial.draft),
        duration_minutes: initial.duration_minutes,
        scope: if recurring {
            crate::RecurrenceScope::All
        } else {
            crate::RecurrenceScope::NotRecurring
        },
    }
}

fn draft_ui(draft: &EventDraft) -> EventDraftUi {
    let text = |value: &Option<String>| value.as_deref().unwrap_or_default().into();
    EventDraftUi {
        calendar_id: draft.calendar_id.as_str().into(),
        title: draft.title.as_str().into(),
        all_day: draft.all_day,
        start_date: draft.start_date.as_str().into(),
        start_time: draft.start_time.as_str().into(),
        end_date: draft.end_date.as_str().into(),
        end_time: draft.end_time.as_str().into(),
        description: text(&draft.description),
        location: text(&draft.location),
    }
}
