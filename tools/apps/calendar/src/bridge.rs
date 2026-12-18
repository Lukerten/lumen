use std::{cell::RefCell, rc::Rc};

use calendar::RecurrenceScope;
use slint::{ComponentHandle, Weak};

use crate::{
    AppWindow, DateSegmentsUi, DraftField as DraftFieldUi, EditorAction, EventDraftUi, EventUi,
    TimeEdit as TimeEditUi, TimeSegmentsUi, TimeUpdateUi, ValidationUi,
    Workspace as WorkspaceGlobal,
    actions::{ActionError, CalendarAction, EventRef},
    changes::{Changed, Snapshot},
    draft::{self, DraftField, EventDraft},
    editor_dates,
    instance::Request,
    model::EventKey,
    presenter::{self, model},
    render::Renderer,
    state::WorkspaceState,
    theme::Palette,
    workspace::Workspace,
};

#[derive(Clone)]
pub struct Bridge {
    app: Weak<AppWindow>,
    workspace: Rc<RefCell<Workspace>>,
    palette: Rc<Palette>,
    renderer: Rc<Renderer>,
}

impl Bridge {
    pub fn new(app: &AppWindow, workspace: Workspace, palette: Palette) -> Self {
        Self {
            app: app.as_weak(),
            workspace: Rc::new(RefCell::new(workspace)),
            palette: Rc::new(palette),
            renderer: Rc::default(),
        }
    }

    pub fn connect(&self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let global = app.global::<WorkspaceGlobal>();
        self.connect_navigation(&global);
        self.connect_panels(&global);
        self.connect_event_mutations(&global);
        self.connect_calendar_mutations(&global);
        self.connect_editor_dates(&global);
        let bridge = self.clone();
        global.on_validate_draft(move |draft, scope| {
            validate_draft(
                &bridge.workspace.borrow(),
                &event_draft(&draft),
                recurrence_scope(scope),
            )
        });
        global.set_color_slots(model(presenter::color_slots(&self.palette)));
        self.renderer.attach(&global);
        self.render(Changed::ALL);
    }

    fn connect_navigation(&self, global: &WorkspaceGlobal) {
        let bridge = self.clone();
        global.on_select_date(move |date| {
            bridge.update(|workspace| match editor_dates::parse_date(&date) {
                Some(date) => workspace.navigate(|state| state.select_date(date)),
                None => workspace.perform(Err(ActionError(format!("Invalid date {date:?}")))),
            })
        });
        let bridge = self.clone();
        global.on_next_period(move || {
            bridge.update(|workspace| workspace.navigate(|state| state.page(1)))
        });
        let bridge = self.clone();
        global.on_previous_period(move || {
            bridge.update(|workspace| workspace.navigate(|state| state.page(-1)))
        });
        let bridge = self.clone();
        global.on_go_today(move || {
            bridge.update(|workspace| workspace.navigate(WorkspaceState::go_today))
        });
        let bridge = self.clone();
        global.on_set_view(move |view| bridge.update(|workspace| workspace.set_view(view)));
    }

    fn connect_panels(&self, global: &WorkspaceGlobal) {
        let bridge = self.clone();
        global.on_open_event(move |event| {
            bridge.update(|workspace| workspace.open_event(event_key(&event)))
        });
        let bridge = self.clone();
        global
            .on_open_editor(move |action| bridge.update(|workspace| workspace.open_editor(action)));
        let bridge = self.clone();
        global.on_close_panel(move || {
            bridge.update(|workspace| workspace.navigate(WorkspaceState::close_panel))
        });
    }

    fn connect_event_mutations(&self, global: &WorkspaceGlobal) {
        let bridge = self.clone();
        global.on_save_draft(move |draft, scope| {
            bridge.update(|workspace| {
                workspace
                    .perform(workspace.save_draft(&event_draft(&draft), recurrence_scope(scope)))
            })
        });
        let bridge = self.clone();
        global.on_move_event(move |event, target, start, end, scope| {
            bridge.update(|workspace| {
                workspace.perform(Ok(move_action(
                    &event,
                    &target,
                    &start,
                    &end,
                    recurrence_scope(scope),
                )))
            })
        });
        let bridge = self.clone();
        global.on_delete_event(move |scope| {
            bridge.update(|workspace| {
                workspace.perform(workspace.delete_selected(recurrence_scope(scope)))
            })
        });
    }

