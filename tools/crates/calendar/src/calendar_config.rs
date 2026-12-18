use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    Calendar, CalendarDiscovery, CalendarError,
    calendars::{calendar_path, discover_calendars, fallback_color_slot},
    write::{AdvisoryFileLock, write_atomic},
};

const CONFIG_VERSION: u8 = 1;

#[derive(Clone, Debug, Default)]
pub struct CalendarPreferencePatch {
    pub name: Option<String>,
    pub reset_name: bool,
    pub visible: Option<bool>,
    pub color: Option<String>,
    pub reset_color: bool,
}

impl CalendarPreferencePatch {
    pub fn is_empty(&self) -> bool {
        self.name.is_none()
            && !self.reset_name
            && self.visible.is_none()
            && self.color.is_none()
            && !self.reset_color
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
struct CalendarConfig {
    version: u8,
    calendars: BTreeMap<String, CalendarPreference>,
    order: Option<Vec<String>>,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

impl Default for CalendarConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            calendars: BTreeMap::new(),
            order: None,
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct CalendarPreference {
    name: Option<String>,
    visible: Option<bool>,
    color: Option<String>,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

impl CalendarPreference {
    fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.visible.is_none()
            && self.color.is_none()
            && self.extra.is_empty()
    }
}

/// Discovers calendars and applies configured names, visibility, colors and order.
pub fn load_calendars(root: &Path, config: &Path) -> Result<CalendarDiscovery, io::Error> {
    let (mut discovered, mut warnings) = discover_calendars(root)?;
    let (config, config_warnings) = read_for_display(config)?;
    warnings.extend(config_warnings);

    if let Some(order) = &config.order {
        let positions = order
            .iter()
            .enumerate()
            .map(|(index, id)| (id.as_str(), index))
            .collect::<BTreeMap<_, _>>();
        discovered.sort_by_key(|calendar| {
            positions
                .get(calendar.id.as_str())
                .copied()
                .unwrap_or(usize::MAX)
        });
    }

    let calendars = discovered
        .into_iter()
        .enumerate()
        .map(|(index, raw)| {
            let mut display_name = raw.display_name;
            let mut visible = true;
            let mut color = None;
            if let Some(preference) = config.calendars.get(&raw.id) {
                if let Some(name) = &preference.name {
                    if name.trim().is_empty() {
                        warnings.push(format!(
                            "{}: configured calendar name is empty; using discovered name",
                            raw.id
                        ));
                    } else {
                        display_name = name.trim().to_owned();
                    }
                }
                visible = preference.visible.unwrap_or(true);
                if let Some(slot) = &preference.color {
                    match normalize_color_slot(slot) {
                        Some(normalized) => color = Some(normalized),
                        None => warnings.push(format!(
                            "{}: invalid Base16 color slot {slot:?}; using theme accent",
                            raw.id
                        )),
                    }
                }
            }
            let color_slot = color
                .clone()
                .unwrap_or_else(|| fallback_color_slot(index).to_owned());
            Calendar {
                id: raw.id,
                display_name,
                visible,
                color,
                color_slot,
                path: raw.path,
            }
        })
        .collect();

    Ok(CalendarDiscovery {
        calendars,
        warnings,
    })
}

pub fn update_preferences(
    root: &Path,
    path: &Path,
    calendar_id: &str,
    patch: CalendarPreferencePatch,
) -> Result<(), CalendarError> {
    calendar_path(root, calendar_id)?;
    if patch.reset_name && patch.name.is_some() {
        return Err(CalendarError::ConflictingNameOptions);
    }
    if patch.reset_color && patch.color.is_some() {
        return Err(CalendarError::ConflictingColorOptions);
    }
    if let Some(name) = &patch.name
        && name.trim().is_empty()
    {
        return Err(CalendarError::EmptyCalendarName);
    }
    let color = patch
        .color
        .as_deref()
        .map(|value| normalize_color_slot(value).ok_or(CalendarError::InvalidColorSlot))
        .transpose()?;

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let lock_path = lock_path(path);
    let _lock = AdvisoryFileLock::acquire(&lock_path).map_err(|error| {
        if error.kind() == io::ErrorKind::WouldBlock {
            CalendarError::ConcurrentEdit(lock_path.clone())
        } else {
            CalendarError::Io(error)
        }
    })?;
    let mut config = read_for_update(path)?;
    let preference = config.calendars.entry(calendar_id.to_owned()).or_default();
    if patch.reset_name {
        preference.name = None;
    } else if let Some(name) = patch.name {
        preference.name = Some(name.trim().to_owned());
    }
    if let Some(visible) = patch.visible {
        preference.visible = Some(visible);
    }
    if patch.reset_color {
        preference.color = None;
    } else if let Some(color) = color {
        preference.color = Some(color);
    }
    if preference.is_empty() {
        config.calendars.remove(calendar_id);
    }

    let serialized = serde_saphyr::to_string(&config).map_err(|error| {
        CalendarError::Invalid(format!("could not serialize calendar config: {error}"))
    })?;
    write_atomic(path, serialized.as_bytes())?;
    Ok(())
}

pub fn reorder_calendars(
    root: &Path,
    path: &Path,
    calendar_ids: &[String],
) -> Result<(), CalendarError> {
    let (calendars, _) = discover_calendars(root)?;
    let discovered = calendars
        .iter()
        .map(|calendar| calendar.id.as_str())
        .collect::<BTreeSet<_>>();
    let requested = calendar_ids
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    if let Some(unknown) = requested.difference(&discovered).next() {
        return Err(CalendarError::CalendarNotFound((*unknown).to_owned()));
    }
    if requested.len() != calendar_ids.len() {
        return Err(CalendarError::Invalid(
            "calendar order contains duplicate IDs".into(),
        ));
    }
    if requested != discovered {
        return Err(CalendarError::Invalid(
            "calendar order must include every discovered calendar ID exactly once".into(),
        ));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let lock_path = lock_path(path);
    let _lock = AdvisoryFileLock::acquire(&lock_path)?;
    let mut config = read_for_update(path)?;
    config.order = Some(calendar_ids.to_vec());
    let serialized = serde_saphyr::to_string(&config).map_err(|error| {
        CalendarError::Invalid(format!("could not serialize calendar config: {error}"))
    })?;
    write_atomic(path, serialized.as_bytes())?;
    Ok(())
}

fn read_for_display(path: &Path) -> Result<(CalendarConfig, Vec<String>), io::Error> {
    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok((CalendarConfig::default(), Vec::new()));
        }
        Err(error) => return Err(error),
    };
    let config = match serde_saphyr::from_str::<CalendarConfig>(&contents) {
        Ok(config) if config.version == CONFIG_VERSION => config,
        Ok(config) => {
            return Ok((
                CalendarConfig::default(),
                vec![format!(
                    "{}: unsupported calendar config version {}; using defaults",
                    path.display(),
                    config.version
                )],
            ));
        }
        Err(error) => {
            return Ok((
                CalendarConfig::default(),
                vec![format!(
                    "{}: invalid calendar config ({error}); using defaults",
                    path.display()
                )],
            ));
        }
    };
    Ok((config, Vec::new()))
}

fn read_for_update(path: &Path) -> Result<CalendarConfig, CalendarError> {
    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(CalendarConfig::default());
        }
        Err(error) => return Err(error.into()),
    };
    let config: CalendarConfig = serde_saphyr::from_str(&contents).map_err(|error| {
        CalendarError::Invalid(format!(
            "invalid calendar config; refusing to overwrite: {error}"
        ))
    })?;
    if config.version != CONFIG_VERSION {
        return Err(CalendarError::Invalid(format!(
            "unsupported calendar config version {}; refusing to overwrite",
            config.version
        )));
    }
    Ok(config)
}

