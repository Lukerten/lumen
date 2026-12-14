use std::{
    borrow::Cow,
    error::Error,
    fmt,
    fs::{self, OpenOptions},
    io,
    path::{Path, PathBuf},
};

use ical::tree::cst::{IcalCst, IcalItem};
use jiff::{Timestamp, civil::DateTime, tz::TimeZone};
use serde::Serialize;

#[path = "mutation/cst.rs"]
mod cst;
#[path = "mutation/recurrence.rs"]
mod recurrence;
#[path = "mutation/time.rs"]
mod time;

use self::{cst::*, recurrence::*, time::*};

use crate::{
    Date,
    calendars::calendar_path,
    source::{collect_direct_ics_files, collect_ics_files, property_text},
    write::write_atomic,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecurrenceScope {
    All,
    Upcoming,
    Instance,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SelectedScope<'a> {
    All,
    Upcoming(&'a str),
    Instance(&'a str),
}

#[derive(Clone, Debug, Default)]
pub struct EventPatch {
    pub summary: Option<String>,
    pub description: Option<Option<String>>,
    pub location: Option<Option<String>>,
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
}

#[derive(Debug, Serialize)]
pub struct MutationResult {
    pub calendar_id: String,
    pub uid: String,
    pub path: PathBuf,
    pub event: Option<MutatedEvent>,
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub enum MutationError {
    Io(io::Error),
    Invalid(String),
    NotFound(String),
    DuplicateUid(String),
    ConcurrentEdit(PathBuf),
    Unsupported(String),
}

impl fmt::Display for MutationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "{error}"),
            Self::Invalid(message) | Self::Unsupported(message) => formatter.write_str(message),
            Self::NotFound(uid) => write!(formatter, "event UID {uid:?} was not found"),
            Self::DuplicateUid(uid) => write!(
                formatter,
                "event UID {uid:?} is ambiguous or already exists"
            ),
            Self::ConcurrentEdit(path) => write!(
                formatter,
                "calendar changed during mutation: {}",
                path.display()
            ),
        }
    }
}

impl Error for MutationError {}

impl From<io::Error> for MutationError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub fn add_event(
    root: &Path,
    calendar_id: &str,
    draft: &EventDraft,
) -> Result<MutationResult, MutationError> {
    let _lock = RootLock::acquire(root)?;
    validate_uid(&draft.uid)?;
    if draft.summary.trim().is_empty() {
        return Err(MutationError::Invalid("--title must not be empty".into()));
    }
    ensure_uid_unused(root, &draft.uid)?;

    let directory = calendar_path(root, calendar_id)?;
    let files = collect_direct_ics_files(&directory)?;
    let path = files
        .first()
        .cloned()
        .unwrap_or_else(|| directory.join("events.ics"));
    let original = match fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    let mut calendar = match original.as_deref() {
        Some(bytes) => parse_calendar(bytes, &path)?,
        None => {
            let mut calendar = IcalCst::v2();
            calendar
                .push_raw("PRODID:-//Lumen//Lumen Calendar//EN")
                .map_err(|error| MutationError::Invalid(error.to_string()))?;
            calendar
        }
    };

    let (event, timezone) = make_event(draft)?;
    let event_result = mutation_event(&event);
    if let Some((timezone_id, anchor)) = timezone {
        ensure_timezone(&mut calendar, &timezone_id, anchor)?;
    }
    calendar.push_component(event);
    validate_calendar(&calendar, &path)?;
    save(&path, original.as_deref(), &calendar.to_bytes())?;

    Ok(MutationResult {
        calendar_id: calendar_id.to_owned(),
        uid: draft.uid.clone(),
        path,
        event: Some(event_result),
        warnings: Vec::new(),
    })
}

