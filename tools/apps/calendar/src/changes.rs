use crate::{
    ViewMode,
    model::EventDetails,
    period::{self, Period},
    state::WorkspaceState,
    workspace::Workspace,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    state: WorkspaceState,
    calendars_revision: u64,
    events_revision: u64,
    details: Option<EventDetails>,
    status: String,
    error: String,
}

impl Snapshot {
    pub fn of(workspace: &Workspace) -> Self {
        Self {
            state: workspace.state().clone(),
            calendars_revision: workspace.calendars_revision(),
            events_revision: workspace.events_revision(),
            details: workspace.details().cloned(),
            status: workspace.status().to_owned(),
            error: workspace.error().to_owned(),
        }
    }

    fn week(&self) -> Period {
        period::visible_period(self.state.selected_date, ViewMode::Week)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changed {
    pub calendars: bool,
    pub events: bool,
    pub period: bool,
    pub week: bool,
    pub selection: bool,
    pub panel: bool,
    pub editor_session: bool,
    pub details: bool,
    pub status: bool,
}

impl Changed {
    pub const ALL: Self = Self {
        calendars: true,
        events: true,
        period: true,
        week: true,
        selection: true,
        panel: true,
        editor_session: true,
        details: true,
        status: true,
    };

    pub fn between(before: &Snapshot, after: &Snapshot) -> Self {
        let (old, new) = (&before.state, &after.state);
        Self {
            calendars: before.calendars_revision != after.calendars_revision,
            events: before.events_revision != after.events_revision,
            period: old.view != new.view || old.period() != new.period(),
            week: before.week() != after.week(),
            selection: old.selected_date != new.selected_date,
            panel: old.panel != new.panel
                || old.editor != new.editor
                || old.selected_event != new.selected_event,
            editor_session: old.editor_session != new.editor_session,
            details: before.details != after.details,
            status: before.status != after.status || before.error != after.error,
        }
    }

    pub fn event_data(self) -> bool {
        self.calendars || self.events
    }
}
