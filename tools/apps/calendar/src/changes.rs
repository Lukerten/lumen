//! What a controller update changed, so the bridge re-renders only the affected sections.

use crate::{
    ViewMode,
    model::EventDetails,
    period::{self, Period},
    state::WorkspaceState,
    workspace::Workspace,
};

/// The controller values the rendered sections depend on, captured around an update.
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

/// Sections of the `Workspace` global whose inputs changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changed {
    /// Calendar list: names, visibility, order, colors.
    pub calendars: bool,
    /// Loaded occurrences of the visible period.
    pub events: bool,
    /// View mode or visible period: the month grid.
    pub period: bool,
    /// Week containing the selected date: the week grid.
    pub week: bool,
    /// Selected date: selected flags, agenda, labels.
    pub selection: bool,
    /// Panel mode, editor action or selected event.
    pub panel: bool,
    /// A new editor session started: the editor re-reads its initial values.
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

    /// Event presentation depends on the occurrences and on the calendar colors.
    pub fn event_data(self) -> bool {
        self.calendars || self.events
    }
}
