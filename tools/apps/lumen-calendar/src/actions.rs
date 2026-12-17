//! Calendar mutations as commands, applied through the domain crate.
//! Mirrors how `calendarctl` drives the same functions (see apps/calendarctl/src/cli.rs).

use std::fmt;

use calendar::{
    CalendarPreferencePatch, EventDraft, EventPatch, RecurrenceScope, add_event, delete_event,
    edit_event, move_event, reorder_calendars, update_preferences,
};

use crate::{
    disk::CalendarPaths,
    draft::{DraftError, check_series_calendar},
};

const UID_DOMAIN: &str = "lumen";

/// A message suitable for showing to the user.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionError(pub String);

impl fmt::Display for ActionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl From<DraftError> for ActionError {
    fn from(error: DraftError) -> Self {
        Self(error.message().to_owned())
    }
}

fn failed<E: fmt::Display>(context: &str) -> impl Fn(E) -> ActionError + '_ {
    move |error| ActionError(format!("{context}: {error}"))
}

/// The occurrence a mutation targets.
#[derive(Clone, Debug, PartialEq)]
pub struct EventRef {
    pub calendar_id: String,
    pub uid: String,
    pub recurring: bool,
    pub recurrence_id: Option<String>,
}

impl EventRef {
    /// The calendar a recurring series lives in; `None` for single events.
    pub fn series_calendar(&self) -> Option<&str> {
        self.recurring.then_some(self.calendar_id.as_str())
    }
}

/// Full set of user-editable values of an event, validated by `draft::validate`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EventValues {
    pub calendar_id: String,
    pub title: String,
    pub start: String,
    pub end: String,
    pub all_day: bool,
    pub description: Option<String>,
    pub location: Option<String>,
}