pub fn edit_event(
    root: &Path,
    calendar_id: &str,
    uid: &str,
    recurrence_id: Option<&str>,
    scope: Option<RecurrenceScope>,
    patch: &EventPatch,
) -> Result<MutationResult, MutationError> {
    let _lock = RootLock::acquire(root)?;
    let directory = calendar_path(root, calendar_id)?;
    let (path, original) = locate_event_file(&directory, uid)?;
    let mut calendar = parse_calendar(&original, &path)?;
    let master_index = locate_master(&calendar, uid)?;
    let recurring = is_recurring_master(component_at(&calendar, master_index)?);
    let selected_scope = select_scope(recurring, recurrence_id, scope)?;

    let selected_index = match selected_scope {
        SelectedScope::All => {
            apply_patch(component_at_mut(&mut calendar, master_index)?, patch)?;
            master_index
        }
        SelectedScope::Instance(recurrence_id) | SelectedScope::Upcoming(recurrence_id) => {
            let upcoming = matches!(selected_scope, SelectedScope::Upcoming(_));
            let exception_index = find_exception(&calendar, uid, recurrence_id);
            let index = if let Some(index) = exception_index {
                if !upcoming && has_range(component_at(&calendar, index)?) {
                    return Err(MutationError::Invalid(
                        "cannot narrow an existing THISANDFUTURE exception to one instance".into(),
                    ));
                }
                index
            } else {
                let mut exception = clone_exception(
                    component_at(&calendar, master_index)?,
                    recurrence_id,
                    upcoming,
                )?;
                apply_patch(&mut exception, patch)?;
                calendar
                    .items
                    .push(IcalItem::Component(Box::new(exception)));
                calendar.items.len() - 1
            };
            if exception_index.is_some() {
                if upcoming {
                    set_recurrence_range(component_at_mut(&mut calendar, index)?, true)?;
                }
                apply_patch(component_at_mut(&mut calendar, index)?, patch)?;
            }
            index
        }
    };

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
) -> Result<bool, MutationError> {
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
) -> Result<MutationResult, MutationError> {
    let _lock = RootLock::acquire(root)?;
    let directory = calendar_path(root, calendar_id)?;
    let (path, original) = locate_event_file(&directory, uid)?;
    let mut calendar = parse_calendar(&original, &path)?;
    let master_index = locate_master(&calendar, uid)?;
    let recurring = is_recurring_master(component_at(&calendar, master_index)?);
    let selected_scope = select_scope(recurring, recurrence_id, scope)?;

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
            if let Some(index) = find_exception(&calendar, uid, recurrence_id) {
                if has_range(component_at(&calendar, index)?) {
                    return Err(MutationError::Invalid(
                        "cannot delete one instance that anchors a THISANDFUTURE exception".into(),
                    ));
                }
                calendar.items.remove(index);
                let master_index = locate_master(&calendar, uid)?;
                add_exdate(
                    component_at_mut(&mut calendar, master_index)?,
                    recurrence_id,
                )?;
            } else {
                add_exdate(
                    component_at_mut(&mut calendar, master_index)?,
                    recurrence_id,
                )?;
            }
        }
        SelectedScope::Upcoming(recurrence_id) => {
            let mut exception = if let Some(index) = find_exception(&calendar, uid, recurrence_id) {
                let exception = component_at_mut(&mut calendar, index)?;
                set_recurrence_range(exception, true)?;
                exception.clone()
            } else {
                clone_exception(component_at(&calendar, master_index)?, recurrence_id, true)?
            };
            set_text_property(&mut exception, "STATUS", "CANCELLED")?;
            if let Some(index) = find_exception(&calendar, uid, recurrence_id) {
                calendar.items[index] = IcalItem::Component(Box::new(exception));
            } else {
                calendar
                    .items
                    .push(IcalItem::Component(Box::new(exception)));
            }
        }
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