fn normalize_color_slot(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    if bytes.len() != 6 || !bytes[..5].eq_ignore_ascii_case(b"base0") {
        return None;
    }
    let slot = (bytes[5] as char).to_digit(16)?;
    Some(format!("base0{slot:X}"))
}

fn lock_path(path: &Path) -> PathBuf {
    let mut lock_path = path.as_os_str().to_os_string();
    lock_path.push(".lock");
    PathBuf::from(lock_path)
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::{CalendarPreferencePatch, load_calendars, reorder_calendars, update_preferences};
    use crate::CalendarError;

    struct Fixture(std::path::PathBuf);

    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "lumen-calendar-config-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir_all(path.join("work")).unwrap();
            fs::write(
                path.join("work/events.ics"),
                concat!(
                    "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//Calendar//EN\r\n",
                    "BEGIN:VEVENT\r\nUID:fixture@example.test\r\nDTSTAMP:20260301T000000Z\r\n",
                    "DTSTART;VALUE=DATE:20260301\r\nDTEND;VALUE=DATE:20260302\r\n",
                    "SUMMARY:Fixture\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
                ),
            )
            .unwrap();
            Self(path)
        }

        fn config(&self) -> std::path::PathBuf {
            self.0.join("calendar.yaml")
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn partial_updates_preserve_other_settings_and_unknown_keys() {
        let fixture = Fixture::new();
        fs::create_dir_all(fixture.config().parent().unwrap()).unwrap();
        fs::write(
            fixture.config(),
            "version: 1\nuser-note: keep\ncalendars:\n  work:\n    extension: 7\n",
        )
        .unwrap();
        update_preferences(
            &fixture.0,
            &fixture.config(),
            "work",
            CalendarPreferencePatch {
                name: Some("Renamed".into()),
                color: Some("base0b".into()),
                ..CalendarPreferencePatch::default()
            },
        )
        .unwrap();
        update_preferences(
            &fixture.0,
            &fixture.config(),
            "work",
            CalendarPreferencePatch {
                visible: Some(false),
                ..CalendarPreferencePatch::default()
            },
        )
        .unwrap();

        let discovery = load_calendars(&fixture.0, &fixture.config()).unwrap();

        assert!(discovery.warnings.is_empty());
        assert_eq!(discovery.calendars[0].display_name, "Renamed");
        assert!(!discovery.calendars[0].visible);
        assert_eq!(discovery.calendars[0].color.as_deref(), Some("base0B"));
        assert_eq!(discovery.calendars[0].color_slot(), "base0B");
        let contents = fs::read_to_string(fixture.config()).unwrap();
        assert!(contents.contains("user-note: keep"));
        assert!(contents.contains("extension: 7"));
        update_preferences(
            &fixture.0,
            &fixture.config(),
            "work",
            CalendarPreferencePatch {
                reset_name: true,
                reset_color: true,
                visible: Some(true),
                ..CalendarPreferencePatch::default()
            },
        )
        .unwrap();

        let discovery = load_calendars(&fixture.0, &fixture.config()).unwrap();

        assert_eq!(discovery.calendars[0].display_name, "work");
        assert!(discovery.calendars[0].visible);
        assert_eq!(discovery.calendars[0].color, None);
        assert_eq!(discovery.calendars[0].color_slot(), "base08");
    }

    #[test]
    fn reorder_persists_order_without_discarding_preferences_or_unknown_keys() {
        let fixture = Fixture::new();
        let config_path = fixture.0.join("work/calendar.yaml");
        fs::create_dir_all(fixture.0.join("personal")).unwrap();
        fs::copy(
            fixture.0.join("work/events.ics"),
            fixture.0.join("personal/events.ics"),
        )
        .unwrap();
        fs::write(
            &config_path,
            "version: 1\nuser-note: keep\ncalendars:\n  work:\n    visible: false\n    extension: 7\n",
        )
        .unwrap();
        reorder_calendars(
            &fixture.0,
            &config_path,
            &["personal".into(), "work".into()],
        )
        .unwrap();

        let calendars = load_calendars(&fixture.0, &config_path).unwrap().calendars;
        assert_eq!(
            calendars
                .iter()
                .map(|calendar| calendar.id.as_str())
                .collect::<Vec<_>>(),
            ["personal", "work"]
        );
        assert!(!calendars[1].visible);
        assert_eq!(calendars[0].color_slot(), "base08");
        assert_eq!(calendars[1].color_slot(), "base09");
        let config = fs::read_to_string(config_path).unwrap();
        assert!(config.contains("user-note: keep"));
        assert!(config.contains("extension: 7"));
    }

    #[test]
    fn reorder_rejects_unknown_missing_and_duplicate_ids() {
        let fixture = Fixture::new();
        assert!(matches!(
            reorder_calendars(&fixture.0, &fixture.config(), &["unknown".into()]),
            Err(CalendarError::CalendarNotFound(_))
        ));
        assert!(matches!(
            reorder_calendars(&fixture.0, &fixture.config(), &[]),
            Err(CalendarError::Invalid(_))
        ));
        assert!(matches!(
            reorder_calendars(
                &fixture.0,
                &fixture.config(),
                &["work".into(), "work".into()]
            ),
            Err(CalendarError::Invalid(_))
        ));
    }
}