    fn connect_calendar_mutations(&self, global: &WorkspaceGlobal) {
        let bridge = self.clone();
        global.on_toggle_calendar(move |id| {
            bridge.update(|workspace| workspace.perform(workspace.toggle_calendar(&id)))
        });
        let bridge = self.clone();
        global.on_set_calendar_color(move |id, slot| {
            let action = CalendarAction::SetColor {
                calendar_id: id.into(),
                slot: slot.into(),
            };
            bridge.update(|workspace| workspace.perform(Ok(action)))
        });
        let bridge = self.clone();
        global.on_reorder_calendars(move |from, to| {
            bridge.update(|workspace| workspace.perform(workspace.reorder_calendars(from, to)))
        });
    }

    fn connect_editor_dates(&self, global: &WorkspaceGlobal) {
        global.on_update_time(
            |all_day, start_date, start_time, end_date, end_time, duration, edit| {
                let update = draft::update_time(
                    all_day,
                    &start_date,
                    &start_time,
                    &end_date,
                    &end_time,
                    duration,
                    match edit {
                        TimeEditUi::StartDate => draft::TimeEdit::StartDate,
                        TimeEditUi::StartTime => draft::TimeEdit::StartTime,
                        TimeEditUi::EndDate => draft::TimeEdit::EndDate,
                        TimeEditUi::EndTime => draft::TimeEdit::EndTime,
                        TimeEditUi::AllDay => draft::TimeEdit::AllDay,
                    },
                );
                TimeUpdateUi {
                    end_date: update.end.date.into(),
                    end_time: update.end.time.into(),
                    duration_minutes: update.duration_minutes,
                }
            },
        );
        global.on_span_minutes(|start_date, start_time, end_date, end_time| {
            draft::span_minutes(&start_date, &start_time, &end_date, &end_time)
        });
        global.on_is_valid_date(|date| editor_dates::is_valid_date(&date));
        global.on_date_segments(|date| {
            let segments = editor_dates::date_segments(&date);
            DateSegmentsUi {
                day: segments.day.into(),
                month: segments.month.into(),
                year: segments.year.into(),
            }
        });
        global.on_time_segments(|time| {
            let segments = editor_dates::time_segments(&time);
            TimeSegmentsUi {
                hour: segments.hour.into(),
                minute: segments.minute.into(),
            }
        });
        let bridge = self.clone();
        global.on_relative_day(move |date| {
            editor_dates::relative_day_label(&date, bridge.workspace.borrow().state().today).into()
        });
        global.on_minutes_of(|time| editor_dates::minutes_of(&time));
        global.on_time_of_minutes(|minutes| editor_dates::time_of_minutes(minutes).into());
        global.on_duration_label(|minutes| calendar::format_minutes(minutes.into()).into());
    }

    pub fn apply(&self, request: Request) {
        self.update(|workspace| apply_request(workspace, request));
    }

    fn update(&self, change: impl FnOnce(&mut Workspace)) {
        let changed = {
            let mut workspace = self.workspace.borrow_mut();
            let before = Snapshot::of(&workspace);
            change(&mut workspace);
            Changed::between(&before, &Snapshot::of(&workspace))
        };
        self.render(changed);
    }

