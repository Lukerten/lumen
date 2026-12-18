//! Navigation and panel state of the workspace; pure transitions, no I/O.

use jiff::civil::Date;

use crate::{
    EditorAction, PanelMode, ViewMode,
    model::EventKey,
    period::{self, Period},
};

#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceState {
    pub today: Date,
    pub selected_date: Date,
    pub view: ViewMode,
    pub panel: PanelMode,
    pub editor: EditorAction,
    pub selected_event: Option<EventKey>,
    /// Changes on every `open_editor`, so the UI re-reads the editor's initial values
    /// even when panel and action look unchanged.
    pub editor_session: i32,
}

impl WorkspaceState {
    pub fn new(today: Date, selected_date: Date, view: ViewMode) -> Self {
        Self {
            today,
            selected_date,
            view,
            panel: PanelMode::Agenda,
            editor: EditorAction::New,
            selected_event: None,
            editor_session: 0,
        }
    }

    pub fn period(&self) -> Period {
        period::visible_period(self.selected_date, self.view)
    }

    pub fn select_date(self, date: Date) -> Self {
        Self {
            selected_date: date,
            ..self.close_panel()
        }
    }

    pub fn go_today(self) -> Self {
        let today = self.today;
        self.select_date(today)
    }

    pub fn page(self, delta: i32) -> Self {
        let date = period::shift_selection(self.selected_date, self.view, delta);
        self.select_date(date)
    }

    pub fn set_view(self, view: ViewMode) -> Self {
        Self { view, ..self }
    }

    pub fn open_event(self, key: EventKey, date: Date) -> Self {
        Self {
            selected_event: Some(key),
            panel: PanelMode::Detail,
            ..self.select_date(date)
        }
    }

    pub fn open_editor(self, action: EditorAction) -> Self {
        let selected_event = match action {
            EditorAction::New => None,
            EditorAction::Edit | EditorAction::Move => self.selected_event.clone(),
        };
        Self {
            editor: action,
            panel: PanelMode::Edit,
            selected_event,
            editor_session: self.editor_session.wrapping_add(1),
            ..self
        }
    }

    pub fn close_panel(self) -> Self {
        Self {
            panel: PanelMode::Agenda,
            selected_event: None,
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn key() -> EventKey {
        EventKey {
            calendar_id: "c".into(),
            uid: "u".into(),
            local_start: "2026-12-20".into(),
        }
    }

    fn state() -> WorkspaceState {
        WorkspaceState::new(date(2026, 12, 17), date(2026, 12, 17), ViewMode::Month)
    }

    #[test]
    fn opening_an_event_selects_its_date_and_shows_details() {
        let next = state().open_event(key(), date(2026, 12, 20));
        assert_eq!(next.selected_date, date(2026, 12, 20));
        assert_eq!(next.panel, PanelMode::Detail);
        assert_eq!(next.selected_event, Some(key()));
    }

    #[test]
    fn new_event_editor_drops_the_selection() {
        let next = state()
            .open_event(key(), date(2026, 12, 20))
            .open_editor(EditorAction::New);
        assert_eq!(next.panel, PanelMode::Edit);
        assert_eq!(next.selected_event, None);
    }

    #[test]
    fn paging_returns_to_the_agenda() {
        let next = state().open_event(key(), date(2026, 12, 20)).page(1);
        assert_eq!(next.selected_date, date(2027, 1, 1));
        assert_eq!(next.panel, PanelMode::Agenda);
        assert_eq!(next.selected_event, None);
    }
}