/// Editor changes to an existing event; `original` is what the editor started from.
#[derive(Clone, Debug, PartialEq)]
pub struct EventEdit {
    pub event: EventRef,
    pub original: EventValues,
    pub changes: EventValues,
    pub scope: Option<RecurrenceScope>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CalendarAction {
    Create(EventValues),
    Edit(Box<EventEdit>),
    Move {
        event: EventRef,
        target_calendar_id: String,
        start: String,
        end: String,
        scope: Option<RecurrenceScope>,
    },
    Delete {
        event: EventRef,
        scope: Option<RecurrenceScope>,
    },
    SetVisibility {
        calendar_id: String,
        visible: bool,
    },
    SetColor {
        calendar_id: String,
        slot: String,
    },
    Reorder(Vec<String>),
}

pub fn apply(paths: &CalendarPaths, action: CalendarAction) -> Result<(), ActionError> {
    match action {
        CalendarAction::Create(values) => create(paths, &values),
        CalendarAction::Edit(request) => edit(paths, &request),
        CalendarAction::Move {
            event,
            target_calendar_id,
            start,
            end,
            scope,
        } => relocate(paths, &event, &target_calendar_id, &start, &end, scope),
        CalendarAction::Delete { event, scope } => delete(paths, &event, scope),
        CalendarAction::SetVisibility {
            calendar_id,
            visible,
        } => {
            let patch = CalendarPreferencePatch {
                visible: Some(visible),
                ..Default::default()
            };
            set_preferences(paths, &calendar_id, patch)
        }
        CalendarAction::SetColor { calendar_id, slot } => {
            let patch = CalendarPreferencePatch {
                color: Some(slot),
                ..Default::default()
            };
            set_preferences(paths, &calendar_id, patch)
        }
        CalendarAction::Reorder(ids) => reorder_calendars(&paths.root, &paths.config, &ids)
            .map_err(failed("Could not reorder calendars")),
    }
}

fn create(paths: &CalendarPaths, values: &EventValues) -> Result<(), ActionError> {
    let draft = EventDraft {
        uid: format!("{}@{UID_DOMAIN}", uuid::Uuid::new_v4()),
        summary: values.title.clone(),
        start: values.start.clone(),
        end: values.end.clone(),
        all_day: values.all_day,
        description: non_empty(&values.description),
        location: non_empty(&values.location),
        recurrence: None,
        reminders: None,
        no_reminder: false,
    };
    add_event(&paths.root, &values.calendar_id, &draft)
        .map(drop)
        .map_err(failed("Could not create event"))
}

fn edit(paths: &CalendarPaths, request: &EventEdit) -> Result<(), ActionError> {
    let EventEdit {
        event,
        original,
        changes,
        scope,
    } = request;
    let scope = *scope;
    check_series_calendar(event.series_calendar(), &changes.calendar_id, scope)?;
    let (recurrence_scope, recurrence_id) = resolve_scope(event, scope)?;
    if let Some(patch) = text_patch(original, changes) {
        edit_event(
            &paths.root,
            &event.calendar_id,
            &event.uid,
            recurrence_id,
            recurrence_scope,
            &patch,
        )
        .map_err(failed("Could not edit event"))?;
    }
    if !moves(original, changes) {
        return Ok(());
    }
    relocate(
        paths,
        event,
        &changes.calendar_id,
        &changes.start,
        &changes.end,
        scope,
    )
}

fn relocate(
    paths: &CalendarPaths,
    event: &EventRef,
    target_calendar_id: &str,
    start: &str,
    end: &str,
    scope: Option<RecurrenceScope>,
) -> Result<(), ActionError> {
    check_series_calendar(event.series_calendar(), target_calendar_id, scope)?;
    let (recurrence_scope, recurrence_id) = resolve_scope(event, scope)?;
    let target = (target_calendar_id != event.calendar_id).then_some(target_calendar_id);
    move_event(
        &paths.root,
        &event.calendar_id,
        target,
        &event.uid,
        recurrence_id,
        recurrence_scope,
        start,
        Some(end),
    )
    .map(drop)
    .map_err(failed("Could not move event"))
}

fn delete(
    paths: &CalendarPaths,
    event: &EventRef,
    scope: Option<RecurrenceScope>,
) -> Result<(), ActionError> {
    let (recurrence_scope, recurrence_id) = resolve_scope(event, scope)?;
    delete_event(
        &paths.root,
        &event.calendar_id,
        &event.uid,
        recurrence_id,
        recurrence_scope,
    )
    .map(drop)
    .map_err(failed("Could not delete event"))
}

fn set_preferences(
    paths: &CalendarPaths,
    calendar_id: &str,
    patch: CalendarPreferencePatch,
) -> Result<(), ActionError> {
    update_preferences(&paths.root, &paths.config, calendar_id, patch)
        .map_err(failed("Could not update calendar"))
}

/// Non-recurring events ignore the scope; recurring ones need one, and partial
/// scopes need the occurrence's recurrence id.
fn resolve_scope(
    event: &EventRef,
    scope: Option<RecurrenceScope>,
) -> Result<(Option<RecurrenceScope>, Option<&str>), ActionError> {
    if !event.recurring {
        return Ok((None, None));
    }
    match scope {
        None => Err(ActionError(
            "Choose whether to change all, upcoming, or this occurrence".into(),
        )),
        Some(RecurrenceScope::All) => Ok((Some(RecurrenceScope::All), None)),
        Some(partial) => {
            let id = event
                .recurrence_id
                .as_deref()
                .ok_or_else(|| ActionError("This occurrence has no recurrence id".into()))?;
            Ok((Some(partial), Some(id)))
        }
    }
}

fn text_patch(original: &EventValues, changes: &EventValues) -> Option<EventPatch> {
    let changed = |before: &Option<String>, after: &Option<String>| {
        let after = non_empty(after);
        (non_empty(before) != after).then_some(after)
    };
    let patch = EventPatch {
        summary: (original.title != changes.title).then(|| changes.title.clone()),
        description: changed(&original.description, &changes.description),
        location: changed(&original.location, &changes.location),
        ..EventPatch::default()
    };
    let empty = patch.summary.is_none() && patch.description.is_none() && patch.location.is_none();
    (!empty).then_some(patch)
}

fn moves(original: &EventValues, changes: &EventValues) -> bool {
    original.start != changes.start
        || original.end != changes.end
        || original.calendar_id != changes.calendar_id
}

fn non_empty(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series() -> EventRef {
        EventRef {
            calendar_id: "work".into(),
            uid: "u".into(),
            recurring: true,
            recurrence_id: Some("20261217T090000".into()),
        }
    }

    fn values() -> EventValues {
        EventValues {
            calendar_id: "work".into(),
            title: "Standup".into(),
            start: "2026-12-17T09:00:00".into(),
            end: "2026-12-17T09:15:00".into(),
            ..EventValues::default()
        }
    }

    #[test]
    fn single_events_ignore_scope() {
        let event = EventRef {
            recurring: false,
            ..series()
        };
        assert_eq!(
            resolve_scope(&event, Some(RecurrenceScope::Instance)),
            Ok((None, None))
        );
    }

    #[test]
    fn partial_scope_uses_the_recurrence_id() {
        let event = series();
        let resolved = resolve_scope(&event, Some(RecurrenceScope::Upcoming));
        assert_eq!(
            resolved,
            Ok((Some(RecurrenceScope::Upcoming), Some("20261217T090000")))
        );
    }

    #[test]
    fn recurring_events_require_a_scope() {
        assert!(resolve_scope(&series(), None).is_err());
    }

    #[test]
    fn series_cannot_move_partially_to_another_calendar() {
        let partial = check_series_calendar(
            series().series_calendar(),
            "home",
            Some(RecurrenceScope::Instance),
        );
        assert_eq!(partial, Err(DraftError::PartialSeriesCalendarChange));
        let whole = check_series_calendar(
            series().series_calendar(),
            "home",
            Some(RecurrenceScope::All),
        );
        assert!(whole.is_ok());
    }

    #[test]
    fn unchanged_text_produces_no_patch() {
        assert!(text_patch(&values(), &values()).is_none());
    }

    #[test]
    fn clearing_a_description_patches_it_to_none() {
        let original = EventValues {
            description: Some("notes".into()),
            ..values()
        };
        let patch = text_patch(&original, &values()).expect("patch");
        assert_eq!(patch.description, Some(None));
        assert_eq!(patch.summary, None);
    }

    #[test]
    fn time_or_calendar_changes_require_a_move() {
        assert!(!moves(&values(), &values()));
        assert!(moves(
            &values(),
            &EventValues {
                calendar_id: "home".into(),
                ..values()
            }
        ));
    }
}
