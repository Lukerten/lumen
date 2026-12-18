use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::CalendarError;

/// Base16 accent slots cycled for calendars without an explicit color preference.
pub const ACCENT_SLOTS: [&str; 8] = [
    "base08", "base09", "base0A", "base0B", "base0C", "base0D", "base0E", "base0F",
];

pub fn fallback_color_slot(index: usize) -> &'static str {
    ACCENT_SLOTS[index % ACCENT_SLOTS.len()]
}

#[derive(Clone, Debug, Serialize)]
pub struct Calendar {
    pub id: String,
    pub display_name: String,
    pub visible: bool,
    pub color: Option<String>,
    #[serde(skip)]
    pub(crate) color_slot: String,
    #[serde(skip)]
    pub(crate) path: PathBuf,
}

impl Calendar {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn color_slot(&self) -> &str {
        &self.color_slot
    }
}

#[derive(Debug, Default)]
pub struct CalendarDiscovery {
    pub calendars: Vec<Calendar>,
    pub warnings: Vec<String>,
}

pub(crate) struct DiscoveredCalendar {
    pub id: String,
    pub display_name: String,
    pub path: PathBuf,
}

pub(crate) fn discover_calendars(
    root: &Path,
) -> Result<(Vec<DiscoveredCalendar>, Vec<String>), std::io::Error> {
    let mut calendars = Vec::new();
    let mut warnings = Vec::new();
    discover_in(root, root, &mut calendars, &mut warnings)?;
    calendars.sort_by(|left, right| left.id.cmp(&right.id));
    Ok((calendars, warnings))
}

pub(crate) fn calendar_path(root: &Path, id: &str) -> Result<PathBuf, CalendarError> {
    let (calendars, _) = discover_calendars(root)?;
    calendars
        .into_iter()
        .find(|calendar| calendar.id == id)
        .map(|calendar| calendar.path)
        .ok_or_else(|| CalendarError::CalendarNotFound(id.to_owned()))
}

fn discover_in(
    root: &Path,
    directory: &Path,
    calendars: &mut Vec<DiscoveredCalendar>,
    warnings: &mut Vec<String>,
) -> Result<(), std::io::Error> {
    let entries = fs::read_dir(directory)?;
    let mut children = Vec::new();
    let mut has_events = false;

    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                warnings.push(format!("{}: {error}", directory.display()));
                continue;
            }
        };
        let path = entry.path();
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(error) => {
                warnings.push(format!("{}: {error}", path.display()));
                continue;
            }
        };
        if file_type.is_dir() {
            children.push(path);
        } else if file_type.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("ics"))
        {
            has_events = true;
        }
    }

    let display_name_path = directory.join("displayname");
    let has_calendar_marker = display_name_path.is_file();
    let is_empty_leaf_calendar = directory != root && children.is_empty();
    if has_events || has_calendar_marker || is_empty_leaf_calendar {
        let id = relative_id(root, directory)?;
        let folder_name = directory
            .file_name()
            .unwrap_or(directory.as_os_str())
            .to_string_lossy()
            .into_owned();
        let display_name = match fs::read_to_string(&display_name_path) {
            Ok(value) if !value.trim().is_empty() => value.trim().to_owned(),
            Ok(_) => folder_name,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => folder_name,
            Err(error) => {
                warnings.push(format!("{}: {error}", display_name_path.display()));
                folder_name
            }
        };
        calendars.push(DiscoveredCalendar {
            id,
            display_name,
            path: directory.to_owned(),
        });
    }

    for child in children {
        if let Err(error) = discover_in(root, &child, calendars, warnings) {
            warnings.push(format!("{}: {error}", child.display()));
        }
    }
    Ok(())
}

fn relative_id(root: &Path, directory: &Path) -> Result<String, std::io::Error> {
    let relative = directory
        .strip_prefix(root)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error.to_string()))?;
    let components = relative
        .components()
        .map(|component| {
            component.as_os_str().to_str().ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "calendar path contains a non-UTF-8 component",
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let id = components.join("/");
    Ok(if id.is_empty() { ".".into() } else { id })
}
