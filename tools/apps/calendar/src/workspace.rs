mod calendars;
mod editor;

use crate::{
    actions::{ActionError, CalendarAction, EventRef},
    backend::CalendarBackend,
    model::{CalendarEntry, EventDetails, EventKey, Occurrence},
    state::WorkspaceState,
    types::{EditorAction, ViewMode},
};

pub struct Workspace {
    backend: Box<dyn CalendarBackend>,
    state: WorkspaceState,
    calendars: Vec<CalendarEntry>,
    events: Vec<Occurrence>,
    calendars_revision: u64,
    events_revision: u64,
    details: Option<(EventKey, EventDetails)>,
    details_revision: u64,
    status: String,
    error: String,
    status_revision: u64,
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
            details_revision: 0,
            status: String::new(),
            error: String::new(),
            status_revision: 0,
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

    pub fn details_revision(&self) -> u64 {
        self.details_revision
    }

    pub fn status_revision(&self) -> u64 {
        self.status_revision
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

    pub fn navigate(&mut self, transition: impl FnOnce(WorkspaceState) -> WorkspaceState) {
        let before = self.state.period();
        self.state = transition(self.state.clone());
        if self.state.selected_event.is_none() {
            self.set_details(None);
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
        let loaded = self.backend.details(&key.calendar_id, &key.uid);
        self.navigate(|state| state.open_event(key.clone(), date));
        match loaded {
            Ok(details) => self.set_details(details.map(|details| (key, details))),
            Err(error) => {
                self.set_details(None);
                self.fail(error);
            }
        }
    }

    pub fn perform(&mut self, action: Result<CalendarAction, ActionError>) {
        let action = match action {
            Ok(action) => action,
            Err(error) => {
                self.fail(error);
                return;
            }
        };
        let success = success_message(Some(&action));
        match self.backend.apply(action) {
            Ok(()) => {
                self.navigate(WorkspaceState::close_panel);
                self.reload();
                if self.error.is_empty() {
                    self.set_status(success);
                }
            }
            Err(error) => self.fail(error),
        }
    }

    fn reload(&mut self) {
        self.set_error("");
        self.set_status("");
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
        self.set_status("");
        self.set_error(error.0);
    }

    fn set_details(&mut self, details: Option<(EventKey, EventDetails)>) {
        if self.details != details {
            self.details = details;
            self.details_revision = self.details_revision.wrapping_add(1);
        }
    }

    fn set_status(&mut self, status: impl Into<String>) {
        let status = status.into();
        if self.status != status {
            self.status = status;
            self.status_revision = self.status_revision.wrapping_add(1);
        }
    }

    fn set_error(&mut self, error: impl Into<String>) {
        let error = error.into();
        if self.error != error {
            self.error = error;
            self.status_revision = self.status_revision.wrapping_add(1);
        }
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
