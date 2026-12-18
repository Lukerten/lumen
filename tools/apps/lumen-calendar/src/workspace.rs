//! Workspace controller: owns navigation state and the data loaded for the
//! visible period, and turns user intents into backend calls.

use calendar::RecurrenceScope;
use jiff::civil::Date;

use crate::{
    EditorAction, ViewMode,
    actions::{ActionError, CalendarAction, EventEdit, EventRef, EventValues},
    backend::CalendarBackend,
    draft::{self, DraftRules, EventDraft, InitialDraft, validate},
    model::{CalendarEntry, EventDetails, EventKey, Occurrence},
    state::WorkspaceState,
};

pub struct Workspace {
    backend: Box<dyn CalendarBackend>,
    state: WorkspaceState,
    calendars: Vec<CalendarEntry>,
    events: Vec<Occurrence>,
    /// Bumped whenever a reload yields different calendars / events.
    calendars_revision: u64,
    events_revision: u64,
    /// Keyed by the event they were loaded for, so they never outlive its selection.
    details: Option<(EventKey, EventDetails)>,
    status: String,
    error: String,
}

impl Workspace {
    pub fn new(backend: Box<dyn CalendarBackend>, state: WorkspaceState) -> Self {
        let mut workspace = Self {
            backend,
            state,
            calendars: Vec::new(),
            events: Vec::new(),
            calendars_revision: 0,
            events_revision: 0,
            details: None,
            status: String::new(),
            error: String::new(),
        };
        workspace.reload();
        workspace
    }

    pub fn state(&self) -> &WorkspaceState {
        &self.state
    }

    pub fn calendars(&self) -> &[CalendarEntry] {
        &self.calendars
    }

    pub fn events(&self) -> &[Occurrence] {
        &self.events
    }

    pub fn calendars_revision(&self) -> u64 {
        self.calendars_revision
    }

    pub fn events_revision(&self) -> u64 {
        self.events_revision
    }

    pub fn details(&self) -> Option<&EventDetails> {
        let (key, details) = self.details.as_ref()?;
        (self.state.selected_event.as_ref() == Some(key)).then_some(details)
    }

