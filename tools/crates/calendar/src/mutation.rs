use std::{
    fs, io,
    path::{Path, PathBuf},
};

use ical::tree::cst::{IcalCst, IcalItem};
use serde::Serialize;

mod add;
mod cst;
mod format;
mod recurrence;
mod time;

pub use self::add::add_event;

use self::{cst::*, recurrence::*};

use crate::{
    CalendarError,
    calendars::{calendar_path, discover_calendars},
    source::{collect_direct_ics_files, property_text},
    write::{AdvisoryFileLock, write_atomic},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecurrenceScope {
    All,
    Upcoming,
    Instance,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SelectedScope {
    All,
    Upcoming(OccurrenceId),
    Instance(OccurrenceId),
}

#[derive(Clone, Debug, Default)]
pub struct EventPatch {
    pub start: Option<String>,
    pub end: Option<String>,
    pub summary: Option<String>,
    pub description: Option<Option<String>>,
    pub location: Option<Option<String>>,
    pub reminders: Option<ReminderPatch>,
}

impl EventPatch {
    pub fn is_empty(&self) -> bool {
        self.start.is_none()
            && self.end.is_none()
            && self.summary.is_none()
            && self.description.is_none()
            && self.location.is_none()
            && self.reminders.is_none()
    }
}

#[derive(Clone, Debug)]
pub enum ReminderPatch {
    Set(Vec<u32>),
    None,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Frequency {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl Frequency {
    fn as_ical(self) -> &'static str {
        match self {
            Self::Daily => "DAILY",
            Self::Weekly => "WEEKLY",
            Self::Monthly => "MONTHLY",
            Self::Yearly => "YEARLY",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    fn as_ical(self) -> &'static str {
        match self {
            Self::Monday => "MO",
            Self::Tuesday => "TU",
            Self::Wednesday => "WE",
            Self::Thursday => "TH",
            Self::Friday => "FR",
            Self::Saturday => "SA",
            Self::Sunday => "SU",
        }
    }
}

#[derive(Clone, Debug)]
pub struct RecurrenceRule {
    pub frequency: Frequency,
    pub interval: Option<u32>,
    pub weekdays: Vec<Weekday>,
    pub until: Option<String>,
    pub count: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct EventDraft {
    pub uid: String,
    pub summary: String,
    pub start: String,
    pub end: String,
    pub all_day: bool,
    pub description: Option<String>,
    pub location: Option<String>,
    pub recurrence: Option<RecurrenceRule>,
    pub reminders: Option<Vec<u32>>,
    pub no_reminder: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct MutatedEvent {
    pub uid: String,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub location: Option<String>,
    pub start: Option<String>,
    pub end: Option<String>,
    pub recurrence_id: Option<String>,
    pub all_day: bool,
    pub floating: bool,
    pub timezone: Option<String>,
    pub recurrence_rule: Option<String>,
    pub reminders: crate::ReminderSettings,
}

#[derive(Debug, Serialize)]
pub struct MutationResult {
    pub calendar_id: String,
    pub uid: String,
    pub path: PathBuf,
    pub event: Option<MutatedEvent>,
    pub warnings: Vec<String>,
}

pub fn edit_event(
    root: &Path,
    calendar_id: &str,
    uid: &str,
    recurrence_id: Option<&str>,
    scope: Option<RecurrenceScope>,
    patch: &EventPatch,
) -> Result<MutationResult, CalendarError> {
    let _lock = RootLock::acquire(root)?;
    let directory = calendar_path(root, calendar_id)?;
    let (path, original) = locate_event_file(&directory, uid)?;
    let mut calendar = parse_calendar(&original, &path)?;
    let master_index = locate_master(&calendar, uid)?;
    let recurring = is_recurring_master(component_at(&calendar, master_index)?);
    let selected_scope = select_scope(recurring, recurrence_id, scope)?;
    validate_scope_shape(&calendar, master_index, selected_scope)?;

    let (selected_index, required_timezone) = match selected_scope {
        SelectedScope::All => {
            let timezone = apply_patch(component_at_mut(&mut calendar, master_index)?, patch)?;
            (master_index, timezone)
        }
        SelectedScope::Instance(recurrence_id) | SelectedScope::Upcoming(recurrence_id) => {
            let upcoming = matches!(selected_scope, SelectedScope::Upcoming(_));
            let exception_index = find_exception(&calendar, uid, recurrence_id);
            if let Some(index) = exception_index {
                if !upcoming && has_range(component_at(&calendar, index)?) {
                    return Err(CalendarError::Invalid(
                        "cannot narrow an existing THISANDFUTURE exception to one instance".into(),
                    ));
                }
                if upcoming {
                    set_recurrence_range(component_at_mut(&mut calendar, index)?, true)?;
                }
                let timezone = apply_patch(component_at_mut(&mut calendar, index)?, patch)?;
                (index, timezone)
            } else {
                let mut exception = clone_exception(
                    component_at(&calendar, master_index)?,
                    recurrence_id,
                    upcoming,
                )?;
                let timezone = apply_patch(&mut exception, patch)?;
                calendar
                    .items
                    .push(IcalItem::Component(Box::new(exception)));
                (calendar.items.len() - 1, timezone)
            }
        }
    };
    if let Some((timezone_id, anchor)) = required_timezone {
        ensure_timezone(&mut calendar, &timezone_id, anchor)?;
    }
    validate_calendar(&calendar, &path)?;

    let event_result = mutation_event(component_at(&calendar, selected_index)?);
    save(&path, Some(&original), &calendar.to_bytes())?;
    Ok(MutationResult {
        calendar_id: calendar_id.to_owned(),
        uid: uid.to_owned(),
        path,
        event: Some(event_result),
        warnings: Vec::new(),
    })
}

pub fn event_is_recurring(
    root: &Path,
    calendar_id: &str,
    uid: &str,
) -> Result<bool, CalendarError> {
    let directory = calendar_path(root, calendar_id)?;
    let (path, original) = locate_event_file(&directory, uid)?;
    let calendar = parse_calendar(&original, &path)?;
    let index = locate_master(&calendar, uid)?;
    Ok(is_recurring_master(component_at(&calendar, index)?))
}

pub fn delete_event(
    root: &Path,
    calendar_id: &str,
    uid: &str,
    recurrence_id: Option<&str>,
    scope: Option<RecurrenceScope>,
) -> Result<MutationResult, CalendarError> {
    let _lock = RootLock::acquire(root)?;
    let directory = calendar_path(root, calendar_id)?;
    let (path, original) = locate_event_file(&directory, uid)?;
    let mut calendar = parse_calendar(&original, &path)?;
    let master_index = locate_master(&calendar, uid)?;
    let recurring = is_recurring_master(component_at(&calendar, master_index)?);
    let selected_scope = select_scope(recurring, recurrence_id, scope)?;
    validate_scope_shape(&calendar, master_index, selected_scope)?;

    match selected_scope {
        SelectedScope::All => {
            calendar.items.retain(|item| match item {
                IcalItem::Component(component) if is_event(component) => {
                    event_uid(component).as_deref() != Some(uid)
                }
                _ => true,
            });
        }
        SelectedScope::Instance(recurrence_id) => {
            let mut master_index = master_index;
            if let Some(index) = find_exception(&calendar, uid, recurrence_id) {
                if has_range(component_at(&calendar, index)?) {
                    return Err(CalendarError::Invalid(
                        "cannot delete one instance that anchors a THISANDFUTURE exception".into(),
                    ));
                }
                calendar.items.remove(index);
                master_index = locate_master(&calendar, uid)?;
            }
            add_exdate(
                component_at_mut(&mut calendar, master_index)?,
                recurrence_id,
            )?;
        }
        SelectedScope::Upcoming(recurrence_id) => {
            if let Some(index) = find_exception(&calendar, uid, recurrence_id) {
                let exception = component_at_mut(&mut calendar, index)?;
                set_recurrence_range(exception, true)?;
                set_or_insert_property(exception, "STATUS", "CANCELLED")?;
            } else {
                let mut exception =
                    clone_exception(component_at(&calendar, master_index)?, recurrence_id, true)?;
                set_or_insert_property(&mut exception, "STATUS", "CANCELLED")?;
                calendar
                    .items
                    .push(IcalItem::Component(Box::new(exception)));
            }
        }
    }

    if !calendar
        .items
        .iter()
        .any(|item| matches!(item, IcalItem::Component(component) if is_event(component)))
    {
        remove_if_unchanged(&path, &original)?;
        return Ok(MutationResult {
            calendar_id: calendar_id.to_owned(),
            uid: uid.to_owned(),
            path,
            event: None,
            warnings: Vec::new(),
        });
    }
    save(&path, Some(&original), &calendar.to_bytes())?;
    Ok(MutationResult {
        calendar_id: calendar_id.to_owned(),
        uid: uid.to_owned(),
        path,
        event: None,
        warnings: Vec::new(),
    })
}

#[allow(clippy::too_many_arguments)]
pub fn move_event(
    root: &Path,
    calendar_id: &str,
    target_calendar_id: Option<&str>,
    uid: &str,
    recurrence_id: Option<&str>,
    scope: Option<RecurrenceScope>,
    patch: &EventPatch,
) -> Result<MutationResult, CalendarError> {
    let _lock = RootLock::acquire(root)?;
    let directory = calendar_path(root, calendar_id)?;
    let (path, original) = locate_event_file(&directory, uid)?;
    let mut calendar = parse_calendar(&original, &path)?;
    let master_index = locate_master(&calendar, uid)?;
    let recurring = is_recurring_master(component_at(&calendar, master_index)?);
    let selected_scope = select_scope(recurring, recurrence_id, scope)?;
    validate_scope_shape(&calendar, master_index, selected_scope)?;

    let index = match selected_scope {
        SelectedScope::All => master_index,
        SelectedScope::Instance(recurrence_id) | SelectedScope::Upcoming(recurrence_id) => {
            let upcoming = matches!(selected_scope, SelectedScope::Upcoming(_));
            if let Some(index) = find_exception(&calendar, uid, recurrence_id) {
                if !upcoming && has_range(component_at(&calendar, index)?) {
                    return Err(CalendarError::Invalid(
                        "cannot move one instance that anchors a THISANDFUTURE exception".into(),
                    ));
                }
                if upcoming {
                    set_recurrence_range(component_at_mut(&mut calendar, index)?, true)?;
                }
                index
            } else {
                let exception = clone_exception(
                    component_at(&calendar, master_index)?,
                    recurrence_id,
                    upcoming,
                )?;
                calendar
                    .items
                    .push(IcalItem::Component(Box::new(exception)));
                calendar.items.len() - 1
            }
        }
    };
    if let Some((timezone_id, anchor)) =
        apply_patch(component_at_mut(&mut calendar, index)?, patch)?
    {
        ensure_timezone(&mut calendar, &timezone_id, anchor)?;
    }
    if let Some(target_id) = target_calendar_id.filter(|target| *target != calendar_id) {
        if selected_scope != SelectedScope::All {
            return Err(CalendarError::Unsupported(
                "moving a single recurrence instance to another calendar is not supported".into(),
            ));
        }
        let source = calendar.into_static();
        return move_series_to_calendar(root, target_id, uid, path, original, source);
    }
    validate_calendar(&calendar, &path)?;
    let event_result = mutation_event(component_at(&calendar, index)?);
    save(&path, Some(&original), &calendar.to_bytes())?;
    Ok(MutationResult {
        calendar_id: calendar_id.to_owned(),
        uid: uid.to_owned(),
        path,
        event: Some(event_result),
        warnings: Vec::new(),
    })
}

fn move_series_to_calendar(
    root: &Path,
    target_calendar_id: &str,
    uid: &str,
    source_path: PathBuf,
    source_original: Vec<u8>,
    mut source: IcalCst<'static>,
) -> Result<MutationResult, CalendarError> {
    let target_directory = calendar_path(root, target_calendar_id)?;
    let target_path = if collect_direct_ics_files(&target_directory)?.is_empty() {
        target_directory.join("events.ics")
    } else {
        new_resource_path(&target_directory)
    };
    let target_original: Option<Vec<u8>> = None;
    let destination_has_collision = calendar_contains_uid(&target_directory, uid)?;
    let moved_uid = if destination_has_collision {
        let mut generated = uuid::Uuid::new_v4().to_string();
        while calendar_contains_uid(&target_directory, &generated)? {
            generated = uuid::Uuid::new_v4().to_string();
        }
        generated
    } else {
        uid.to_owned()
    };
    let mut target = IcalCst::v2();
    target
        .push_raw("PRODID:-//Lumen//Lumen Calendar//EN")
        .map_err(|error| CalendarError::Invalid(error.to_string()))?;

    let mut event_components = Vec::new();
    let mut source_zones = Vec::new();
    for item in &source.items {
        let IcalItem::Component(component) = item else {
            continue;
        };
        if is_event(component) && event_uid(component).as_deref() == Some(uid) {
            let mut component = component.clone().into_static();
            set_property_value(&mut component, "UID", &moved_uid)?;
            event_components.push(component);
        } else if component
            .begin
            .as_ref()
            .is_some_and(|line| line.raw_value_str().eq_ignore_ascii_case("VTIMEZONE"))
        {
            source_zones.push(component.clone().into_static());
        }
    }
    if event_components.is_empty() {
        return Err(CalendarError::EventNotFound(uid.to_owned()));
    }

    for zone in source_zones {
        let zone_id = property_value(&zone, "TZID");
        let existing =
            target.items.iter().find_map(|item| match item {
                IcalItem::Component(component)
                    if component.begin.as_ref().is_some_and(|line| {
                        line.raw_value_str().eq_ignore_ascii_case("VTIMEZONE")
                    }) && property_value(component, "TZID") == zone_id =>
                {
                    Some(component)
                }
                _ => None,
            });
        if let Some(existing) = existing {
            if existing.to_bytes() != zone.to_bytes() {
                return Err(CalendarError::Invalid(format!(
                    "destination calendar has a conflicting VTIMEZONE definition for {:?}",
                    zone_id.unwrap_or_default()
                )));
            }
        } else {
            target.push_component(zone);
        }
    }

    let event_result = event_components
        .iter()
        .find(|component| !has_property(component, "RECURRENCE-ID"))
        .map(mutation_event)
        .ok_or_else(|| CalendarError::Invalid("series master is missing during move".into()))?;
    for component in event_components {
        target.push_component(component);
    }
    source.items.retain(|item| match item {
        IcalItem::Component(component) if is_event(component) => {
            event_uid(component).as_deref() != Some(uid)
        }
        _ => true,
    });

    validate_calendar(&target, &target_path)?;
    let source_has_events = source
        .items
        .iter()
        .any(|item| matches!(item, IcalItem::Component(component) if is_event(component)));
    if source_has_events {
        validate_calendar(&source, &source_path)?;
    }
    let target_updated = target.to_bytes();
    let source_updated = source.to_bytes();
    persist_cross_calendar_move(
        &target_path,
        target_original.as_deref(),
        &target_updated,
        &source_path,
        &source_original,
        source_has_events.then_some(source_updated.as_slice()),
        save,
        remove_if_unchanged,
    )?;
    Ok(MutationResult {
        calendar_id: target_calendar_id.to_owned(),
        uid: moved_uid,
        path: target_path,
        event: Some(event_result),
        warnings: Vec::new(),
    })
}

fn persist_cross_calendar_move(
    target_path: &Path,
    target_original: Option<&[u8]>,
    target_updated: &[u8],
    source_path: &Path,
    source_original: &[u8],
    source_updated: Option<&[u8]>,
    mut save_file: impl FnMut(&Path, Option<&[u8]>, &[u8]) -> Result<(), CalendarError>,
    mut remove_file: impl FnMut(&Path, &[u8]) -> Result<(), CalendarError>,
) -> Result<(), CalendarError> {
    save_file(target_path, target_original, target_updated)?;
    let result = match source_updated {
        Some(updated) => save_file(source_path, Some(source_original), updated),
        None => remove_file(source_path, source_original),
    };
    if let Err(error) = result {
        match fs::read(source_path) {
            Ok(actual) if source_updated.is_some_and(|updated| actual == updated) => return Ok(()),
            Err(error) if source_updated.is_none() && error.kind() == io::ErrorKind::NotFound => {
                return Ok(());
            }
            Ok(actual) if actual == source_original => {
                let rollback = match target_original {
                    Some(original) => write_atomic(target_path, original),
                    None => fs::remove_file(target_path),
                };
                if let Err(rollback_error) = rollback {
                    return Err(CalendarError::Invalid(format!(
                        "source calendar is unchanged, but destination rollback failed at {}: {rollback_error}; original move error: {error}",
                        target_path.display()
                    )));
                }
                return Err(error);
            }
            _ => {
                return Err(CalendarError::Invalid(format!(
                    "source calendar may have changed during cross-calendar move; destination preserved at {} ({error})",
                    target_path.display()
                )));
            }
        }
    }
    Ok(())
}

fn calendar_contains_uid(directory: &Path, uid: &str) -> Result<bool, CalendarError> {
    for path in collect_direct_ics_files(directory)? {
        let bytes = fs::read(&path)?;
        let calendar = parse_calendar(&bytes, &path)?;
        if calendar.items.iter().any(|item| match item {
            IcalItem::Component(component) => {
                is_event(component) && event_uid(component).as_deref() == Some(uid)
            }
            _ => false,
        }) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn new_resource_path(directory: &Path) -> PathBuf {
    loop {
        let path = directory.join(format!("{}.ics", uuid::Uuid::new_v4()));
        if !path.exists() {
            return path;
        }
    }
}

fn validate_scope_shape(
    calendar: &IcalCst<'_>,
    master_index: usize,
    scope: SelectedScope,
) -> Result<(), CalendarError> {
    let occurrence = match scope {
        SelectedScope::All => return Ok(()),
        SelectedScope::Upcoming(id) | SelectedScope::Instance(id) => id,
    };
    let start = time_property(component_at(calendar, master_index)?, "DTSTART")?
        .ok_or_else(|| CalendarError::Invalid("recurring event has no DTSTART".into()))?;
    occurrence.validate_shape(&start)
}

fn ensure_timezone(
    calendar: &mut IcalCst<'_>,
    timezone_id: &str,
    anchor: i64,
) -> Result<(), CalendarError> {
    let already_present = calendar.decode().components.iter().any(|component| {
        &*component.name == "VTIMEZONE" && property_text(component, "TZID") == Some(timezone_id)
    });
    if already_present {
        return Ok(());
    }

    let zone = ical::tzdb::vtimezone(timezone_id, anchor).ok_or_else(|| {
        CalendarError::Invalid(format!(
            "could not generate VTIMEZONE for system zone {timezone_id:?}"
        ))
    })?;
    calendar.push_component(zone);
    Ok(())
}

fn parse_document<'a>(bytes: &'a [u8], label: &str) -> Result<IcalCst<'a>, CalendarError> {
    let mut parsed = IcalCst::parse_many(bytes).collect::<Vec<_>>();
    if parsed.len() != 1 {
        return Err(CalendarError::Invalid(format!(
            "{label} must contain exactly one iCalendar component"
        )));
    }
    parsed
        .remove(0)
        .map_err(|error| CalendarError::Invalid(format!("invalid {label}: {error}")))
}

fn parse_calendar<'a>(bytes: &'a [u8], path: &Path) -> Result<IcalCst<'a>, CalendarError> {
    let calendar = parse_document(bytes, &format!("calendar {}", path.display()))?;
    if calendar
        .begin
        .as_ref()
        .is_none_or(|line| !line.raw_value_str().eq_ignore_ascii_case("VCALENDAR"))
    {
        return Err(CalendarError::Invalid(format!(
            "not a VCALENDAR document: {}",
            path.display()
        )));
    }
    validate_calendar(&calendar, path)?;
    Ok(calendar)
}

fn validate_calendar(calendar: &IcalCst<'_>, path: &Path) -> Result<(), CalendarError> {
    if let Err(errors) = calendar.decode().validate() {
        return Err(CalendarError::Invalid(format!(
            "calendar {} is not valid iCalendar: {}",
            path.display(),
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        )));
    }
    Ok(())
}

fn ensure_uid_unused(root: &Path, uid: &str) -> Result<(), CalendarError> {
    let (calendars, warnings) = discover_calendars(root)?;
    if !warnings.is_empty() {
        return Err(CalendarError::Invalid(format!(
            "cannot verify UID uniqueness because calendar scanning had warnings: {}",
            warnings.join("; ")
        )));
    }
    for calendar in calendars {
        for path in collect_direct_ics_files(&calendar.path)? {
            let bytes = fs::read(&path)?;
            let parsed = parse_calendar(&bytes, &path)?;
            if parsed.decode().components.iter().any(|component| {
                &*component.name == "VEVENT" && property_text(component, "UID") == Some(uid)
            }) {
                return Err(CalendarError::DuplicateUid(uid.to_owned()));
            }
        }
    }
    Ok(())
}

fn locate_event_file(directory: &Path, uid: &str) -> Result<(PathBuf, Vec<u8>), CalendarError> {
    let files = collect_direct_ics_files(directory)?;
    let mut found = None;
    for path in files {
        let bytes = fs::read(&path)?;
        let calendar = parse_calendar(&bytes, &path)?;
        if calendar.decode().components.iter().any(|component| {
            &*component.name == "VEVENT" && property_text(component, "UID") == Some(uid)
        }) {
            if found.is_some() {
                return Err(CalendarError::DuplicateUid(uid.to_owned()));
            }
            found = Some((path, bytes));
        }
    }
    found.ok_or_else(|| CalendarError::EventNotFound(uid.to_owned()))
}

fn save(path: &Path, original: Option<&[u8]>, updated: &[u8]) -> Result<(), CalendarError> {
    let current = fs::read(path);
    match (original, current) {
        (Some(expected), Ok(actual)) if expected == actual => {}
        (None, Err(error)) if error.kind() == io::ErrorKind::NotFound => {}
        (Some(_), Ok(_)) | (None, Ok(_)) => return Err(CalendarError::ConcurrentEdit(path.into())),
        (_, Err(error)) => return Err(error.into()),
    }
    write_atomic(path, updated)?;
    Ok(())
}

fn remove_if_unchanged(path: &Path, expected: &[u8]) -> Result<(), CalendarError> {
    let actual = fs::read(path)?;
    if actual != expected {
        return Err(CalendarError::ConcurrentEdit(path.into()));
    }
    fs::remove_file(path)?;
    Ok(())
}

fn validate_uid(uid: &str) -> Result<(), CalendarError> {
    if uid.trim().is_empty() || uid.chars().any(char::is_control) {
        return Err(CalendarError::Invalid(
            "UID must be non-empty and contain no control characters".into(),
        ));
    }
    Ok(())
}

struct RootLock {
    _guard: AdvisoryFileLock,
}

impl RootLock {
    fn acquire(root: &Path) -> Result<Self, CalendarError> {
        let path = root.join(".lumen-calendar-write.lock");
        let guard = AdvisoryFileLock::acquire(&path).map_err(|error| {
            if error.kind() == io::ErrorKind::WouldBlock {
                CalendarError::ConcurrentEdit(path.clone())
            } else {
                CalendarError::Io(error)
            }
        })?;
        Ok(Self { _guard: guard })
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::{CalendarError, persist_cross_calendar_move, remove_if_unchanged, save};

    fn test_paths(label: &str) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
        let directory = std::env::temp_dir().join(format!(
            "lumen-cross-move-{label}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&directory).unwrap();
        (
            directory.join("source.ics"),
            directory.join("target.ics"),
            directory,
        )
    }

    #[test]
    fn failed_source_write_rolls_back_existing_or_new_destination() {
        for original_target in [Some(b"old target".as_slice()), None] {
            let (source, target, directory) = test_paths("rollback");
            let original_source = b"old source";
            let updated_source = b"updated source";
            let updated_target = b"updated target";
            fs::write(&source, original_source).unwrap();
            if let Some(original) = original_target {
                fs::write(&target, original).unwrap();
            }

            let mut writes = 0;
            let result = persist_cross_calendar_move(
                &target,
                original_target,
                updated_target,
                &source,
                original_source,
                Some(updated_source),
                |path, original, updated| {
                    writes += 1;
                    if writes == 2 {
                        Err(CalendarError::Invalid(
                            "injected source write failure".into(),
                        ))
                    } else {
                        save(path, original, updated)
                    }
                },
                remove_if_unchanged,
            );

            assert!(
                matches!(result, Err(CalendarError::Invalid(message)) if message.contains("injected source write failure"))
            );
            assert_eq!(fs::read(&source).unwrap(), original_source);
            match original_target {
                Some(original) => assert_eq!(fs::read(&target).unwrap(), original),
                None => assert!(!target.exists()),
            }
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn removing_a_changed_resource_returns_concurrent_edit_without_deleting_it() {
        let (source, _, directory) = test_paths("remove-concurrent");
        fs::write(&source, b"newer contents").unwrap();

        let result = remove_if_unchanged(&source, b"contents read earlier");

        assert!(matches!(result, Err(CalendarError::ConcurrentEdit(path)) if path == source));
        assert_eq!(fs::read(&source).unwrap(), b"newer contents");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn move_removes_empty_source_without_writing_it() {
        let (source, target, directory) = test_paths("remove-source");
        fs::write(&source, b"original event").unwrap();

        persist_cross_calendar_move(
            &target,
            None,
            b"destination event",
            &source,
            b"original event",
            None,
            |path, original, updated| {
                assert_eq!(path, target);
                save(path, original, updated)
            },
            |path, expected| {
                assert_eq!(fs::read(path).unwrap(), b"original event");
                remove_if_unchanged(path, expected)
            },
        )
        .unwrap();

        assert!(!source.exists());
        assert_eq!(fs::read(&target).unwrap(), b"destination event");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn failed_source_removal_rolls_back_destination() {
        let (source, target, directory) = test_paths("remove-failed");
        fs::write(&source, b"original event").unwrap();

        let result = persist_cross_calendar_move(
            &target,
            None,
            b"destination event",
            &source,
            b"original event",
            None,
            save,
            |_, _| Err(CalendarError::Invalid("injected removal failure".into())),
        );

        assert!(result.is_err());
        assert_eq!(fs::read(&source).unwrap(), b"original event");
        assert!(!target.exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn ambiguous_source_write_preserves_destination_to_avoid_losing_the_event() {
        let (source, target, directory) = test_paths("ambiguous");
        let original_source = b"old source";
        let updated_source = b"updated source";
        let original_target = b"old target";
        let updated_target = b"updated target";
        fs::write(&source, original_source).unwrap();
        fs::write(&target, original_target).unwrap();

        let mut writes = 0;
        let result = persist_cross_calendar_move(
            &target,
            Some(original_target),
            updated_target,
            &source,
            original_source,
            Some(updated_source),
            |path, original, updated| {
                writes += 1;
                if writes == 2 {
                    fs::write(path, b"partial source write").map_err(CalendarError::from)?;
                    Err(CalendarError::Invalid("injected uncertain write".into()))
                } else {
                    save(path, original, updated)
                }
            },
            remove_if_unchanged,
        );

        assert!(
            matches!(result, Err(CalendarError::Invalid(message)) if message.contains("destination preserved"))
        );
        assert_eq!(fs::read(&source).unwrap(), b"partial source write");
        assert_eq!(fs::read(&target).unwrap(), updated_target);
        fs::remove_dir_all(directory).unwrap();
    }
}
