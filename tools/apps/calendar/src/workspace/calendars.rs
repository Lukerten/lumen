//! Calendar-list commands: flipping a calendar's visibility and reordering the sidebar.

use super::Workspace;
use crate::{
    actions::{ActionError, CalendarAction},
    model::CalendarEntry,
};

impl Workspace {
    pub fn toggle_calendar(&self, calendar_id: &str) -> Result<CalendarAction, ActionError> {
        let calendar = self.calendar(calendar_id)?;
        Ok(CalendarAction::SetVisibility {
            calendar_id: calendar.id.clone(),
            visible: !calendar.visible,
        })
    }

    /// Moves the calendar at sidebar position `from` to position `to`. Positions arrive as the
    /// UI's integers, so negative or out-of-range values are rejected here.
    pub fn reorder_calendars(&self, from: i32, to: i32) -> Result<CalendarAction, ActionError> {
        let mut ids: Vec<String> = self
            .calendars
            .iter()
            .map(|calendar| calendar.id.clone())
            .collect();
        let (Some(from), Some(to)) = (position(from, ids.len()), position(to, ids.len())) else {
            return Err(ActionError("Calendar position out of range".into()));
        };
        let moved = ids.remove(from);
        ids.insert(to, moved);
        Ok(CalendarAction::Reorder(ids))
    }

    fn calendar(&self, calendar_id: &str) -> Result<&CalendarEntry, ActionError> {
        self.calendars
            .iter()
            .find(|calendar| calendar.id == calendar_id)
            .ok_or_else(|| ActionError(format!("Calendar {calendar_id:?} not found")))
    }
}

fn position(value: i32, len: usize) -> Option<usize> {
    usize::try_from(value).ok().filter(|index| *index < len)
}