pub fn move_event(
    root: &Path,
    calendar_id: &str,
    target_calendar_id: Option<&str>,
    uid: &str,
    recurrence_id: Option<&str>,
    scope: Option<RecurrenceScope>,
    new_start: &str,
    new_end: Option<&str>,
) -> Result<MutationResult, MutationError> {
    let _lock = RootLock::acquire(root)?;
    let directory = calendar_path(root, calendar_id)?;
    let (path, original) = locate_event_file(&directory, uid)?;
    let mut calendar = parse_calendar(&original, &path)?;
    let master_index = locate_master(&calendar, uid)?;
    let recurring = is_recurring_master(component_at(&calendar, master_index)?);
    let selected_scope = select_scope(recurring, recurrence_id, scope)?;

    let index = match selected_scope {
        SelectedScope::All => master_index,
        SelectedScope::Instance(recurrence_id) | SelectedScope::Upcoming(recurrence_id) => {
            let upcoming = matches!(selected_scope, SelectedScope::Upcoming(_));
            if let Some(index) = find_exception(&calendar, uid, recurrence_id) {
                if !upcoming && has_range(component_at(&calendar, index)?) {
                    return Err(MutationError::Invalid(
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
        move_component(component_at_mut(&mut calendar, index)?, new_start, new_end)?
    {
        ensure_timezone(&mut calendar, &timezone_id, anchor)?;
    }
    if let Some(target_id) = target_calendar_id.filter(|target| *target != calendar_id) {
        if selected_scope != SelectedScope::All {
            return Err(MutationError::Unsupported(
                "moving a single recurrence instance to another calendar is not supported".into(),
            ));
        }
        let source = calendar.into_static();
        return move_series_to_calendar(root, target_id, uid, path, original, source);
    }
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
) -> Result<MutationResult, MutationError> {
    let target_directory = calendar_path(root, target_calendar_id)?;
    let target_files = collect_direct_ics_files(&target_directory)?;
    let target_path = target_files
        .first()
        .cloned()
        .unwrap_or_else(|| target_directory.join("events.ics"));
    let target_original = match fs::read(&target_path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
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
    let mut target = match target_original.as_deref() {
        Some(bytes) => parse_calendar(bytes, &target_path)?,
        None => {
            let mut calendar = IcalCst::v2();
            calendar
                .push_raw("PRODID:-//Lumen//Lumen Calendar//EN")
                .map_err(|error| MutationError::Invalid(error.to_string()))?;
            calendar
        }
    };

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
        return Err(MutationError::NotFound(uid.to_owned()));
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
                return Err(MutationError::Invalid(format!(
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
        .ok_or_else(|| MutationError::Invalid("series master is missing during move".into()))?;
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
    validate_calendar(&source, &source_path)?;
    let target_updated = target.to_bytes();
    let source_updated = source.to_bytes();
    save(&target_path, target_original.as_deref(), &target_updated)?;
    if let Err(error) = save(&source_path, Some(&source_original), &source_updated) {
        match fs::read(&source_path) {
            Ok(actual) if actual == source_updated => {}
            Ok(actual) if actual == source_original => {
                let rollback = match target_original {
                    Some(original) => write_atomic(&target_path, &original),
                    None => fs::remove_file(&target_path),
                };
                if let Err(rollback_error) = rollback {
                    return Err(MutationError::Invalid(format!(
                        "source calendar is unchanged, but destination rollback failed at {}: {rollback_error}; original move error: {error}",
                        target_path.display()
                    )));
                }
                return Err(error);
            }
            _ => {
                return Err(MutationError::Invalid(format!(
                    "source calendar may have changed during cross-calendar move; destination preserved at {} ({error})",
                    target_path.display()
                )));
            }
        }
    }
    Ok(MutationResult {
        calendar_id: target_calendar_id.to_owned(),
        uid: moved_uid,
        path: target_path,
        event: Some(event_result),
        warnings: Vec::new(),
    })
}

fn calendar_contains_uid(directory: &Path, uid: &str) -> Result<bool, MutationError> {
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

fn ensure_timezone(
    calendar: &mut IcalCst<'_>,
    timezone_id: &str,
    anchor: i64,
) -> Result<(), MutationError> {
    let already_present = calendar.decode().components.iter().any(|component| {
        &*component.name == "VTIMEZONE" && property_text(component, "TZID") == Some(timezone_id)
    });
    if already_present {
        return Ok(());
    }

    let zone = ical::tzdb::vtimezone(timezone_id, anchor).ok_or_else(|| {
        MutationError::Invalid(format!(
            "could not generate VTIMEZONE for system zone {timezone_id:?}"
        ))
    })?;
    calendar.push_component(zone);
    Ok(())
}

fn make_event(
    draft: &EventDraft,
) -> Result<(IcalCst<'static>, Option<(String, i64)>), MutationError> {
    let mut lines = vec!["BEGIN:VEVENT".to_owned()];
    let stamp = Timestamp::now().to_string();
    lines.push(format!("UID:{}", draft.uid));
    lines.push(format!("DTSTAMP:{}", compact_utc(&stamp)?));
    let timezone = if draft.all_day {
        let start = parse_date(&draft.start)?;
        let end = parse_date(&draft.end)?;
        if start >= end {
            return Err(MutationError::Invalid(
                "all-day --end must be later than --start (exclusive end date)".into(),
            ));
        }
        lines.push(format!(
            "DTSTART;VALUE=DATE:{}",
            compact_date(&draft.start)?
        ));
        lines.push(format!("DTEND;VALUE=DATE:{}", compact_date(&draft.end)?));
        None
    } else {
        let system_zone = TimeZone::try_system().map_err(|error| {
            MutationError::Invalid(format!("system timezone unavailable: {error}"))
        })?;
        let timezone_id = system_zone
            .iana_name()
            .ok_or_else(|| MutationError::Invalid("system timezone has no IANA identifier".into()))?
            .to_owned();
        let start = parse_datetime(&draft.start)?;
        let end = parse_datetime(&draft.end)?;
        let start_zoned = start
            .in_tz(&timezone_id)
            .map_err(|error| MutationError::Invalid(format!("invalid start time: {error}")))?;
        let end_zoned = end
            .in_tz(&timezone_id)
            .map_err(|error| MutationError::Invalid(format!("invalid end time: {error}")))?;
        if end_zoned.timestamp() <= start_zoned.timestamp() {
            return Err(MutationError::Invalid("--end must be after --start".into()));
        }
        let start_value = compact_datetime(&start.to_string())?;
        let end_value = compact_datetime(&end.to_string())?;
        lines.push(format!("DTSTART;TZID={timezone_id}:{start_value}"));
        lines.push(format!("DTEND;TZID={timezone_id}:{end_value}"));
        Some((timezone_id, start_zoned.timestamp().as_second()))
    };
    lines.push(format!("SUMMARY:{}", escape_text(&draft.summary)));
    if let Some(description) = &draft.description {
        lines.push(format!("DESCRIPTION:{}", escape_text(description)));
    }
    if let Some(location) = &draft.location {
        lines.push(format!("LOCATION:{}", escape_text(location)));
    }
    lines.push("END:VEVENT".into());
    let text = lines.iter().map(|line| fold_line(line)).collect::<String>();
    let component = parse_document(text.as_bytes(), "event")?.into_static();
    Ok((component, timezone))
}

fn parse_document<'a>(bytes: &'a [u8], label: &str) -> Result<IcalCst<'a>, MutationError> {
    let mut parsed = IcalCst::parse_many(bytes).collect::<Vec<_>>();
    if parsed.len() != 1 {
        return Err(MutationError::Invalid(format!(
            "{label} must contain exactly one iCalendar component"
        )));
    }
    parsed
        .remove(0)
        .map_err(|error| MutationError::Invalid(format!("invalid {label}: {error}")))
}

fn parse_calendar<'a>(bytes: &'a [u8], path: &Path) -> Result<IcalCst<'a>, MutationError> {
    let calendar = parse_document(bytes, &format!("calendar {}", path.display()))?;
    if calendar
        .begin
        .as_ref()
        .is_none_or(|line| !line.raw_value_str().eq_ignore_ascii_case("VCALENDAR"))
    {
        return Err(MutationError::Invalid(format!(
            "not a VCALENDAR document: {}",
            path.display()
        )));
    }
    validate_calendar(&calendar, path)?;
    Ok(calendar)
}

fn validate_calendar(calendar: &IcalCst<'_>, path: &Path) -> Result<(), MutationError> {
    if let Err(errors) = calendar.decode().validate() {
        return Err(MutationError::Invalid(format!(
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

fn ensure_uid_unused(root: &Path, uid: &str) -> Result<(), MutationError> {
    let mut files = Vec::new();
    let mut warnings = Vec::new();
    collect_ics_files(root, &mut files, &mut warnings)?;
    if !warnings.is_empty() {
        return Err(MutationError::Invalid(format!(
            "cannot verify UID uniqueness because calendar scanning had warnings: {}",
            warnings.join("; ")
        )));
    }
    for path in files {
        let bytes = fs::read(&path)?;
        let calendar = parse_calendar(&bytes, &path)?;
        if calendar.decode().components.iter().any(|component| {
            &*component.name == "VEVENT" && property_text(component, "UID") == Some(uid)
        }) {
            return Err(MutationError::DuplicateUid(uid.to_owned()));
        }
    }
    Ok(())
}

fn locate_event_file(directory: &Path, uid: &str) -> Result<(PathBuf, Vec<u8>), MutationError> {
    let files = collect_direct_ics_files(directory)?;
    let mut found = None;
    for path in files {
        let bytes = fs::read(&path)?;
        let calendar = parse_calendar(&bytes, &path)?;
        if calendar.decode().components.iter().any(|component| {
            &*component.name == "VEVENT" && property_text(component, "UID") == Some(uid)
        }) {
            if found.is_some() {
                return Err(MutationError::DuplicateUid(uid.to_owned()));
            }
            found = Some((path, bytes));
        }
    }
    found.ok_or_else(|| MutationError::NotFound(uid.to_owned()))
}

fn save(path: &Path, original: Option<&[u8]>, updated: &[u8]) -> Result<(), MutationError> {
    let current = fs::read(path);
    match (original, current) {
        (Some(expected), Ok(actual)) if expected == actual => {}
        (None, Err(error)) if error.kind() == io::ErrorKind::NotFound => {}
        (Some(_), Ok(_)) | (None, Ok(_)) => return Err(MutationError::ConcurrentEdit(path.into())),
        (_, Err(error)) => return Err(error.into()),
    }
    write_atomic(path, updated)?;
    Ok(())
}

fn validate_uid(uid: &str) -> Result<(), MutationError> {
    if uid.trim().is_empty() || uid.chars().any(char::is_control) {
        return Err(MutationError::Invalid(
            "UID must be non-empty and contain no control characters".into(),
        ));
    }
    Ok(())
}

fn parse_date(value: &str) -> Result<Date, MutationError> {
    value
        .parse::<Date>()
        .map_err(|error| MutationError::Invalid(error.to_string()))
}

fn compact_date(value: &str) -> Result<String, MutationError> {
    parse_date(value)?;
    Ok(value.replace('-', ""))
}

fn parse_datetime(value: &str) -> Result<DateTime, MutationError> {
    let normalized = if value.len() == 16 {
        format!("{value}:00")
    } else {
        value.to_owned()
    };
    normalized.parse().map_err(|error| {
        MutationError::Invalid(format!("invalid local date-time {value:?}: {error}"))
    })
}

fn compact_datetime(value: &str) -> Result<String, MutationError> {
    let value = value.split('.').next().unwrap_or(value);
    let (date, time) = value
        .split_once('T')
        .ok_or_else(|| MutationError::Invalid("invalid local date-time".into()))?;
    if date.len() != 10 || time.len() != 8 {
        return Err(MutationError::Invalid(
            "date-time must have second precision".into(),
        ));
    }
    Ok(format!(
        "{}T{}",
        date.replace('-', ""),
        time.replace(':', "")
    ))
}

fn compact_utc(value: &str) -> Result<String, MutationError> {
    let value = value
        .strip_suffix('Z')
        .ok_or_else(|| MutationError::Invalid("system clock did not produce UTC".into()))?;
    compact_datetime(value).map(|value| format!("{value}Z"))
}

fn escape_text(value: &str) -> String {
    value
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace(';', "\\;")
        .replace(',', "\\,")
}

struct RootLock(PathBuf);

impl RootLock {
    fn acquire(root: &Path) -> Result<Self, MutationError> {
        let path = root.join(".lumen-calendar-write.lock");
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| {
                if error.kind() == io::ErrorKind::AlreadyExists {
                    MutationError::ConcurrentEdit(path.clone())
                } else {
                    MutationError::Io(error)
                }
            })?;
        Ok(Self(path))
    }
}

impl Drop for RootLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn fold_line(line: &str) -> String {
    let mut folded = String::new();
    let mut octets = 0;
    for character in line.chars() {
        let length = character.len_utf8();
        if octets + length > 75 {
            folded.push_str("\r\n ");
            octets = 1;
        }
        folded.push(character);
        octets += length;
    }
    folded.push_str("\r\n");
    folded
}

fn invalid_number(error: std::num::ParseIntError) -> MutationError {
    MutationError::Invalid(error.to_string())
}

fn parse_ical_duration_seconds(value: &str) -> Result<i64, MutationError> {
    let body = value
        .strip_prefix('P')
        .ok_or_else(|| MutationError::Invalid("invalid RFC 5545 DURATION".into()))?;
    if body.is_empty() || body.ends_with('T') || body.contains('-') || body.contains('+') {
        return Err(MutationError::Invalid("invalid RFC 5545 DURATION".into()));
    }
    let (date_part, time_part) = body.split_once('T').unwrap_or((body, ""));
    if date_part.contains('W') && (!date_part.ends_with('W') || !time_part.is_empty()) {
        return Err(MutationError::Invalid(
            "invalid RFC 5545 week DURATION".into(),
        ));
    }
    let mut seconds = 0_i64;
    if date_part.ends_with('W') {
        let weeks = parse_duration_number(&date_part[..date_part.len() - 1])?;
        seconds = weeks
            .checked_mul(7 * 86_400)
            .ok_or_else(|| MutationError::Invalid("DURATION is too large".into()))?;
    } else if date_part.ends_with('D') {
        let days = parse_duration_number(&date_part[..date_part.len() - 1])?;
        seconds = days
            .checked_mul(86_400)
            .ok_or_else(|| MutationError::Invalid("DURATION is too large".into()))?;
    } else if !date_part.is_empty() {
        return Err(MutationError::Invalid(
            "invalid RFC 5545 date DURATION".into(),
        ));
    }
    let mut remaining = time_part;
    for (unit, multiplier) in [('H', 3_600), ('M', 60), ('S', 1)] {
        if let Some(index) = remaining.find(unit) {
            let digits = &remaining[..index];
            if digits.is_empty() {
                return Err(MutationError::Invalid(
                    "invalid RFC 5545 time DURATION".into(),
                ));
            }
            let unit_seconds = parse_duration_number(digits)?
                .checked_mul(multiplier)
                .ok_or_else(|| MutationError::Invalid("DURATION is too large".into()))?;
            seconds = seconds
                .checked_add(unit_seconds)
                .ok_or_else(|| MutationError::Invalid("DURATION is too large".into()))?;
            remaining = &remaining[index + 1..];
        }
    }
    if !remaining.is_empty() || (date_part.is_empty() && time_part.is_empty()) || seconds <= 0 {
        return Err(MutationError::Invalid(
            "invalid or non-positive RFC 5545 DURATION".into(),
        ));
    }
    Ok(seconds)
}

fn parse_duration_number(value: &str) -> Result<i64, MutationError> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(MutationError::Invalid(
            "invalid RFC 5545 DURATION number".into(),
        ));
    }
    value.parse().map_err(invalid_number)
}
