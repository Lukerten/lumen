//! Workspace controller: owns navigation state and the data loaded for the
//! visible period, and turns user intents into backend calls.

mod calendars;
mod editor;

use crate::{
    EditorAction, ViewMode,
    actions::{ActionError, CalendarAction, EventRef},
    backend::CalendarBackend,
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
            .map(|event| event.when.first_day())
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

    fn fail(&mut self, error: ActionError) {
        eprintln!("calendar: {error}");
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
        eprintln!("calendar: warning: {warning}");
    }
}
#[cfg(test)]
mod tests;
