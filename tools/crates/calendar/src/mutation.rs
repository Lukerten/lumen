//! Safe, CST-based mutations of local iCalendar files.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

use ical::tree::cst::{IcalCst, IcalItem};

use crate::{source::property_text, write::write_atomic};

/// A patch to the supported simple text fields. `None` leaves a field unchanged.
#[derive(Clone, Debug, Default)]
pub struct EventPatch {
    pub summary: Option<String>,
    pub description: Option<String>,
    pub location: Option<String>,
}

/// Result of a successful mutation, including warnings from scanned calendars.
#[derive(Clone, Debug)]
pub struct MutationResult {
    pub path: PathBuf,
    pub uid: String,
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub enum MutationError {
    Io(io::Error),
    Invalid(String),
    NotFound(String),
    DuplicateUid(String),
    ConcurrentEdit(PathBuf),
}

impl std::fmt::Display for MutationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for MutationError {}
impl From<io::Error> for MutationError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

/// Edit a master event selected by UID in a calendar directory. Recurring edits
/// are deliberately refused until a scope/RECURRENCE-ID is supplied.
pub fn edit_event(
    path: &Path,
    uid: &str,
    patch: &EventPatch,
) -> Result<MutationResult, MutationError> {
    let original = fs::read(path)?;
    let source = std::str::from_utf8(&original)
        .map_err(|error| MutationError::Invalid(error.to_string()))?;
    let mut parsed = IcalCst::parse_many(source.as_bytes()).collect::<Vec<_>>();
    if parsed.len() != 1 {
        return Err(MutationError::Invalid(
            "target must contain exactly one calendar document".into(),
        ));
    }
    let mut calendar = parsed
        .remove(0)
        .map_err(|error| MutationError::Invalid(error.to_string()))?;
    let index = locate_event(&calendar, uid)?;
    let item = calendar
        .items
        .get_mut(index)
        .ok_or_else(|| MutationError::Invalid("event index changed".into()))?;
    let IcalItem::Component(event) = item else {
        return Err(MutationError::Invalid(
            "selected event is not a component".into(),
        ));
    };
    if event
        .items
        .iter()
        .any(|entry| matches!(entry, IcalItem::Prop(line) if &*line.name.0 == "RRULE"))
    {
        return Err(MutationError::Invalid(
            "recurring events require an explicit recurrence scope".into(),
        ));
    }
    for (name, value) in [
        ("SUMMARY", &patch.summary),
        ("DESCRIPTION", &patch.description),
        ("LOCATION", &patch.location),
    ] {
        if let Some(value) = value {
            replace_text_property(event, name, value);
        }
    }
    save(path, &original, calendar.to_string().as_bytes())?;
    Ok(MutationResult {
        path: path.into(),
        uid: uid.into(),
        warnings: Vec::new(),
    })
}

/// Delete a single non-recurring master by UID. Caller is responsible for
/// obtaining confirmation before invoking this destructive operation.
pub fn delete_event(path: &Path, uid: &str) -> Result<MutationResult, MutationError> {
    let original = fs::read(path)?;
    let source = std::str::from_utf8(&original)
        .map_err(|error| MutationError::Invalid(error.to_string()))?;
    let mut parsed = IcalCst::parse_many(source.as_bytes()).collect::<Vec<_>>();
    if parsed.len() != 1 {
        return Err(MutationError::Invalid(
            "target must contain exactly one calendar document".into(),
        ));
    }
    let mut calendar = parsed
        .remove(0)
        .map_err(|error| MutationError::Invalid(error.to_string()))?;
    let index = locate_event(&calendar, uid)?;
    let IcalItem::Component(event) = &calendar.items[index] else {
        return Err(MutationError::Invalid(
            "selected event is not a component".into(),
        ));
    };
    if event
        .items
        .iter()
        .any(|entry| matches!(entry, IcalItem::Prop(line) if &*line.name.0 == "RRULE"))
    {
        return Err(MutationError::Invalid(
            "recurring events require an explicit recurrence scope".into(),
        ));
    }
    calendar.items.remove(index);
    save(path, &original, calendar.to_string().as_bytes())?;
    Ok(MutationResult {
        path: path.into(),
        uid: uid.into(),
        warnings: Vec::new(),
    })
}

/// Add a complete caller-provided VEVENT string to a calendar directory.
/// UID is required and checked against every discovered calendar file.
pub fn add_event(
    directory: &Path,
    filename: &str,
    event_ics: &str,
) -> Result<MutationResult, MutationError> {
    let parsed = IcalCst::parse_many(event_ics.as_bytes())
        .into_iter()
        .next()
        .ok_or_else(|| MutationError::Invalid("empty event".into()))?
        .map_err(|e| MutationError::Invalid(e.to_string()))?;
    let decoded = parsed.decode();
    let event = decoded
        .components
        .iter()
        .find(|c| &*c.name == "VEVENT")
        .ok_or_else(|| MutationError::Invalid("VEVENT required".into()))?;
    let uid = property_text(event, "UID")
        .ok_or_else(|| MutationError::Invalid("explicit UID required".into()))?
        .to_owned();
    let mut files = Vec::new();
    let mut warnings = Vec::new();
    crate::source::collect_ics_files(directory, &mut files, &mut warnings)?;
    for existing_path in files {
        let bytes = fs::read(&existing_path)?;
        let documents = IcalCst::parse_many(&bytes).collect::<Vec<_>>();
        if documents.len() != 1 {
            return Err(MutationError::Invalid(format!(
                "malformed calendar: {}",
                existing_path.display()
            )));
        }
        let doc = documents.into_iter().next().unwrap().map_err(|error| {
            MutationError::Invalid(format!("{}: {error}", existing_path.display()))
        })?;
        if doc
            .decode()
            .components
            .iter()
            .any(|c| &*c.name == "VEVENT" && property_text(c, "UID") == Some(&uid))
        {
            return Err(MutationError::DuplicateUid(uid));
        }
    }
    let path = directory.join(filename);
    let original = fs::read(&path)?;
    let source = std::str::from_utf8(&original)
        .map_err(|error| MutationError::Invalid(error.to_string()))?;
    let mut calendars = IcalCst::parse_many(source.as_bytes()).collect::<Vec<_>>();
    if calendars.len() != 1 {
        return Err(MutationError::Invalid(
            "target must contain exactly one calendar document".into(),
        ));
    }
    let calendar = calendars
        .remove(0)
        .map_err(|error| MutationError::Invalid(error.to_string()))?;
    let _ = (calendar, event_ics);
    return Err(MutationError::Invalid(
        "adding VEVENT to an existing calendar is not supported by this CST API yet".into(),
    ));
}

fn locate_event(calendar: &IcalCst<'_>, uid: &str) -> Result<usize, MutationError> {
    let matches = calendar.items.iter().enumerate().filter_map(|(index, item)| {
        let IcalItem::Component(event) = item else { return None; };
        let decoded = event.decode();
        (decoded.components.first().is_some_and(|component| property_text(component, "UID") == Some(uid))
            && !event.items.iter().any(|entry| matches!(entry, IcalItem::Prop(line) if &*line.name.0 == "RECURRENCE-ID"))).then_some(index)
    }).collect::<Vec<_>>();
    match matches.as_slice() {
        [index] => Ok(*index),
        [] => Err(MutationError::NotFound(uid.into())),
        _ => Err(MutationError::DuplicateUid(uid.into())),
    }
}

fn replace_text_property(event: &mut IcalCst<'_>, name: &str, value: &str) {
    let escaped = value
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace('\n', "\\n");
    if let Some(IcalItem::Prop(line)) = event
        .items
        .iter_mut()
        .find(|item| matches!(item,IcalItem::Prop(line) if &*line.name.0==name))
    {
        line.value.set(&[&escaped]);
    } else {
        event
            .items
            .push(IcalItem::Prop(ical::tree::line::IcalLine::text(
                name.to_owned(),
                escaped,
            )));
    }
}

fn save(path: &Path, original: &[u8], updated: &[u8]) -> Result<(), MutationError> {
    if fs::read(path)? != original {
        return Err(MutationError::ConcurrentEdit(path.into()));
    }
    write_atomic(path, updated)?;
    Ok(())
}
