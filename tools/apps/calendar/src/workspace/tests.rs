use std::{cell::RefCell, rc::Rc};

use jiff::civil::date;

use super::*;
use crate::{
    backend::Loaded,
    changes::{Changed, Snapshot},
    draft::EventDraft,
    period::Period,
    types::PanelMode,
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
            color_slot: calendar::ACCENT_SLOTS[0].to_owned(),
        };
        let event = |uid: &str, title: &str, start: &str, end: &str| Occurrence {
            calendar_id: "work".into(),
            calendar_name: "Work".into(),
            uid: uid.into(),
            title: title.into(),
            recurring: false,
            recurrence_id: None,
            when: crate::disk::parse_when(false, start, end).expect("valid test occurrence"),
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

    fn details(&self, _calendar_id: &str, uid: &str) -> Result<Option<EventDetails>, ActionError> {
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
fn detail_revision_changes_only_when_the_loaded_details_change() {
    let (mut workspace, _) = workspace(false);
    workspace.open_event(standup());
    let loaded_revision = workspace.details_revision();

    workspace.open_event(standup());
    assert_eq!(workspace.details_revision(), loaded_revision);

    workspace.navigate(WorkspaceState::close_panel);
    assert_ne!(workspace.details_revision(), loaded_revision);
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