    pub fn selected_event(&self) -> Option<&Occurrence> {
        let key = self.state.selected_event.as_ref()?;
        self.events.iter().find(|event| event.is_same_event(key))
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn error(&self) -> &str {
        &self.error
    }

    /// Applies a pure state transition and reloads if the visible period changed.
    pub fn navigate(&mut self, transition: impl FnOnce(WorkspaceState) -> WorkspaceState) {
        let before = self.state.period();
        self.state = transition(self.state.clone());
        if self.state.selected_event.is_none() {
            self.details = None;
        }
        if self.state.period() != before {
            self.reload_events();
        }
    }

    pub fn set_view(&mut self, view: ViewMode) {
        self.navigate(|state| state.set_view(view));
    }

    pub fn open_editor(&mut self, action: EditorAction) {
        self.navigate(|state| state.open_editor(action));
    }

    pub fn open_event(&mut self, key: EventKey) {
        let Some(date) = self
            .events
            .iter()
            .find(|event| event.is_same_event(&key))
            .and_then(Occurrence::start_date)
        else {
            return self.fail(ActionError("That event is no longer loaded".into()));
        };
        self.details = None;
        let loaded = self.backend.details(&key.calendar_id, &key.uid);
        self.navigate(|state| state.open_event(key.clone(), date));
        match loaded {
            Ok(details) => self.details = details.map(|details| (key, details)),
            Err(error) => self.fail(error),
        }
    }

    /// The draft the editor opens with for the current editor action.
    pub fn initial_draft(&self) -> InitialDraft {
        match (self.state.editor, self.selected_event()) {
            (EditorAction::Edit | EditorAction::Move, Some(event)) => {
                draft::event_draft(event, self.details())
            }
            _ => {
                let calendar_id = self
                    .calendars
                    .first()
                    .map_or("", |calendar| calendar.id.as_str());
                draft::blank_draft(self.state.selected_date, calendar_id)
            }
        }
    }

    /// The rules the editor's draft is checked against for the current editor action.
    pub fn draft_rules(&self, scope: Option<RecurrenceScope>) -> DraftRules {
        let requires_title = self.state.editor != EditorAction::Move;
        let series_calendar = match self.state.editor {
            EditorAction::New => None,
            EditorAction::Edit | EditorAction::Move => self
                .selected_event()
                .and_then(|event| event.recurring.then(|| event.calendar_id.clone())),
        };
        DraftRules {
            requires_title,
            series_calendar,
            scope,
        }
    }

    /// Validates the editor values into the command for the current editor action.
    pub fn save_draft(
        &self,
        draft: &EventDraft,
        scope: Option<RecurrenceScope>,
    ) -> Result<CalendarAction, ActionError> {
        match self.state.editor {
            EditorAction::New => self.create_event(draft),
            EditorAction::Edit => self.edit_selected(draft, scope),
            EditorAction::Move => self.move_selected(draft, scope),
        }
    }

    fn create_event(&self, draft: &EventDraft) -> Result<CalendarAction, ActionError> {
        Ok(CalendarAction::Create(validate(
            draft,
            &self.draft_rules(None),
        )?))
    }

    fn edit_selected(
        &self,
        draft: &EventDraft,
        scope: Option<RecurrenceScope>,
    ) -> Result<CalendarAction, ActionError> {
        let selected = self.selected_event().ok_or_else(no_selection)?;
        let event = event_ref(selected);
        let changes = validate(draft, &self.draft_rules(scope))?;
        Ok(CalendarAction::Edit(Box::new(EventEdit {
            original: self.current_values(selected),
            event,
            changes,
            scope,
        })))
    }

    fn move_selected(
        &self,
        draft: &EventDraft,
        scope: Option<RecurrenceScope>,
    ) -> Result<CalendarAction, ActionError> {
        let event = event_ref(self.selected_event().ok_or_else(no_selection)?);
        let values = validate(draft, &self.draft_rules(scope))?;
        Ok(CalendarAction::Move {
            event,
            target_calendar_id: values.calendar_id,
            start: values.start,
            end: values.end,
            scope,
        })
    }

    pub fn delete_selected(
        &self,
        scope: Option<RecurrenceScope>,
    ) -> Result<CalendarAction, ActionError> {
        let event = self.selected_event().ok_or_else(no_selection)?;
        Ok(CalendarAction::Delete {
            event: event_ref(event),
            scope,
        })
    }

    pub fn toggle_calendar(&self, calendar_id: &str) -> Result<CalendarAction, ActionError> {
        let calendar = self.calendar(calendar_id)?;
        Ok(CalendarAction::SetVisibility {
            calendar_id: calendar.id.clone(),
            visible: !calendar.visible,
        })
    }

    pub fn reorder_calendars(&self, from: usize, to: usize) -> Result<CalendarAction, ActionError> {
        let mut ids: Vec<String> = self
            .calendars
            .iter()
            .map(|calendar| calendar.id.clone())
            .collect();
        if from >= ids.len() || to >= ids.len() {
            return Err(ActionError("Calendar position out of range".into()));
        }
        let moved = ids.remove(from);
        ids.insert(to, moved);
        Ok(CalendarAction::Reorder(ids))
    }

    /// Runs a command; on success returns to the agenda and reloads.
    pub fn perform(&mut self, action: Result<CalendarAction, ActionError>) {
        let success = success_message(action.as_ref().ok());
        match action.and_then(|action| self.backend.apply(action)) {
            Ok(()) => {
                self.navigate(WorkspaceState::close_panel);
                self.reload();
                self.status = success.into();
            }
            Err(error) => self.fail(error),
        }
    }

    fn reload(&mut self) {
        self.error.clear();
        self.status.clear();
        match self.backend.calendars() {
            Ok(loaded) => {
                log_warnings(&loaded.warnings);
                if loaded.value != self.calendars {
                    self.calendars = loaded.value;
                    self.calendars_revision += 1;
                }
            }
            Err(error) => self.fail(error),
        }
        self.reload_events();
    }

    fn reload_events(&mut self) {
        let visible: Vec<String> = self
            .calendars
            .iter()
            .filter(|calendar| calendar.visible)
            .map(|calendar| calendar.id.clone())
            .collect();
        match self.backend.events(self.state.period(), &visible) {
            Ok(loaded) => {
                log_warnings(&loaded.warnings);
                if loaded.value != self.events {
                    self.events = loaded.value;
                    self.events_revision += 1;
                }
            }
            Err(error) => self.fail(error),
        }
    }

    fn calendar(&self, calendar_id: &str) -> Result<&CalendarEntry, ActionError> {
        self.calendars
            .iter()
            .find(|calendar| calendar.id == calendar_id)
            .ok_or_else(|| ActionError(format!("Calendar {calendar_id:?} not found")))
    }

    fn current_values(&self, event: &Occurrence) -> EventValues {
        let details = self.details();
        EventValues {
            calendar_id: event.calendar_id.clone(),
            title: event.title.clone(),
            start: event.local_start.clone(),
            end: event.local_end.clone(),
            all_day: event.all_day,
            description: details.and_then(|details| details.description.clone()),
            location: details.and_then(|details| details.location.clone()),
        }
    }

    fn fail(&mut self, error: ActionError) {
        eprintln!("lumen-calendar: {error}");
        self.status.clear();
        self.error = error.0;
    }
}

fn event_ref(event: &Occurrence) -> EventRef {
    EventRef {
        calendar_id: event.calendar_id.clone(),
        uid: event.uid.clone(),
        recurring: event.recurring,
        recurrence_id: event.recurrence_id.clone(),
    }
}

/// Parses a "YYYY-MM-DD" date coming from the UI.
pub fn parse_date(value: &str) -> Result<Date, ActionError> {
    value
        .parse()
        .map_err(|_| ActionError(format!("Invalid date {value:?}")))
}

fn no_selection() -> ActionError {
    ActionError("No event is selected".into())
}

fn success_message(action: Option<&CalendarAction>) -> &'static str {
    match action {
        Some(CalendarAction::Create(_)) => "Event created",
        Some(CalendarAction::Edit(_)) => "Event updated",
        Some(CalendarAction::Move { .. }) => "Event moved",
        Some(CalendarAction::Delete { .. }) => "Event deleted",
        _ => "",
    }
}