    fn render(&self, changed: Changed) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let global = app.global::<WorkspaceGlobal>();
        self.renderer
            .render(&global, &self.workspace.borrow(), &self.palette, changed);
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

fn event_key(event: &EventUi) -> EventKey {
    EventKey {
        calendar_id: event.calendar_id.to_string(),
        uid: event.uid.to_string(),
        local_start: event.local_start.to_string(),
    }
}

fn event_draft(draft: &EventDraftUi) -> EventDraft {
    let optional = |text: &slint::SharedString| (!text.trim().is_empty()).then(|| text.to_string());
    EventDraft {
        calendar_id: draft.calendar_id.to_string(),
        title: draft.title.to_string(),
        all_day: draft.all_day,
        start_date: draft.start_date.to_string(),
        start_time: draft.start_time.to_string(),
        end_date: draft.end_date.to_string(),
        end_time: draft.end_time.to_string(),
        description: optional(&draft.description),
        location: optional(&draft.location),
    }
}

fn validate_draft(
    workspace: &Workspace,
    draft: &EventDraft,
    scope: Option<RecurrenceScope>,
) -> ValidationUi {
    let rules = workspace.draft_rules(scope);
    let end_time_invalid = draft::end_time_not_after_start(draft);
    match draft::validate(draft, &rules) {
        Ok(_) => ValidationUi {
            end_time_invalid,
            ..ValidationUi::default()
        },
        Err(error) => ValidationUi {
            message: error.message().into(),
            field: draft_field(error.field(draft)),
            end_time_invalid,
        },
    }
}

fn draft_field(field: DraftField) -> DraftFieldUi {
    match field {
        DraftField::Title => DraftFieldUi::Title,
        DraftField::Calendar => DraftFieldUi::Calendar,
        DraftField::StartDate => DraftFieldUi::StartDate,
        DraftField::StartTime => DraftFieldUi::StartTime,
        DraftField::EndTime => DraftFieldUi::EndTime,
        DraftField::EndDate => DraftFieldUi::EndDate,
        DraftField::Scope => DraftFieldUi::Scope,
    }
}

fn move_action(
    event: &EventUi,
    target: &str,
    start: &str,
    end: &str,
    scope: Option<RecurrenceScope>,
) -> CalendarAction {
    let event = EventRef {
        calendar_id: event.calendar_id.to_string(),
        uid: event.uid.to_string(),
        recurring: event.recurring,
        recurrence_id: (!event.recurrence_id.is_empty()).then(|| event.recurrence_id.to_string()),
    };
    CalendarAction::Move {
        event,
        target_calendar_id: target.to_owned(),
        start: start.to_owned(),
        end: end.to_owned(),
        scope,
    }
}

fn recurrence_scope(scope: crate::RecurrenceScope) -> Option<RecurrenceScope> {
    match scope {
        crate::RecurrenceScope::NotRecurring => None,
        crate::RecurrenceScope::All => Some(RecurrenceScope::All),
        crate::RecurrenceScope::Upcoming => Some(RecurrenceScope::Upcoming),
        crate::RecurrenceScope::Instance => Some(RecurrenceScope::Instance),
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::{Date, date};

    use super::*;
    use crate::{PanelMode, ViewMode, bench::BenchBackend};

    const TODAY: Date = date(2026, 12, 18);
    const CHRISTMAS: Date = date(2026, 12, 24);

    fn workspace() -> Workspace {
        let state = WorkspaceState::new(TODAY, TODAY, ViewMode::Month);
        Workspace::new(Box::new(BenchBackend::new(5)), state)
    }

    #[test]
    fn show_with_date_selects_it_in_the_agenda() {
        let mut workspace = workspace();
        workspace.open_editor(EditorAction::New);
        apply_request(
            &mut workspace,
            Request::Show {
                date: Some(CHRISTMAS),
            },
        );
        assert_eq!(workspace.state().selected_date, CHRISTMAS);
        assert_eq!(workspace.state().panel, PanelMode::Agenda);
    }

    #[test]
    fn show_without_date_keeps_the_current_view() {
        let mut workspace = workspace();
        workspace.open_editor(EditorAction::New);
        let before = workspace.state().clone();
        apply_request(&mut workspace, Request::Show { date: None });
        assert_eq!(workspace.state(), &before);
    }

    #[test]
    fn new_event_opens_the_editor_on_the_requested_date() {
        let mut workspace = workspace();
        apply_request(
            &mut workspace,
            Request::NewEvent {
                date: Some(CHRISTMAS),
            },
        );
        let state = workspace.state();
        assert_eq!(state.selected_date, CHRISTMAS);
        assert_eq!(state.panel, PanelMode::Edit);
        assert_eq!(state.editor, EditorAction::New);
    }

    #[test]
    fn new_event_without_date_uses_the_selected_date() {
        let mut workspace = workspace();
        apply_request(&mut workspace, Request::NewEvent { date: None });
        assert_eq!(workspace.state().selected_date, TODAY);
        assert_eq!(workspace.state().panel, PanelMode::Edit);
    }
}
