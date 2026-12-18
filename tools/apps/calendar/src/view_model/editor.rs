use calendar::RecurrenceScope;
use jiff::civil::Date;

use crate::{
    actions::{ActionError, CalendarAction},
    draft::{self, DraftField, EventDraft, TimeEdit},
    editor_dates::{self, MINUTES_PER_DAY},
    types::{CalendarRow, EditorAction, EditorPopover, EventDetailsView, Rgb},
    workspace::Workspace,
};

use super::present::CalendarColors;

pub const TIME_SLOT_MINUTES: i32 = 15;
const LAST_SLOT: i32 = MINUTES_PER_DAY - TIME_SLOT_MINUTES;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeSlotOption {
    pub minutes: i32,
    pub label: String,
    pub detail: String,
    pub selected: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorViewModel {
    pub session: i32,
    pub action: EditorAction,
    pub has_event: bool,
    pub recurring: bool,
    pub draft: EventDraft,
    pub calendar_name: String,
    pub calendar_color: Rgb,
    pub calendar_index: Option<usize>,
    pub duration_minutes: i32,
    pub scope: Option<RecurrenceScope>,
    pub details_edited: bool,
    pub validation_error: String,
    pub flagged_field: Option<DraftField>,
    pub end_time_invalid: bool,
    pub popover: EditorPopover,
    pub popover_highlight: usize,
    pub focus_request: Option<DraftField>,
    pub focus_request_rev: u64,
}

impl EditorViewModel {
    pub fn load(&mut self, workspace: &Workspace, colors: &CalendarColors) {
        let initial = workspace.initial_draft();
        let state = workspace.state();
        let calendar_id = initial.draft.calendar_id.as_str();
        let listed = workspace
            .calendars()
            .iter()
            .position(|calendar| calendar.id == calendar_id);
        let calendar_name = listed
            .map(|index| workspace.calendars()[index].name.as_str())
            .or_else(|| {
                workspace
                    .selected_event()
                    .filter(|event| event.calendar_id == calendar_id)
                    .map(|event| event.calendar_name.as_str())
            })
            .unwrap_or(calendar_id)
            .to_owned();
        let has_event = state.editor != EditorAction::New && workspace.selected_event().is_some();
        let recurring = has_event
            && workspace
                .selected_event()
                .is_some_and(|event| event.recurring);

        self.session = state.editor_session;
        self.action = state.editor;
        self.has_event = has_event;
        self.recurring = recurring;
        self.calendar_name = calendar_name;
        self.calendar_color = colors.color(calendar_id);
        self.calendar_index = listed;
        self.draft = initial.draft;
        self.duration_minutes = initial.duration_minutes;
        self.scope = recurring.then_some(RecurrenceScope::All);
        self.details_edited = false;
        self.popover = EditorPopover::None;
        self.popover_highlight = 0;
        self.clear_validation();
        self.refresh_end_time_invalid();
        if !has_event {
            self.request_focus(DraftField::Title);
        }
    }

    pub fn sync_details_if_unedited(&mut self, details: &EventDetailsView) -> bool {
        if !self.has_event || !details.loaded || self.details_edited {
            return false;
        }
        let location = non_empty(&details.location);
        let description = non_empty(&details.description);
        if self.draft.location == location && self.draft.description == description {
            return false;
        }
        self.draft.location = location;
        self.draft.description = description;
        true
    }

    pub fn is_moving(&self) -> bool {
        self.action == EditorAction::Move
    }

    pub fn primary_button_label(&self) -> &'static str {
        match self.action {
            EditorAction::New => "Create event",
            EditorAction::Move => "Move event",
            EditorAction::Edit => "Save",
        }
    }

    pub fn back_link_label(&self) -> &'static str {
        if self.has_event {
            "Event details"
        } else {
            "Agenda"
        }
    }

    pub fn total_minutes(&self) -> i32 {
        draft::span_minutes(
            &self.draft.start_date,
            &self.draft.start_time,
            &self.draft.end_date,
            &self.draft.end_time,
        )
    }

    pub fn duration_hint(&self) -> Option<String> {
        let total = self.total_minutes();
        (!self.draft.all_day && total > 0).then(|| calendar::format_minutes(total.into()))
    }

    pub fn relative_start_day(&self, today: Date) -> String {
        editor_dates::relative_day_label(&self.draft.start_date, today)
    }

    pub fn relative_end_day(&self, today: Date) -> String {
        editor_dates::relative_day_label(&self.draft.end_date, today)
    }

    pub fn scope_index(&self) -> usize {
        match self.scope {
            Some(RecurrenceScope::Upcoming) => 1,
            Some(RecurrenceScope::Instance) => 2,
            _ => 0,
        }
    }

    pub fn time_slots(&self, popover: EditorPopover) -> Vec<TimeSlotOption> {
        let (first_slot, slot_count, base) = self.slot_bounds(popover);
        let current = if popover == EditorPopover::EndTime {
            self.draft.end_time.as_str()
        } else {
            self.draft.start_time.as_str()
        };
        (0..slot_count)
            .map(|index| {
                let minutes = first_slot + (index as i32) * TIME_SLOT_MINUTES;
                let label = editor_dates::time_of_minutes(minutes);
                let detail = if popover == EditorPopover::EndTime {
                    format!("· {}", calendar::format_minutes((minutes - base).into()))
                } else {
                    String::new()
                };
                let selected = label == current;
                TimeSlotOption {
                    minutes,
                    label,
                    detail,
                    selected,
                }
            })
            .collect()
    }

    fn slot_bounds(&self, popover: EditorPopover) -> (i32, usize, i32) {
        let base = if self.draft.start_time.is_empty() {
            0
        } else {
            editor_dates::minutes_of(&self.draft.start_time)
        };
        if popover == EditorPopover::EndTime {
            let first = base + TIME_SLOT_MINUTES;
            let count = ((LAST_SLOT - base) / TIME_SLOT_MINUTES).max(0) as usize;
            (first, count, base)
        } else {
            (0, (MINUTES_PER_DAY / TIME_SLOT_MINUTES) as usize, 0)
        }
    }

    pub fn set_title(&mut self, value: String) -> bool {
        if self.draft.title == value && self.validation_error.is_empty() {
            return false;
        }
        self.draft.title = value;
        self.clear_validation();
        true
    }

    pub fn set_location(&mut self, value: String) -> bool {
        let next = non_empty(&value);
        self.details_edited = true;
        if self.draft.location == next && self.validation_error.is_empty() {
            return false;
        }
        self.draft.location = next;
        self.clear_validation();
        true
    }

    pub fn set_description(&mut self, value: String) -> bool {
        let next = non_empty(&value);
        self.details_edited = true;
        if self.draft.description == next && self.validation_error.is_empty() {
            return false;
        }
        self.draft.description = next;
        self.clear_validation();
        true
    }

    pub fn set_all_day(&mut self, all_day: bool) -> bool {
        if self.draft.all_day == all_day {
            return false;
        }
        self.draft.all_day = all_day;
        if all_day
            && matches!(
                self.popover,
                EditorPopover::StartTime | EditorPopover::EndTime
            )
        {
            self.popover = EditorPopover::None;
        }
        self.apply_time_update(TimeEdit::AllDay);
        self.clear_validation();
        true
    }

    pub fn set_start_date(&mut self, value: String) -> bool {
        if self.draft.start_date == value {
            return false;
        }
        self.draft.start_date = value;
        self.apply_time_update(TimeEdit::StartDate);
        self.clear_validation();
        true
    }

    pub fn set_start_time(&mut self, value: String) -> bool {
        if self.draft.start_time == value {
            return false;
        }
        self.draft.start_time = value;
        self.apply_time_update(TimeEdit::StartTime);
        self.clear_validation();
        true
    }

    pub fn set_end_date(&mut self, value: String) -> bool {
        if self.draft.end_date == value {
            return false;
        }
        self.draft.end_date = value;
        self.apply_time_update(TimeEdit::EndDate);
        self.clear_validation();
        true
    }

    pub fn set_end_time(&mut self, value: String) -> bool {
        if self.draft.end_time == value {
            return false;
        }
        self.draft.end_time = value;
        self.apply_time_update(TimeEdit::EndTime);
        self.clear_validation();
        true
    }

    pub fn set_scope(&mut self, scope: RecurrenceScope) -> bool {
        let next = self.recurring.then_some(scope);
        if self.scope == next && self.validation_error.is_empty() {
            return false;
        }
        self.scope = next;
        self.clear_validation();
        true
    }

    pub fn toggle_popover(&mut self, which: EditorPopover, calendars: &[CalendarRow]) -> bool {
        if which == EditorPopover::Calendar && calendars.is_empty() {
            return false;
        }
        if self.popover == which {
            self.popover = EditorPopover::None;
            return true;
        }
        self.popover = which;
        match which {
            EditorPopover::None => {}
            EditorPopover::Calendar => {
                self.popover_highlight = self.calendar_index.unwrap_or(0);
            }
            EditorPopover::StartTime | EditorPopover::EndTime => {
                let (first_slot, slot_count, _) = self.slot_bounds(which);
                let current = if which == EditorPopover::EndTime {
                    &self.draft.end_time
                } else {
                    &self.draft.start_time
                };
                let target = if current.is_empty() {
                    first_slot
                } else {
                    editor_dates::minutes_of(current)
                };
                let raw = ((target - first_slot) as f32 / TIME_SLOT_MINUTES as f32).round() as i32;
                let max_idx = slot_count.saturating_sub(1) as i32;
                self.popover_highlight = raw.clamp(0, max_idx) as usize;
            }
        }
        true
    }

    pub fn close_popover(&mut self) -> bool {
        if self.popover == EditorPopover::None {
            return false;
        }
        self.popover = EditorPopover::None;
        true
    }

    pub fn move_popover_highlight(&mut self, delta: i32, calendar_count: usize) -> bool {
        let count = match self.popover {
            EditorPopover::None => return false,
            EditorPopover::Calendar => calendar_count,
            EditorPopover::StartTime | EditorPopover::EndTime => self.slot_bounds(self.popover).1,
        };
        if count == 0 {
            return false;
        }
        let next = (self.popover_highlight as i32 + delta).clamp(0, (count - 1) as i32) as usize;
        if next == self.popover_highlight {
            return false;
        }
        self.popover_highlight = next;
        true
    }

    pub fn set_popover_highlight(&mut self, index: usize) -> bool {
        if self.popover_highlight == index {
            return false;
        }
        self.popover_highlight = index;
        true
    }

    pub fn pick_calendar(&mut self, index: usize, calendars: &[CalendarRow]) -> bool {
        self.popover = EditorPopover::None;
        let Some(entry) = calendars.get(index) else {
            return true;
        };
        self.draft.calendar_id = entry.id.clone();
        self.calendar_name = entry.name.clone();
        self.calendar_color = entry.color;
        self.calendar_index = Some(index);
        self.clear_validation();
        true
    }

    pub fn pick_time_slot(&mut self, index: usize) -> bool {
        let which = self.popover;
        self.popover = EditorPopover::None;
        if !matches!(which, EditorPopover::StartTime | EditorPopover::EndTime) {
            return true;
        }
        let (first_slot, slot_count, _) = self.slot_bounds(which);
        if index >= slot_count {
            return true;
        }
        let time = editor_dates::time_of_minutes(first_slot + (index as i32) * TIME_SLOT_MINUTES);
        if which == EditorPopover::StartTime {
            self.set_start_time(time);
        } else {
            self.set_end_time(time);
        }
        true
    }

    pub fn confirm_popover(&mut self, calendars: &[CalendarRow]) -> bool {
        let idx = self.popover_highlight;
        match self.popover {
            EditorPopover::None => false,
            EditorPopover::Calendar => self.pick_calendar(idx, calendars),
            EditorPopover::StartTime | EditorPopover::EndTime => self.pick_time_slot(idx),
        }
    }

    pub fn attempt_save(
        &mut self,
        workspace: &Workspace,
    ) -> Option<Result<CalendarAction, ActionError>> {
        if let Err(err) = workspace.validate_draft(&self.draft, self.scope) {
            let field = err.field(&self.draft);
            self.validation_error = err.message().to_owned();
            self.flagged_field = Some(field);
            self.request_focus(field);
            return None;
        }
        self.popover = EditorPopover::None;
        Some(workspace.save_draft(&self.draft, self.scope))
    }

    fn apply_time_update(&mut self, edit: TimeEdit) {
        let update = draft::update_time(
            self.draft.all_day,
            &self.draft.start_date,
            &self.draft.start_time,
            &self.draft.end_date,
            &self.draft.end_time,
            self.duration_minutes,
            edit,
        );
        self.duration_minutes = update.duration_minutes;
        self.draft.end_date = update.end.date;
        self.draft.end_time = update.end.time;
        self.refresh_end_time_invalid();
    }

    fn refresh_end_time_invalid(&mut self) {
        self.end_time_invalid = draft::end_time_not_after_start(&self.draft);
    }

    fn clear_validation(&mut self) {
        self.validation_error.clear();
        self.flagged_field = None;
    }

    fn request_focus(&mut self, field: DraftField) {
        self.focus_request = Some(field);
        self.focus_request_rev = self.focus_request_rev.wrapping_add(1);
    }
}

fn non_empty(text: &str) -> Option<String> {
    (!text.trim().is_empty()).then(|| text.to_owned())
}