fn log_warnings(warnings: &[String]) {
    for warning in warnings {
        eprintln!("lumen-calendar: warning: {warning}");
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use jiff::civil::date;

    use super::*;
    use crate::{
        PanelMode,
        backend::Loaded,
        changes::{Changed, Snapshot},
        period::Period,
    };

    const UNREADABLE_UID: &str = "review";

    #[derive(Default)]
    struct Calls {
        loaded_periods: Vec<Period>,
        applied: Vec<CalendarAction>,
    }

    struct FakeBackend {
        calls: Rc<RefCell<Calls>>,
        fail_writes: bool,
        calendars: RefCell<Vec<CalendarEntry>>,
        events: RefCell<Vec<Occurrence>>,
    }

    impl FakeBackend {
        fn new(calls: Rc<RefCell<Calls>>, fail_writes: bool) -> Self {
            let calendar = |id: &str, visible| CalendarEntry {
                id: id.into(),
                name: id.into(),
                visible,
                color_slot: None,
            };
            let event = |uid: &str, title: &str, start: &str, end: &str| Occurrence {
                calendar_id: "work".into(),
                calendar_name: "Work".into(),
                uid: uid.into(),
                title: title.into(),
                all_day: false,
                recurring: false,
                recurrence_id: None,
                local_start: start.into(),
                local_end: end.into(),
            };
            Self {
                calls,
                fail_writes,
                calendars: RefCell::new(vec![calendar("work", true), calendar("home", false)]),
                events: RefCell::new(vec![
                    event(
                        "standup",
                        "Standup",
                        "2026-12-18T09:00:00",
                        "2026-12-18T09:15:00",
                    ),
                    event(
                        "review",
                        "Review",
                        "2026-12-18T14:00:00",
                        "2026-12-18T15:00:00",
                    ),
                ]),
            }
        }
    }

    impl CalendarBackend for FakeBackend {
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
            self.calls.borrow_mut().loaded_periods.push(period);
            let value = self
                .events
                .borrow()
                .iter()
                .filter(|event| ids.contains(&event.calendar_id))
                .cloned()
                .collect();
            Ok(Loaded {
                value,
                warnings: Vec::new(),
            })
        }

        fn details(
            &self,
            _calendar_id: &str,
            uid: &str,
        ) -> Result<Option<EventDetails>, ActionError> {
            if uid == UNREADABLE_UID {
                return Err(ActionError("unreadable event".into()));
            }
            Ok(Some(EventDetails {
                location: Some("Room 1".into()),
                ..EventDetails::default()
            }))
        }

        fn apply(&self, action: CalendarAction) -> Result<(), ActionError> {
            self.calls.borrow_mut().applied.push(action.clone());
            if self.fail_writes {
                return Err(ActionError("disk full".into()));
            }
            match action {
                CalendarAction::SetVisibility {
                    calendar_id,
                    visible,
                } => self
                    .calendars
                    .borrow_mut()
                    .iter_mut()
                    .filter(|calendar| calendar.id == calendar_id)
                    .for_each(|calendar| calendar.visible = visible),
                CalendarAction::Delete { event, .. } => self
                    .events
                    .borrow_mut()
                    .retain(|occurrence| occurrence.uid != event.uid),
                _ => {}
            }
            Ok(())
        }
    }

    fn workspace(fail_writes: bool) -> (Workspace, Rc<RefCell<Calls>>) {
        let calls = Rc::new(RefCell::new(Calls::default()));
        let backend = FakeBackend::new(calls.clone(), fail_writes);
        let state = WorkspaceState::new(date(2026, 12, 17), date(2026, 12, 17), ViewMode::Month);
        (Workspace::new(Box::new(backend), state), calls)
    }

    fn standup() -> EventKey {
        EventKey {
            calendar_id: "work".into(),
            uid: "standup".into(),
            local_start: "2026-12-18T09:00:00".into(),
        }
    }

    #[test]
    fn reloads_only_when_the_visible_period_changes() {
        let (mut workspace, calls) = workspace(false);
        workspace.navigate(|state| state.select_date(date(2026, 12, 3)));
        assert_eq!(calls.borrow().loaded_periods.len(), 1);
        workspace.navigate(|state| state.page(1));
        assert_eq!(calls.borrow().loaded_periods.len(), 2);
    }

    #[test]
    fn opening_an_event_loads_its_details() {
        let (mut workspace, _) = workspace(false);
        workspace.open_event(standup());
        assert_eq!(workspace.state().panel, PanelMode::Detail);
        assert_eq!(workspace.state().selected_date, date(2026, 12, 18));
        assert_eq!(
            workspace
                .details()
                .and_then(|details| details.location.as_deref()),
            Some("Room 1")
        );
    }

    #[test]
    fn failing_to_load_details_never_shows_the_previous_events_details() {
        let (mut workspace, _) = workspace(false);
        workspace.open_event(standup());
        workspace.open_event(EventKey {
            uid: UNREADABLE_UID.into(),
            local_start: "2026-12-18T14:00:00".into(),
            ..standup()
        });
        assert_eq!(workspace.error(), "unreadable event");
        assert_eq!(workspace.details(), None);
        workspace.open_editor(EditorAction::Edit);
        let draft = workspace.initial_draft().draft;
        assert_eq!((draft.title.as_str(), draft.location), ("Review", None));
    }

    #[test]
    fn successful_mutation_returns_to_agenda_and_reloads() {
        let (mut workspace, calls) = workspace(false);
        workspace.open_event(standup());
        let action = workspace.delete_selected(None);
        workspace.perform(action);
        assert_eq!(workspace.state().panel, PanelMode::Agenda);
        assert_eq!(workspace.status(), "Event deleted");
        assert_eq!(calls.borrow().loaded_periods.len(), 2);
    }

    #[test]
    fn failed_mutation_keeps_the_panel_and_reports_the_error() {
        let (mut workspace, _) = workspace(true);
        workspace.open_event(standup());
        let action = workspace.delete_selected(None);
        workspace.perform(action);
        assert_eq!(workspace.state().panel, PanelMode::Detail);
        assert_eq!(workspace.error(), "disk full");
    }

    #[test]
    fn editing_opens_with_the_selected_event_split_into_fields() {
        let (mut workspace, _) = workspace(false);
        workspace.open_event(standup());
        workspace.open_editor(EditorAction::Edit);
        let initial = workspace.initial_draft();
        let expected = EventDraft {
            calendar_id: "work".into(),
            title: "Standup".into(),
            start_date: "2026-12-18".into(),
            start_time: "09:00".into(),
            end_date: "2026-12-18".into(),
            end_time: "09:15".into(),
            location: Some("Room 1".into()),
            ..EventDraft::default()
        };
        assert_eq!(initial.draft, expected);
        assert_eq!(initial.duration_minutes, 15);
    }

    #[test]
    fn new_events_open_on_the_selected_date_in_the_first_calendar() {
        let (mut workspace, _) = workspace(false);
        workspace.open_editor(EditorAction::New);
        let draft = workspace.initial_draft().draft;
        assert_eq!(
            (draft.calendar_id.as_str(), draft.start_date.as_str()),
            ("work", "2026-12-17")
        );
    }

    #[test]
    fn saving_dispatches_by_the_editor_action() {
        let (mut workspace, _) = workspace(false);
        workspace.open_event(standup());
        workspace.open_editor(EditorAction::Move);
        let draft = EventDraft {
            title: String::new(),
            ..workspace.initial_draft().draft
        };
        assert!(!workspace.draft_rules(None).requires_title);
        assert!(matches!(
            workspace.save_draft(&draft, None),
            Ok(CalendarAction::Move { .. })
        ));
        workspace.open_editor(EditorAction::New);
        assert!(workspace.save_draft(&draft, None).is_err());
    }

    #[test]
    fn reopening_the_editor_starts_a_new_session_for_the_newly_selected_event() {
        let (mut workspace, _) = workspace(false);
        workspace.open_event(standup());
        workspace.open_editor(EditorAction::Move);
        let first = workspace.state().editor_session;
        workspace.open_event(EventKey {
            uid: "review".into(),
            local_start: "2026-12-18T14:00:00".into(),
            ..standup()
        });
        workspace.open_editor(EditorAction::Move);
        assert_ne!(workspace.state().editor_session, first);
        let draft = workspace.initial_draft().draft;
        assert_eq!(
            (draft.title.as_str(), draft.start_time.as_str()),
            ("Review", "14:00")
        );
    }

    #[test]
    fn toggling_flips_visibility_and_reorder_moves_ids() {
        let (workspace, _) = workspace(false);
        let toggle = workspace.toggle_calendar("home");
        assert_eq!(
            toggle,
            Ok(CalendarAction::SetVisibility {
                calendar_id: "home".into(),
                visible: true
            })
        );
        let reorder = workspace.reorder_calendars(1, 0);
        assert_eq!(
            reorder,
            Ok(CalendarAction::Reorder(vec!["home".into(), "work".into()]))
        );
    }

    fn changes(workspace: &mut Workspace, update: impl FnOnce(&mut Workspace)) -> Changed {
        let before = Snapshot::of(workspace);
        update(workspace);
        Changed::between(&before, &Snapshot::of(workspace))
    }

    #[test]
    fn toggling_a_calendar_changes_only_calendars_and_events() {
        let (mut workspace, _) = workspace(false);
        let changed = changes(&mut workspace, |workspace| {
            workspace.perform(workspace.toggle_calendar("work"))
        });
        assert_eq!(
            changed,
            Changed {
                calendars: true,
                events: true,
                ..Changed::default()
            }
        );
    }

    #[test]
    fn selecting_a_date_in_the_visible_month_keeps_the_month_grid() {
        let (mut workspace, _) = workspace(false);
        let same_week = changes(&mut workspace, |workspace| {
            workspace.navigate(|state| state.select_date(date(2026, 12, 18)))
        });
        assert_eq!(
            same_week,
            Changed {
                selection: true,
                ..Changed::default()
            }
        );
        let other_week = changes(&mut workspace, |workspace| {
            workspace.navigate(|state| state.select_date(date(2026, 12, 3)))
        });
        assert_eq!(
            other_week,
            Changed {
                selection: true,
                week: true,
                ..Changed::default()
            }
        );
    }

    #[test]
    fn paging_changes_the_period() {
        let (mut workspace, _) = workspace(false);
        let changed = changes(&mut workspace, |workspace| {
            workspace.navigate(|state| state.page(1))
        });
        assert!(changed.period && changed.week && changed.selection);
    }

    #[test]
    fn a_mutation_changes_events_and_returns_to_the_agenda() {
        let (mut workspace, _) = workspace(false);
        workspace.open_event(standup());
        let changed = changes(&mut workspace, |workspace| {
            workspace.perform(workspace.delete_selected(None))
        });
        let expected = Changed {
            events: true,
            panel: true,
            details: true,
            status: true,
            ..Changed::default()
        };
        assert_eq!(changed, expected);
    }

    #[test]
    fn only_opening_the_editor_starts_an_editor_session() {
        let (mut workspace, _) = workspace(false);
        let opened = changes(&mut workspace, |workspace| {
            workspace.open_editor(EditorAction::New)
        });
        assert!(opened.editor_session && opened.panel);
        let closed = changes(&mut workspace, |workspace| {
            workspace.navigate(WorkspaceState::close_panel)
        });
        assert!(!closed.editor_session && closed.panel);
    }
}
