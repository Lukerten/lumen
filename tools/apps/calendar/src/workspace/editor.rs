//! Editor commands: the draft the editor opens with, the rules it is checked against, and
//! the command each save turns into.

use calendar::RecurrenceScope;

use super::{Workspace, event_ref, no_selection};
use crate::{
    EditorAction,
    actions::{ActionError, CalendarAction, EventEdit, EventValues},
    draft::{self, DraftRules, EventDraft, InitialDraft, validate},
    model::Occurrence,
};

impl Workspace {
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

    /// Deletes the selected event, a whole series when `scope` says so.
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
            original: self.current_values(selected)?,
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
    fn current_values(&self, event: &Occurrence) -> Result<EventValues, ActionError> {
        let details = self.details();
        let (start, end) =
            draft::stored_range(event.when).map_err(|error| ActionError(error.message().into()))?;
        Ok(EventValues {
            calendar_id: event.calendar_id.clone(),
            title: event.title.clone(),
            start,
            end,
            all_day: event.all_day(),
            description: details.and_then(|details| details.description.clone()),
            location: details.and_then(|details| details.location.clone()),
        })
    }
}
